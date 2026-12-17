//! Pofuminal — terminal SSH para vários dispositivos.
//! Copyright (C) 2026 Dspofu e colaboradores. Licença GPL-3.0-or-later.

pub mod config;
pub mod flows;
pub mod sftp;
pub mod ssh;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use flows::{FlowEnv, FlowEvent, FlowRuntime};
use ssh::{err, ConnectParams, Conn, ExecOutput, Shell};

pub struct AppState {
    pub dir: PathBuf,
    conns: Mutex<HashMap<String, Arc<Conn>>>,
    shells: Mutex<HashMap<String, Arc<Shell>>>,
    transfers: Mutex<HashMap<String, Arc<AtomicBool>>>,
    next: AtomicU64,
    config: RwLock<serde_json::Value>,
    flows: Arc<FlowRuntime>,
}

type S<'a> = State<'a, Arc<AppState>>;

impl AppState {
    fn new(dir: PathBuf) -> Self {
        let config = config::load(&dir);
        AppState {
            dir,
            conns: Mutex::new(HashMap::new()),
            shells: Mutex::new(HashMap::new()),
            transfers: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
            config: RwLock::new(config),
            flows: Arc::new(FlowRuntime::default()),
        }
    }

    fn id(&self, prefix: &str) -> String {
        format!("{prefix}{}", self.next.fetch_add(1, Ordering::SeqCst))
    }

    fn conn(&self, id: &str) -> Result<Arc<Conn>, String> {
        let c = self.conns.lock().unwrap().get(id).cloned().ok_or("Conexão encerrada")?;
        if c.is_closed() {
            return Err("A conexão com o servidor caiu".into());
        }
        Ok(c)
    }

    fn shell(&self, id: &str) -> Result<Arc<Shell>, String> {
        self.shells.lock().unwrap().get(id).cloned().ok_or_else(|| "Terminal encerrado".into())
    }

    fn known_hosts(&self) -> PathBuf {
        config::known_hosts_file(&self.dir)
    }

    fn keep_in_tray(&self) -> bool {
        self.config
            .read()
            .unwrap()
            .pointer("/settings/keepInTray")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    fn flow_env(&self, app: &AppHandle) -> FlowEnv {
        let app = app.clone();
        FlowEnv {
            known_hosts: self.known_hosts(),
            emit: Arc::new(move |ev: FlowEvent| {
                let _ = app.emit("flow-event", ev);
            }),
            secret: Arc::new(|id: &str| config::secret_get(id)),
        }
    }
}

fn channel_sink(ch: Channel<InvokeResponseBody>) -> ssh::Sink {
    Box::new(move |data: &[u8]| ch.send(InvokeResponseBody::Raw(data.to_vec())).is_ok())
}

// ---------- configuração e segredos ----------

#[tauri::command]
fn config_load(state: S) -> serde_json::Value {
    state.config.read().unwrap().clone()
}

#[tauri::command]
fn config_save(state: S, value: serde_json::Value) -> Result<(), String> {
    config::save(&state.dir, &value)?;
    *state.config.write().unwrap() = value;
    Ok(())
}

#[tauri::command]
fn app_exit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn data_dir(state: S) -> String {
    state.dir.display().to_string()
}

#[tauri::command]
fn secret_set(host_id: String, secret: String) -> Result<(), String> {
    config::secret_set(&host_id, &secret)
}

#[tauri::command]
fn secret_delete(host_id: String) -> Result<(), String> {
    config::secret_delete(&host_id)
}

#[tauri::command]
fn secret_exists(host_id: String) -> bool {
    config::secret_get(&host_id).is_some()
}

#[tauri::command]
fn hostkey_forget(state: S, host: String, port: u16) -> Result<usize, String> {
    ssh::forget_host(&state.known_hosts(), &host, port)
}

// ---------- conexões e terminais ----------

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectArgs {
    #[serde(flatten)]
    params: ConnectParams,
    /// Usa a senha guardada no cofre para este host, se a do formulário vier vazia.
    host_id: Option<String>,
}

#[tauri::command]
async fn ssh_connect(app: AppHandle, state: S<'_>, args: ConnectArgs) -> Result<String, String> {
    let mut p = args.params;
    if let Some(hid) = args.host_id.as_deref() {
        let missing_pw = p.password.as_deref().unwrap_or("").is_empty();
        let missing_pp = p.passphrase.as_deref().unwrap_or("").is_empty();
        if p.auth == "key" && missing_pp {
            p.passphrase = config::secret_get(hid);
        } else if p.auth != "key" && missing_pw {
            p.password = config::secret_get(hid);
        }
    }
    if p.port == 0 {
        p.port = 22;
    }
    let handle = ssh::connect(&p, &state.known_hosts()).await?;
    let id = state.id("c");
    state.conns.lock().unwrap().insert(id.clone(), Arc::new(Conn::new(id.clone(), handle)));
    let _ = app.emit("conn-open", &id);
    Ok(id)
}

#[tauri::command]
async fn ssh_disconnect(state: S<'_>, conn_id: String) -> Result<(), String> {
    let conn = state.conns.lock().unwrap().remove(&conn_id);
    let shells: Vec<Arc<Shell>> = {
        let mut map = state.shells.lock().unwrap();
        let ids: Vec<String> = map.values().filter(|s| s.conn_id == conn_id).map(|s| s.id.clone()).collect();
        ids.iter().filter_map(|i| map.remove(i)).collect()
    };
    for s in shells {
        s.close().await;
    }
    if let Some(c) = conn {
        c.close().await;
    }
    Ok(())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ShellExit {
    shell_id: String,
    conn_id: String,
    code: Option<u32>,
}

#[tauri::command]
async fn shell_open(
    app: AppHandle,
    state: S<'_>,
    conn_id: String,
    cols: u32,
    rows: u32,
    on_data: Channel<InvokeResponseBody>,
) -> Result<String, String> {
    let conn = state.conn(&conn_id)?;
    let id = state.id("s");
    let (app2, sid, cid) = (app.clone(), id.clone(), conn_id.clone());
    let shell = ssh::open_shell(&conn, id.clone(), cols, rows, channel_sink(on_data), move |code| {
        let _ = app2.emit("shell-exit", ShellExit { shell_id: sid, conn_id: cid, code });
    })
    .await?;
    state.shells.lock().unwrap().insert(id.clone(), shell);
    Ok(id)
}

#[tauri::command]
fn shell_attach(state: S, shell_id: String, on_data: Channel<InvokeResponseBody>) -> Result<bool, String> {
    let shell = state.shell(&shell_id)?;
    shell.attach(channel_sink(on_data));
    Ok(!shell.closed.load(Ordering::SeqCst))
}

/// Pasta atual do terminal, quando o shell a anuncia (OSC 7 ou título usuário@host: pasta).
#[tauri::command]
fn shell_cwd(state: S, shell_id: String) -> Result<Option<String>, String> {
    Ok(state.shell(&shell_id)?.cwd())
}

#[tauri::command]
async fn shell_write(state: S<'_>, shell_id: String, data: String) -> Result<(), String> {
    state.shell(&shell_id)?.write(data.as_bytes()).await
}

#[tauri::command]
async fn shell_resize(state: S<'_>, shell_id: String, cols: u32, rows: u32) -> Result<(), String> {
    state.shell(&shell_id)?.resize(cols.max(2), rows.max(2)).await
}

#[tauri::command]
async fn shell_close(state: S<'_>, shell_id: String) -> Result<(), String> {
    let shell = state.shells.lock().unwrap().remove(&shell_id);
    if let Some(s) = shell {
        s.close().await;
    }
    Ok(())
}

#[tauri::command]
async fn ssh_exec(state: S<'_>, conn_id: String, command: String, timeout_secs: Option<u64>) -> Result<ExecOutput, String> {
    let conn = state.conn(&conn_id)?;
    conn.exec(&command, Duration::from_secs(timeout_secs.unwrap_or(60))).await
}

// ---------- janelas destacadas ----------

#[tauri::command]
async fn popout_open(app: AppHandle, shell_id: String, title: String, x: Option<f64>, y: Option<f64>) -> Result<(), String> {
    let label = format!("term-{shell_id}");
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = WebviewUrl::App(format!("index.html?popout={shell_id}").into());
    let mut b = WebviewWindowBuilder::new(&app, label, url)
        .title(format!("{title} — Pofuminal"))
        .inner_size(900.0, 560.0)
        .min_inner_size(420.0, 240.0)
        .transparent(true)
        .effects(EffectsBuilder::new().effect(Effect::Mica).build());
    if let (Some(x), Some(y)) = (x, y) {
        b = b.position((x - 120.0).max(0.0), (y - 20.0).max(0.0));
    }
    b.build().map_err(err)?;
    Ok(())
}

#[tauri::command]
fn popout_close(app: AppHandle, shell_id: String) {
    if let Some(w) = app.get_webview_window(&format!("term-{shell_id}")) {
        let _ = w.destroy();
    }
}

// ---------- arquivos (SFTP) ----------

async fn with_sftp<T, F, Fut>(state: &AppState, conn_id: &str, f: F) -> Result<T, String>
where
    F: Fn(Arc<russh_sftp::client::SftpSession>) -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let conn = state.conn(conn_id)?;
    let s = conn.sftp().await?;
    match f(s).await {
        Ok(v) => Ok(v),
        Err(e) => {
            // Canal SFTP pode ter caído sem derrubar a conexão: tenta uma vez de novo.
            if e.contains("closed") || e.contains("Timeout") || e.contains("timeout") {
                conn.reset_sftp().await;
                let s = conn.sftp().await?;
                return f(s).await;
            }
            Err(e)
        }
    }
}

#[tauri::command]
async fn sftp_home(state: S<'_>, conn_id: String) -> Result<String, String> {
    with_sftp(&state, &conn_id, |s| async move { sftp::home(&s).await }).await
}

#[tauri::command]
async fn sftp_list(state: S<'_>, conn_id: String, path: String) -> Result<Vec<sftp::Entry>, String> {
    with_sftp(&state, &conn_id, |s| {
        let p = path.clone();
        async move { sftp::list(&s, &p).await }
    })
    .await
}

#[tauri::command]
async fn sftp_mkdir(state: S<'_>, conn_id: String, path: String) -> Result<(), String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    s.create_dir(path).await.map_err(err)
}

#[tauri::command]
async fn sftp_create_file(state: S<'_>, conn_id: String, path: String) -> Result<(), String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    if s.try_exists(path.clone()).await.unwrap_or(false) {
        return Err("Já existe um item com esse nome".into());
    }
    sftp::write_text(&s, &path, "").await
}

#[tauri::command]
async fn sftp_rename(state: S<'_>, conn_id: String, from: String, to: String) -> Result<(), String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    s.rename(from, to).await.map_err(err)
}

#[tauri::command]
async fn sftp_remove(state: S<'_>, conn_id: String, paths: Vec<String>) -> Result<(), String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    for p in paths {
        sftp::remove(&s, &p).await?;
    }
    Ok(())
}

#[tauri::command]
async fn sftp_read_text(state: S<'_>, conn_id: String, path: String) -> Result<String, String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    sftp::read_text(&s, &path).await
}

#[tauri::command]
async fn sftp_write_text(state: S<'_>, conn_id: String, path: String, content: String) -> Result<(), String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    sftp::write_text(&s, &path, &content).await
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct TransferEvent {
    id: String,
    file: String,
    done: u64,
    total: u64,
}

struct EmitProgress {
    app: AppHandle,
    id: String,
    cancel: Arc<AtomicBool>,
    last: Mutex<std::time::Instant>,
}

impl sftp::Progress for EmitProgress {
    fn report(&self, file: &str, done: u64, total: u64) {
        let mut last = self.last.lock().unwrap();
        if last.elapsed() < Duration::from_millis(120) && done < total {
            return;
        }
        *last = std::time::Instant::now();
        let _ = self.app.emit("transfer", TransferEvent { id: self.id.clone(), file: file.to_string(), done, total });
    }
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

fn start_transfer(app: &AppHandle, state: &AppState, id: &str) -> EmitProgress {
    let flag = Arc::new(AtomicBool::new(false));
    state.transfers.lock().unwrap().insert(id.to_string(), flag.clone());
    EmitProgress { app: app.clone(), id: id.to_string(), cancel: flag, last: Mutex::new(std::time::Instant::now()) }
}

#[tauri::command]
async fn sftp_upload(
    app: AppHandle,
    state: S<'_>,
    conn_id: String,
    local_paths: Vec<String>,
    remote_dir: String,
    transfer_id: String,
) -> Result<u64, String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    let progress = start_transfer(&app, &state, &transfer_id);
    let r = sftp::upload(&s, &local_paths, &remote_dir, &progress).await;
    state.transfers.lock().unwrap().remove(&transfer_id);
    r
}

#[tauri::command]
async fn sftp_download(
    app: AppHandle,
    state: S<'_>,
    conn_id: String,
    remote_paths: Vec<String>,
    local_dir: String,
    transfer_id: String,
) -> Result<u64, String> {
    let s = state.conn(&conn_id)?.sftp().await?;
    let progress = start_transfer(&app, &state, &transfer_id);
    let r = sftp::download(&s, &remote_paths, std::path::Path::new(&local_dir), &progress).await;
    state.transfers.lock().unwrap().remove(&transfer_id);
    r
}

#[tauri::command]
fn transfer_cancel(state: S, transfer_id: String) {
    if let Some(f) = state.transfers.lock().unwrap().get(&transfer_id) {
        f.store(true, Ordering::SeqCst);
    }
}

// ---------- fluxos ----------

#[tauri::command]
fn flow_run(app: AppHandle, state: S, flow_id: String) -> Result<bool, String> {
    let (flows, hosts) = flows::parse_flows(&state.config.read().unwrap());
    let flow = flows.into_iter().find(|f| f.id == flow_id).ok_or("Fluxo não encontrado (salve antes de rodar)")?;
    Ok(flows::spawn_run(state.flow_env(&app), state.flows.clone(), flow, hosts, "Execução manual"))
}

#[tauri::command]
fn flow_cancel(state: S, flow_id: String) -> bool {
    state.flows.cancel(&flow_id)
}

#[tauri::command]
fn flow_running(state: S) -> Vec<String> {
    state.flows.running_ids()
}

// ---------- inicialização ----------

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&dir)?;
            let state = Arc::new(AppState::new(dir));
            app.manage(state.clone());

            // Agendador de fluxos.
            let env = state.flow_env(app.handle());
            let cfg_state = state.clone();
            tauri::async_runtime::spawn(flows::scheduler(env, state.flows.clone(), move || {
                cfg_state.config.read().unwrap().clone()
            }));

            // Ícone na bandeja: mantém os fluxos agendados vivos com a janela fechada.
            let open = MenuItem::with_id(app, "open", "Abrir Pofuminal", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main")
                .tooltip("Pofuminal")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let tauri::tray::TrayIconEvent::DoubleClick { .. } = ev {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label().to_string();
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } if label == "main" => {
                    let state = window.state::<Arc<AppState>>();
                    if state.keep_in_tray() {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
                tauri::WindowEvent::Destroyed => {
                    if let Some(id) = label.strip_prefix("term-") {
                        let _ = window.app_handle().emit_to("main", "popout-closed", id.to_string());
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            config_load,
            config_save,
            app_exit,
            data_dir,
            secret_set,
            secret_delete,
            secret_exists,
            hostkey_forget,
            ssh_connect,
            ssh_disconnect,
            shell_open,
            shell_attach,
            shell_cwd,
            shell_write,
            shell_resize,
            shell_close,
            ssh_exec,
            popout_open,
            popout_close,
            sftp_home,
            sftp_list,
            sftp_mkdir,
            sftp_create_file,
            sftp_rename,
            sftp_remove,
            sftp_read_text,
            sftp_write_text,
            sftp_upload,
            sftp_download,
            transfer_cancel,
            flow_run,
            flow_cancel,
            flow_running,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Pofuminal");
}
