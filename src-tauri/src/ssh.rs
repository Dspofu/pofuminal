//! Conexões SSH: autenticação, verificação da chave do servidor, shells interativos e exec.
//!
//! Nada aqui depende do Tauri, para que os testes de integração rodem sem janela.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg};
use russh::{ChannelMsg, Disconnect};
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};

/// Quanto da saída de cada terminal fica guardado para reexibir ao destacar a janela.
const HISTORY_KEEP: usize = 512 * 1024;
const HISTORY_MAX: usize = 1024 * 1024;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ConnectParams {
    pub host: String,
    pub port: u16,
    pub username: String,
    /// "password", "key" ou "auto" (chaves padrão de ~/.ssh e depois senha).
    pub auth: String,
    pub password: Option<String>,
    pub key_path: Option<String>,
    pub passphrase: Option<String>,
    /// Impressão digital que o usuário aceitou para um servidor ainda desconhecido.
    pub accept_fingerprint: Option<String>,
}

#[derive(Debug, Clone)]
pub enum HostKeyIssue {
    Unknown { alg: String, fp: String },
    Changed { alg: String, fp: String, source: &'static str },
}

impl HostKeyIssue {
    /// Erro codificado para o frontend: `HOSTKEY_UNKNOWN|alg|fp` ou `HOSTKEY_CHANGED|alg|fp|origem`.
    pub fn code(&self) -> String {
        match self {
            HostKeyIssue::Unknown { alg, fp } => format!("HOSTKEY_UNKNOWN|{alg}|{fp}"),
            HostKeyIssue::Changed { alg, fp, source } => format!("HOSTKEY_CHANGED|{alg}|{fp}|{source}"),
        }
    }
}

pub struct Client {
    host: String,
    port: u16,
    accept: Option<String>,
    known_hosts: PathBuf,
    issue: Arc<Mutex<Option<HostKeyIssue>>>,
}

enum Known {
    Match,
    Unknown,
    Changed(&'static str),
}

fn check_known(host: &str, port: u16, key: &keys::PublicKey, app_file: &Path) -> Known {
    match keys::check_known_hosts_path(host, port, key, app_file) {
        Ok(true) => return Known::Match,
        Err(keys::Error::KeyChanged { .. }) => return Known::Changed("app"),
        _ => {}
    }
    // Também respeita o known_hosts do OpenSSH do usuário (somente leitura).
    match keys::check_known_hosts(host, port, key) {
        Ok(true) => Known::Match,
        Err(keys::Error::KeyChanged { .. }) => Known::Changed("system"),
        _ => Known::Unknown,
    }
}

impl client::Handler for Client {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_key: &keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let key = server_key.public_key();
        let fp = key.fingerprint(HashAlg::Sha256).to_string();
        let alg = key.algorithm().to_string();
        match check_known(&self.host, self.port, &key, &self.known_hosts) {
            Known::Match => Ok(true),
            Known::Changed(source) => {
                *self.issue.lock().unwrap() = Some(HostKeyIssue::Changed { alg, fp, source });
                Ok(false)
            }
            Known::Unknown => {
                if self.accept.as_deref() == Some(fp.as_str()) {
                    let _ = keys::known_hosts::learn_known_hosts_path(&self.host, self.port, &key, &self.known_hosts);
                    Ok(true)
                } else {
                    *self.issue.lock().unwrap() = Some(HostKeyIssue::Unknown { alg, fp });
                    Ok(false)
                }
            }
        }
    }
}

pub type SshHandle = Handle<Client>;

fn default_keys() -> Vec<PathBuf> {
    let Some(home) = std::env::home_dir() else { return vec![] };
    ["id_ed25519", "id_ecdsa", "id_rsa"]
        .iter()
        .map(|n| home.join(".ssh").join(n))
        .filter(|p| p.exists())
        .collect()
}

async fn try_key(h: &mut SshHandle, user: &str, path: &Path, passphrase: Option<&str>) -> Result<bool, String> {
    let key = match keys::load_secret_key(path, passphrase) {
        Ok(k) => k,
        Err(keys::Error::KeyIsEncrypted) => return Err("NEED_PASSPHRASE".into()),
        Err(e) => return Err(format!("Não foi possível ler a chave {}: {e}", path.display())),
    };
    let hash = h.best_supported_rsa_hash().await.map_err(err)?.flatten();
    let res = h
        .authenticate_publickey(user, PrivateKeyWithHashAlg::new(Arc::new(key), hash))
        .await
        .map_err(err)?;
    Ok(res.success())
}

async fn try_password(h: &mut SshHandle, user: &str, password: &str) -> Result<bool, String> {
    if h.authenticate_password(user, password).await.map_err(err)?.success() {
        return Ok(true);
    }
    // Muitos servidores só aceitam senha via keyboard-interactive.
    let mut resp = h
        .authenticate_keyboard_interactive_start(user, None)
        .await
        .map_err(err)?;
    for _ in 0..5 {
        match resp {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let answers = prompts
                    .iter()
                    .map(|p| if p.echo { String::new() } else { password.to_string() })
                    .collect();
                resp = h
                    .authenticate_keyboard_interactive_respond(answers)
                    .await
                    .map_err(err)?;
            }
        }
    }
    Ok(false)
}

pub fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Abre a conexão TCP, confere a chave do servidor e autentica.
pub async fn connect(p: &ConnectParams, known_hosts: &Path) -> Result<SshHandle, String> {
    let config = Arc::new(client::Config {
        inactivity_timeout: None,
        keepalive_interval: Some(Duration::from_secs(30)),
        keepalive_max: 4,
        nodelay: true,
        ..Default::default()
    });
    let issue = Arc::new(Mutex::new(None));
    let handler = Client {
        host: p.host.clone(),
        port: p.port,
        accept: p.accept_fingerprint.clone(),
        known_hosts: known_hosts.to_path_buf(),
        issue: issue.clone(),
    };
    let addr = (p.host.as_str(), if p.port == 0 { 22 } else { p.port });
    let connecting = client::connect(config, addr, handler);
    let mut h = match tokio::time::timeout(Duration::from_secs(20), connecting).await {
        Err(_) => return Err(format!("Tempo esgotado ao conectar em {}:{}", p.host, p.port)),
        Ok(Err(e)) => {
            if let Some(i) = issue.lock().unwrap().clone() {
                return Err(i.code());
            }
            return Err(format!("Falha ao conectar em {}:{}: {e}", p.host, p.port));
        }
        Ok(Ok(h)) => h,
    };

    let user = p.username.as_str();
    let password = p.password.as_deref().filter(|s| !s.is_empty());
    let ok = match p.auth.as_str() {
        "key" => {
            let path = p.key_path.as_deref().filter(|s| !s.is_empty()).ok_or("Escolha o arquivo da chave privada")?;
            try_key(&mut h, user, Path::new(path), p.passphrase.as_deref().filter(|s| !s.is_empty())).await?
        }
        "password" => {
            let pw = password.ok_or("NEED_PASSWORD")?;
            try_password(&mut h, user, pw).await?
        }
        _ => {
            let mut done = false;
            for k in default_keys() {
                if let Ok(true) = try_key(&mut h, user, &k, None).await {
                    done = true;
                    break;
                }
            }
            if !done {
                match password {
                    Some(pw) => done = try_password(&mut h, user, pw).await?,
                    None => return Err("NEED_PASSWORD".into()),
                }
            }
            done
        }
    };
    if !ok {
        return Err("AUTH_FAILED".into());
    }
    Ok(h)
}

#[derive(Debug, Serialize)]
pub struct ExecOutput {
    pub code: Option<u32>,
    pub stdout: String,
    pub stderr: String,
}

/// Uma conexão SSH autenticada. Shells, exec e SFTP abrem canais sobre ela.
pub struct Conn {
    pub id: String,
    pub handle: SshHandle,
    sftp: tokio::sync::Mutex<Option<Arc<SftpSession>>>,
}

impl Conn {
    pub fn new(id: String, handle: SshHandle) -> Self {
        Conn { id, handle, sftp: tokio::sync::Mutex::new(None) }
    }

    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    pub async fn sftp(&self) -> Result<Arc<SftpSession>, String> {
        let mut slot = self.sftp.lock().await;
        if let Some(s) = slot.as_ref() {
            return Ok(s.clone());
        }
        let ch = self.handle.channel_open_session().await.map_err(err)?;
        ch.request_subsystem(true, "sftp").await.map_err(err)?;
        let s = SftpSession::new(ch.into_stream())
            .await
            .map_err(|e| format!("O servidor não ofereceu SFTP: {e}"))?;
        let s = Arc::new(s);
        *slot = Some(s.clone());
        Ok(s)
    }

    /// Descarta a sessão SFTP (por exemplo, depois de um erro de canal).
    pub async fn reset_sftp(&self) {
        *self.sftp.lock().await = None;
    }

    /// Roda um comando sem terminal e devolve a saída (limitada a 1 MiB por fluxo).
    pub async fn exec(&self, command: &str, timeout: Duration) -> Result<ExecOutput, String> {
        let mut ch = self.handle.channel_open_session().await.map_err(err)?;
        ch.exec(true, command).await.map_err(err)?;
        let mut out = Vec::new();
        let mut errb = Vec::new();
        let mut code = None;
        let run = async {
            while let Some(msg) = ch.wait().await {
                match msg {
                    ChannelMsg::Data { data } if out.len() < HISTORY_MAX => out.extend_from_slice(&data),
                    ChannelMsg::ExtendedData { data, .. } if errb.len() < HISTORY_MAX => errb.extend_from_slice(&data),
                    ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                    ChannelMsg::Close => break,
                    _ => {}
                }
            }
        };
        if tokio::time::timeout(timeout, run).await.is_err() {
            let _ = ch.close().await;
            return Err(format!("O comando passou de {}s e foi interrompido", timeout.as_secs()));
        }
        Ok(ExecOutput {
            code,
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr: String::from_utf8_lossy(&errb).into_owned(),
        })
    }

    pub async fn close(&self) {
        let _ = self.handle.disconnect(Disconnect::ByApplication, "", "pt-BR").await;
    }
}

/// Para onde vai a saída de um terminal. Devolve `false` quando o destino sumiu.
pub type Sink = Box<dyn Fn(&[u8]) -> bool + Send + Sync>;

struct ShellOut {
    history: Vec<u8>,
    sink: Option<Sink>,
}

/// Um terminal interativo (canal com PTY) sobre uma conexão.
pub struct Shell {
    pub id: String,
    pub conn_id: String,
    writer: russh::ChannelWriteHalf<client::Msg>,
    out: Mutex<ShellOut>,
    pub closed: AtomicBool,
}

impl Shell {
    fn push(&self, data: &[u8]) {
        let mut o = self.out.lock().unwrap();
        o.history.extend_from_slice(data);
        if o.history.len() > HISTORY_MAX {
            let mut cut = o.history.len() - HISTORY_KEEP;
            // Recomeça numa quebra de linha para não reexibir uma sequência de escape cortada.
            if let Some(nl) = o.history[cut..].iter().position(|&b| b == b'\n') {
                cut += nl + 1;
            }
            o.history.drain(..cut);
        }
        if let Some(sink) = o.sink.as_ref() {
            if !sink(data) {
                o.sink = None;
            }
        }
    }

    /// Troca o destino da saída e reenvia o histórico, tudo sob a mesma trava
    /// para que nenhum byte se perca ou se repita entre as duas janelas.
    pub fn attach(&self, sink: Sink) {
        let mut o = self.out.lock().unwrap();
        if !o.history.is_empty() {
            sink(&o.history);
        }
        o.sink = Some(sink);
    }

    pub async fn write(&self, data: &[u8]) -> Result<(), String> {
        self.writer.data(data).await.map_err(err)
    }

    pub async fn resize(&self, cols: u32, rows: u32) -> Result<(), String> {
        self.writer.window_change(cols, rows, 0, 0).await.map_err(err)
    }

    pub async fn close(&self) {
        let _ = self.writer.eof().await;
        let _ = self.writer.close().await;
    }

    /// Pasta em que o shell está, se ele a anunciou na saída (veja `last_cwd`).
    pub fn cwd(&self) -> Option<String> {
        last_cwd(&self.out.lock().unwrap().history)
    }
}

/// Última pasta que o shell anunciou na saída. O SSH não informa a pasta do outro
/// lado, mas muitos shells a publicam a cada prompt:
/// - OSC 7 (`ESC ] 7 ; file://host/caminho`), usado pelo zsh, fish e VTE;
/// - o título da janela no formato `usuário@host: pasta` (OSC 0 ou 2), padrão do
///   bash no Debian/Ubuntu (`: ~/x`) e no Fedora/RHEL (`:~/x`) e do oh-my-zsh.
///
/// A pasta pode vir com `~` (só no título). Sem nenhum anúncio, devolve `None`.
pub fn last_cwd(buf: &[u8]) -> Option<String> {
    let mut found = None;
    let mut i = 0;
    while let Some(p) = buf[i..].windows(2).position(|w| w == b"\x1b]") {
        let start = i + p + 2;
        // Termina em BEL ou em ESC \ (ST).
        let Some(len) = buf[start..].iter().position(|&b| b == 0x07 || b == 0x1b) else { break };
        if let Some(dir) = osc_dir(&buf[start..start + len]) {
            found = Some(dir);
        }
        i = start + len;
    }
    found
}

fn osc_dir(body: &[u8]) -> Option<String> {
    let body = String::from_utf8_lossy(body);
    let (code, text) = body.split_once(';')?;
    let dir = match code {
        "7" => {
            let rest = text.strip_prefix("file://")?;
            percent_decode(&rest[rest.find('/')?..])
        }
        "0" | "2" => {
            let (who, dir) = text.split_once(':')?;
            if !who.contains('@') || who.contains(char::is_whitespace) {
                return None;
            }
            dir.trim_start().to_string()
        }
        _ => return None,
    };
    // Recusa pastas abreviadas pelo PROMPT_DIRTRIM (`~/.../x`): o cd erraria o destino.
    let ok = (dir.starts_with('/') || dir == "~" || dir.starts_with("~/")) && !dir.contains("/.../") && !dir.contains(['\r', '\n']);
    ok.then_some(dir)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Abre um shell com PTY. `on_exit` roda quando o canal termina (com o código de saída, se houver).
pub async fn open_shell<F>(
    conn: &Conn,
    id: String,
    cols: u32,
    rows: u32,
    sink: Sink,
    on_exit: F,
) -> Result<Arc<Shell>, String>
where
    F: FnOnce(Option<u32>) + Send + 'static,
{
    let ch = conn.handle.channel_open_session().await.map_err(err)?;
    ch.request_pty(false, "xterm-256color", cols.max(2), rows.max(2), 0, 0, &[])
        .await
        .map_err(err)?;
    ch.set_env(false, "COLORTERM", "truecolor").await.ok();
    ch.request_shell(false).await.map_err(err)?;
    let (mut read, writer) = ch.split();
    let shell = Arc::new(Shell {
        id,
        conn_id: conn.id.clone(),
        writer,
        out: Mutex::new(ShellOut { history: Vec::new(), sink: Some(sink) }),
        closed: AtomicBool::new(false),
    });
    let s2 = shell.clone();
    tauri::async_runtime::spawn(async move {
        let mut code = None;
        while let Some(msg) = read.wait().await {
            match msg {
                ChannelMsg::Data { data } => s2.push(&data),
                ChannelMsg::ExtendedData { data, .. } => s2.push(&data),
                ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                ChannelMsg::Close => break,
                _ => {}
            }
        }
        s2.closed.store(true, Ordering::SeqCst);
        on_exit(code);
    });
    Ok(shell)
}

/// Aspas simples seguras para sh.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Remove do known_hosts do aplicativo as chaves registradas para host:porta.
pub fn forget_host(known_hosts: &Path, host: &str, port: u16) -> Result<usize, String> {
    let Ok(text) = std::fs::read_to_string(known_hosts) else { return Ok(0) };
    let pattern = if port == 22 { host.to_string() } else { format!("[{host}]:{port}") };
    let mut removed = 0;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let hosts = line.split_whitespace().next().unwrap_or("");
            let hit = hosts.split(',').any(|h| h == pattern);
            if hit {
                removed += 1;
            }
            !hit
        })
        .collect();
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    std::fs::write(known_hosts, out).map_err(err)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::last_cwd;

    #[test]
    fn cwd_from_osc7_and_title() {
        // OSC 7 com ST e caminho codificado.
        assert_eq!(last_cwd(b"\x1b]7;file://srv/var/log/meu%20app\x1b\\$ ").as_deref(), Some("/var/log/meu app"));
        // Título do bash no Ubuntu e no Fedora; vale o último anúncio.
        let ubuntu = b"\x1b]0;pofu@srv: ~\x07$ cd /etc\r\n\x1b]0;pofu@srv: /etc\x07$ ";
        assert_eq!(last_cwd(ubuntu).as_deref(), Some("/etc"));
        assert_eq!(last_cwd(b"\x1b]0;root@srv:~/x y\x07").as_deref(), Some("~/x y"));
        // Títulos que não são pasta não apagam a última pasta conhecida.
        assert_eq!(last_cwd(b"\x1b]0;a@b: /srv\x07\x1b]2;vim notas.txt\x07").as_deref(), Some("/srv"));
        // Git Bash (sem usuário@), pasta abreviada, OSC cortado e nada anunciado.
        assert_eq!(last_cwd(b"\x1b]0;MINGW64:/c/Users\x07"), None);
        assert_eq!(last_cwd(b"\x1b]0;a@b: ~/.../x\x07"), None);
        assert_eq!(last_cwd(b"\x1b]7;file://srv/tmp"), None);
        assert_eq!(last_cwd(b"sem escape nenhum"), None);
        // %% inválido e UTF-8 passam inteiros.
        assert_eq!(last_cwd("\x1b]7;file://h/ação/100%\x07".as_bytes()).as_deref(), Some("/ação/100%"));
    }
}
