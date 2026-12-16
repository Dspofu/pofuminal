//! Fluxos programados: uma sequência de passos rodada em um ou mais dispositivos,
//! manualmente ou por agendamento (diário, intervalo ou data única).
//!
//! Os fluxos rodam enquanto o aplicativo estiver aberto (ou na bandeja).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Datelike, Local, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::sftp;
use crate::ssh::{self, sh_quote, ConnectParams, Conn};

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HostCfg {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: String,
    pub key_path: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Trigger {
    /// "manual", "daily", "interval" ou "once".
    pub kind: String,
    pub time: String,
    /// Dias da semana (0 = domingo). Vazio = todos.
    pub days: Vec<u32>,
    pub every_minutes: u32,
    /// "AAAA-MM-DDTHH:MM" para execução única.
    pub at: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Step {
    pub id: String,
    pub kind: String,
    pub command: String,
    pub local_path: String,
    pub remote_path: String,
    pub from: String,
    pub to: String,
    pub path: String,
    pub seconds: u64,
    pub time: String,
    pub until: String,
    pub message: String,
    pub continue_on_error: bool,
    pub timeout_secs: u64,
    pub disabled: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub host_ids: Vec<String>,
    pub trigger: Trigger,
    pub steps: Vec<Step>,
    /// Roda os dispositivos ao mesmo tempo (padrão) ou um depois do outro.
    pub sequential: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowEvent {
    pub flow_id: String,
    pub run_id: String,
    pub host_id: Option<String>,
    pub host_name: Option<String>,
    pub step: Option<usize>,
    /// run-start, host-start, step-start, step-ok, step-error, log, host-done, run-done, notify
    pub kind: &'static str,
    pub message: String,
    pub ok: bool,
    pub ts: i64,
}

pub type Emit = Arc<dyn Fn(FlowEvent) + Send + Sync>;
pub type SecretFn = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

#[derive(Clone)]
pub struct FlowEnv {
    pub known_hosts: PathBuf,
    pub emit: Emit,
    pub secret: SecretFn,
}

#[derive(Default)]
pub struct FlowRuntime {
    running: Mutex<HashMap<String, watch::Sender<bool>>>,
    last_slot: Mutex<HashMap<String, String>>,
}

impl FlowRuntime {
    pub fn running_ids(&self) -> Vec<String> {
        self.running.lock().unwrap().keys().cloned().collect()
    }

    pub fn cancel(&self, flow_id: &str) -> bool {
        match self.running.lock().unwrap().get(flow_id) {
            Some(tx) => {
                let _ = tx.send(true);
                true
            }
            None => false,
        }
    }
}

pub fn parse_flows(config: &serde_json::Value) -> (Vec<Flow>, Vec<HostCfg>) {
    let flows = config
        .get("flows")
        .and_then(|v| serde_json::from_value::<Vec<Flow>>(v.clone()).ok())
        .unwrap_or_default();
    let hosts = config
        .get("hosts")
        .and_then(|v| serde_json::from_value::<Vec<HostCfg>>(v.clone()).ok())
        .unwrap_or_default();
    (flows, hosts)
}

fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

struct Ctx<'a> {
    env: &'a FlowEnv,
    flow: &'a Flow,
    run_id: &'a str,
    host: &'a HostCfg,
    cancel: watch::Receiver<bool>,
    pids: Vec<String>,
}

impl Ctx<'_> {
    fn emit(&self, kind: &'static str, step: Option<usize>, ok: bool, message: impl Into<String>) {
        (self.env.emit)(FlowEvent {
            flow_id: self.flow.id.clone(),
            run_id: self.run_id.to_string(),
            host_id: Some(self.host.id.clone()),
            host_name: Some(if self.host.name.is_empty() { self.host.host.clone() } else { self.host.name.clone() }),
            step,
            kind,
            message: message.into(),
            ok,
            ts: now_ms(),
        });
    }

    fn cancelled(&self) -> bool {
        *self.cancel.borrow()
    }

    async fn sleep(&mut self, d: Duration) -> Result<(), String> {
        if self.cancelled() {
            return Err("Fluxo cancelado".into());
        }
        tokio::select! {
            _ = tokio::time::sleep(d) => Ok(()),
            _ = self.cancel.changed() => Err("Fluxo cancelado".into()),
        }
    }
}

/// Tempo até a próxima ocorrência de HH:MM no horário local.
pub fn until_time(hhmm: &str, now: DateTime<Local>) -> Result<Duration, String> {
    let t = NaiveTime::parse_from_str(hhmm.trim(), "%H:%M").map_err(|_| format!("Horário inválido: {hhmm} (use HH:MM)"))?;
    let now_t = now.time();
    let secs_now = now_t.num_seconds_from_midnight() as i64;
    let secs_t = t.num_seconds_from_midnight() as i64;
    let mut diff = secs_t - secs_now;
    if diff <= 0 {
        diff += 24 * 3600;
    }
    Ok(Duration::from_secs(diff as u64))
}

fn tail(s: &str, max: usize) -> String {
    let s = s.trim_end();
    if s.len() <= max {
        return s.to_string();
    }
    let mut start = s.len() - max;
    while !s.is_char_boundary(start) {
        start += 1;
    }
    format!("…{}", &s[start..])
}

fn host_params(host: &HostCfg, secret: Option<String>) -> ConnectParams {
    let is_key = host.auth == "key";
    ConnectParams {
        host: host.host.clone(),
        port: if host.port == 0 { 22 } else { host.port },
        username: host.username.clone(),
        auth: if host.auth.is_empty() { "auto".into() } else { host.auth.clone() },
        password: if is_key { None } else { secret.clone() },
        key_path: if host.key_path.is_empty() { None } else { Some(host.key_path.clone()) },
        passphrase: if is_key { secret } else { None },
        accept_fingerprint: None,
    }
}

fn explain_connect_error(e: &str) -> String {
    if e.starts_with("HOSTKEY_UNKNOWN") {
        "Chave do servidor ainda não confirmada: conecte-se uma vez pelo terminal para confirmá-la.".into()
    } else if e.starts_with("HOSTKEY_CHANGED") {
        "A chave do servidor mudou desde a última conexão. Fluxo interrompido por segurança.".into()
    } else if e == "NEED_PASSWORD" {
        "Este host não tem senha salva. Salve a senha no cadastro do host para usá-lo em fluxos.".into()
    } else if e == "NEED_PASSPHRASE" {
        "A chave privada tem senha. Salve a senha da chave no cadastro do host.".into()
    } else if e == "AUTH_FAILED" {
        "Autenticação recusada pelo servidor.".into()
    } else {
        e.to_string()
    }
}

/// Caminho para o shell remoto: `~` e `~/…` viram a pasta do usuário, o resto vai entre aspas.
fn sh_path(p: &str) -> String {
    let p = p.trim();
    if p == "~" {
        "\"$HOME\"".into()
    } else if let Some(rest) = p.strip_prefix("~/") {
        format!("\"$HOME\"/{}", sh_quote(rest))
    } else {
        sh_quote(p)
    }
}

/// Caminho para o SFTP, que já parte da pasta do usuário: `~/x` vira `x`.
fn sftp_path(p: &str) -> String {
    let p = p.trim();
    if p == "~" {
        ".".into()
    } else if let Some(rest) = p.strip_prefix("~/") {
        rest.into()
    } else {
        p.into()
    }
}

async fn run_step(ctx: &mut Ctx<'_>, conn: &Conn, step: &Step) -> Result<String, String> {
    let timeout = Duration::from_secs(if step.timeout_secs == 0 { 600 } else { step.timeout_secs });
    match step.kind.as_str() {
        "command" => {
            let out = tokio::select! {
                r = conn.exec(&step.command, timeout) => r?,
                _ = ctx.cancel.changed() => return Err("Fluxo cancelado".into()),
            };
            let text = format!("{}{}", out.stdout, out.stderr);
            match out.code {
                Some(0) | None => Ok(tail(&text, 4000)),
                Some(c) => Err(format!("Saiu com código {c}\n{}", tail(&text, 4000))),
            }
        }
        "upload" => {
            let s = conn.sftp().await?;
            let remote = sftp_path(&step.remote_path);
            let local = step.local_path.trim();
            if local.is_empty() || step.remote_path.trim().is_empty() {
                return Err("Informe o arquivo local e a pasta remota".into());
            }
            let n = sftp::upload(&s, &[local.to_string()], &remote, &sftp::NoProgress).await?;
            Ok(format!("{n} bytes enviados para {remote}"))
        }
        "download" => {
            let s = conn.sftp().await?;
            let local = step.local_path.trim();
            if local.is_empty() || step.remote_path.trim().is_empty() {
                return Err("Informe o caminho remoto e a pasta local".into());
            }
            std::fs::create_dir_all(local).map_err(ssh::err)?;
            let n = sftp::download(&s, &[sftp_path(&step.remote_path)], Path::new(local), &sftp::NoProgress).await?;
            Ok(format!("{n} bytes baixados para {local}"))
        }
        "move" => {
            let cmd = format!("mv -f -- {} {}", sh_path(&step.from), sh_path(&step.to));
            let out = conn.exec(&cmd, timeout).await?;
            match out.code {
                Some(0) | None => Ok(format!("{} → {}", step.from, step.to)),
                Some(_) => Err(tail(&format!("{}{}", out.stdout, out.stderr), 2000)),
            }
        }
        "copy" => {
            let cmd = format!("cp -rf -- {} {}", sh_path(&step.from), sh_path(&step.to));
            let out = conn.exec(&cmd, timeout).await?;
            match out.code {
                Some(0) | None => Ok(format!("{} copiado para {}", step.from, step.to)),
                Some(_) => Err(tail(&format!("{}{}", out.stdout, out.stderr), 2000)),
            }
        }
        "mkdir" => {
            let out = conn.exec(&format!("mkdir -p -- {}", sh_path(&step.path)), timeout).await?;
            match out.code {
                Some(0) | None => Ok(format!("Pasta {} pronta", step.path)),
                Some(_) => Err(tail(&out.stderr, 2000)),
            }
        }
        "delete" => {
            let s = conn.sftp().await?;
            let path = sftp_path(&step.path);
            if path.is_empty() || path == "." || path == "/" {
                return Err("Caminho vazio ou perigoso demais para excluir".into());
            }
            sftp::remove(&s, &path).await?;
            Ok(format!("{} excluído", step.path))
        }
        "wait" => {
            ctx.sleep(Duration::from_secs(step.seconds)).await?;
            Ok(format!("Aguardou {}s", step.seconds))
        }
        "waitUntil" => {
            let d = until_time(&step.time, Local::now())?;
            ctx.emit("log", None, true, format!("Aguardando até {} ({} min)", step.time, d.as_secs() / 60));
            ctx.sleep(d).await?;
            Ok(format!("Chegou {}", step.time))
        }
        "startProgram" | "runUntil" => {
            let log = format!("/tmp/pofuminal-{}-{}.log", ctx.flow.id, step.id);
            let cmd = format!(
                "nohup sh -c {} > {} 2>&1 < /dev/null & echo $!",
                sh_quote(&step.command),
                sh_quote(&log)
            );
            let out = conn.exec(&cmd, Duration::from_secs(30)).await?;
            let pid = out.stdout.trim().lines().last().unwrap_or("").trim().to_string();
            if pid.is_empty() || !pid.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!("Não foi possível iniciar o programa: {}", tail(&out.stderr, 500)));
            }
            ctx.pids.push(pid.clone());
            if step.kind == "startProgram" {
                return Ok(format!("Iniciado (PID {pid}, log em {log})"));
            }
            let d = until_time(&step.until, Local::now())?;
            ctx.emit("log", None, true, format!("Rodando (PID {pid}) até {}", step.until));
            let waited = ctx.sleep(d).await;
            let _ = conn.exec(&format!("kill {pid} 2>/dev/null || true"), Duration::from_secs(20)).await;
            ctx.pids.retain(|p| p != &pid);
            waited?;
            Ok(format!("Programa encerrado às {} (PID {pid})", step.until))
        }
        "stopProgram" => {
            if !step.command.trim().is_empty() {
                let out = conn.exec(&format!("pkill -f -- {} ; true", sh_quote(step.command.trim())), timeout).await?;
                return Ok(format!("Sinal enviado aos processos com \"{}\"{}", step.command.trim(), tail(&out.stderr, 300)));
            }
            match ctx.pids.pop() {
                Some(pid) => {
                    conn.exec(&format!("kill {pid} 2>/dev/null || true"), timeout).await?;
                    Ok(format!("Programa PID {pid} encerrado"))
                }
                None => Ok("Nenhum programa iniciado por este fluxo para encerrar".into()),
            }
        }
        "notify" => {
            ctx.emit("notify", None, true, step.message.clone());
            Ok(step.message.clone())
        }
        other => Err(format!("Tipo de passo desconhecido: {other}")),
    }
}

async fn run_on_host(env: FlowEnv, flow: Flow, run_id: String, host: HostCfg, cancel: watch::Receiver<bool>) -> bool {
    let mut ctx = Ctx { env: &env, flow: &flow, run_id: &run_id, host: &host, cancel, pids: vec![] };
    ctx.emit("host-start", None, true, format!("Conectando em {}@{}:{}", host.username, host.host, host.port));
    let secret = (env.secret)(&host.id);
    let params = host_params(&host, secret);
    let handle = match ssh::connect(&params, &env.known_hosts).await {
        Ok(h) => h,
        Err(e) => {
            ctx.emit("host-done", None, false, explain_connect_error(&e));
            return false;
        }
    };
    let conn = Conn::new(format!("flow-{run_id}"), handle);
    let mut ok = true;
    for (i, step) in flow.steps.iter().enumerate() {
        if step.disabled {
            continue;
        }
        if ctx.cancelled() {
            ok = false;
            ctx.emit("step-error", Some(i), false, "Fluxo cancelado");
            break;
        }
        ctx.emit("step-start", Some(i), true, "");
        match run_step(&mut ctx, &conn, step).await {
            Ok(msg) => ctx.emit("step-ok", Some(i), true, msg),
            Err(e) => {
                ctx.emit("step-error", Some(i), false, e);
                if !step.continue_on_error || ctx.cancelled() {
                    ok = false;
                    break;
                }
            }
        }
    }
    // Programas iniciados com "Iniciar programa" continuam rodando de propósito;
    // só os de "Rodar até" são encerrados pelo próprio passo.
    conn.close().await;
    ctx.emit("host-done", None, ok, if ok { "Concluído" } else { "Interrompido" });
    ok
}

/// Roda um fluxo em todos os dispositivos dele. Retorna `false` se já estava rodando.
pub fn spawn_run(env: FlowEnv, rt: Arc<FlowRuntime>, flow: Flow, hosts: Vec<HostCfg>, reason: &str) -> bool {
    let (tx, rx) = watch::channel(false);
    {
        let mut running = rt.running.lock().unwrap();
        if running.contains_key(&flow.id) {
            return false;
        }
        running.insert(flow.id.clone(), tx);
    }
    let run_id = format!("{}-{}", flow.id, now_ms());
    let reason = reason.to_string();
    // `tauri::async_runtime` funciona também quando chamado de um comando síncrono (thread principal).
    tauri::async_runtime::spawn(async move {
        let targets: Vec<HostCfg> = flow
            .host_ids
            .iter()
            .filter_map(|id| hosts.iter().find(|h| &h.id == id).cloned())
            .collect();
        let base = FlowEvent {
            flow_id: flow.id.clone(),
            run_id: run_id.clone(),
            host_id: None,
            host_name: None,
            step: None,
            kind: "run-start",
            message: format!("{reason} — {} dispositivo(s)", targets.len()),
            ok: true,
            ts: now_ms(),
        };
        (env.emit)(base.clone());
        let mut all_ok = !targets.is_empty();
        if targets.is_empty() {
            (env.emit)(FlowEvent { kind: "log", ok: false, message: "Nenhum dispositivo selecionado neste fluxo".into(), ..base.clone() });
        }
        if flow.sequential {
            for h in targets {
                all_ok &= run_on_host(env.clone(), flow.clone(), run_id.clone(), h, rx.clone()).await;
            }
        } else {
            let mut set = tokio::task::JoinSet::new();
            for h in targets {
                set.spawn(run_on_host(env.clone(), flow.clone(), run_id.clone(), h, rx.clone()));
            }
            while let Some(r) = set.join_next().await {
                all_ok &= r.unwrap_or(false);
            }
        }
        rt.running.lock().unwrap().remove(&flow.id);
        (env.emit)(FlowEvent {
            kind: "run-done",
            ok: all_ok,
            message: if all_ok { "Fluxo concluído".into() } else { "Fluxo terminou com erros".into() },
            ts: now_ms(),
            ..base
        });
    });
    true
}

/// Diz se o gatilho cai neste minuto. Devolve a chave do "slot" para não disparar duas vezes.
pub fn due_slot(t: &Trigger, now: DateTime<Local>) -> Option<String> {
    match t.kind.as_str() {
        "daily" => {
            let hm = now.format("%H:%M").to_string();
            let wd = now.weekday().num_days_from_sunday();
            if t.time.trim() == hm && (t.days.is_empty() || t.days.contains(&wd)) {
                Some(now.format("%Y-%m-%d %H:%M").to_string())
            } else {
                None
            }
        }
        "interval" => {
            let every = t.every_minutes.max(1) as i64;
            Some(format!("i{}", now.timestamp() / 60 / every))
        }
        "once" => {
            if t.at.trim() == now.format("%Y-%m-%dT%H:%M").to_string() {
                Some(t.at.clone())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Laço do agendador: confere os fluxos a cada 10 segundos.
pub async fn scheduler<F>(env: FlowEnv, rt: Arc<FlowRuntime>, config: F)
where
    F: Fn() -> serde_json::Value + Send + Sync + 'static,
{
    loop {
        let (flows, hosts) = parse_flows(&config());
        let now = Local::now();
        for flow in flows.into_iter().filter(|f| f.enabled) {
            let Some(slot) = due_slot(&flow.trigger, now) else { continue };
            let fire = {
                let mut last = rt.last_slot.lock().unwrap();
                match last.insert(flow.id.clone(), slot.clone()) {
                    // Intervalo: a primeira vez só marca o slot, para não disparar ao abrir o app.
                    None if flow.trigger.kind == "interval" => false,
                    Some(prev) if prev == slot => false,
                    _ => true,
                }
            };
            if fire {
                spawn_run(env.clone(), rt.clone(), flow, hosts.clone(), "Agendado");
            }
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn daily_respects_days_and_time() {
        let t = Trigger { kind: "daily".into(), time: "03:00".into(), days: vec![1], ..Default::default() };
        // 2026-12-14 é segunda-feira.
        let mon = Local.with_ymd_and_hms(2026, 12, 14, 3, 0, 20).unwrap();
        let tue = Local.with_ymd_and_hms(2026, 12, 15, 3, 0, 20).unwrap();
        assert!(due_slot(&t, mon).is_some());
        assert!(due_slot(&t, tue).is_none());
        assert!(due_slot(&t, mon + chrono::Duration::minutes(1)).is_none());
    }

    #[test]
    fn until_time_wraps_to_next_day() {
        let now = Local.with_ymd_and_hms(2026, 12, 16, 23, 0, 0).unwrap();
        assert_eq!(until_time("01:00", now).unwrap().as_secs(), 2 * 3600);
        assert_eq!(until_time("23:30", now).unwrap().as_secs(), 1800);
        assert!(until_time("25:99", now).is_err());
    }

    #[test]
    fn quote_handles_single_quotes() {
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
        assert_eq!(sh_path("~/a b"), "\"$HOME\"/'a b'");
        assert_eq!(sh_path("/srv/x"), "'/srv/x'");
        assert_eq!(sftp_path("~/logs"), "logs");
        assert_eq!(sftp_path("~"), ".");
    }
}
