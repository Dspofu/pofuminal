//! Gerenciador de arquivos remoto sobre SFTP (subsistema padrão do OpenSSH: nada a instalar no servidor).

use std::path::{Path, PathBuf};

use russh_sftp::client::SftpSession;
use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::ssh::err;

const CHUNK: usize = 64 * 1024;
/// Arquivos maiores que isso não abrem no editor embutido.
pub const TEXT_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub size: u64,
    pub mtime: Option<u32>,
    pub mode: Option<u32>,
    pub perms: String,
    pub owner: Option<String>,
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

fn base_name(p: &str) -> &str {
    p.trim_end_matches('/').rsplit('/').next().unwrap_or(p)
}

fn perms_string(mode: Option<u32>, kind: &str) -> String {
    let Some(m) = mode else { return String::new() };
    let t = match kind {
        "dir" => 'd',
        "link" => 'l',
        _ => '-',
    };
    let mut s = String::with_capacity(10);
    s.push(t);
    for shift in [6u32, 3, 0] {
        let b = (m >> shift) & 7;
        s.push(if b & 4 != 0 { 'r' } else { '-' });
        s.push(if b & 2 != 0 { 'w' } else { '-' });
        s.push(if b & 1 != 0 { 'x' } else { '-' });
    }
    s
}

pub async fn home(sftp: &SftpSession) -> Result<String, String> {
    sftp.canonicalize(".").await.map(|s| s.to_string()).map_err(err)
}

pub async fn list(sftp: &SftpSession, dir: &str) -> Result<Vec<Entry>, String> {
    let rd = sftp.read_dir(dir).await.map_err(|e| format!("Não foi possível abrir {dir}: {e}"))?;
    let mut items: Vec<Entry> = Vec::new();
    for e in rd {
        let name = e.file_name().to_string();
        if name == "." || name == ".." {
            continue;
        }
        let meta = e.metadata();
        let ft = e.file_type();
        let mut kind = if ft.is_dir() {
            "dir"
        } else if ft.is_symlink() {
            "link"
        } else {
            "file"
        };
        let path = join(dir, &name);
        // Link para pasta se comporta como pasta no navegador.
        if kind == "link" {
            if let Ok(m) = sftp.metadata(path.clone()).await {
                if m.is_dir() {
                    kind = "linkdir";
                }
            }
        }
        items.push(Entry {
            perms: perms_string(meta.permissions, if kind == "linkdir" { "link" } else { kind }),
            name,
            path,
            kind,
            size: meta.size.unwrap_or(0),
            mtime: meta.mtime,
            mode: meta.permissions,
            owner: meta.user.clone(),
        });
    }
    items.sort_by(|a, b| {
        let da = a.kind == "dir" || a.kind == "linkdir";
        let db = b.kind == "dir" || b.kind == "linkdir";
        db.cmp(&da).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(items)
}

/// Remove arquivo ou pasta (recursivo). Links são removidos sem seguir o destino.
pub async fn remove(sftp: &SftpSession, path: &str) -> Result<(), String> {
    let meta = sftp.symlink_metadata(path).await.map_err(err)?;
    if meta.is_dir() {
        let mut stack = vec![(path.to_string(), false)];
        while let Some((dir, visited)) = stack.pop() {
            if visited {
                sftp.remove_dir(dir.clone()).await.map_err(|e| format!("{dir}: {e}"))?;
                continue;
            }
            stack.push((dir.clone(), true));
            for e in sftp.read_dir(dir.clone()).await.map_err(err)? {
                let name = e.file_name().to_string();
                if name == "." || name == ".." {
                    continue;
                }
                let p = join(&dir, &name);
                if e.file_type().is_dir() {
                    stack.push((p, false));
                } else {
                    sftp.remove_file(p.clone()).await.map_err(|e| format!("{p}: {e}"))?;
                }
            }
        }
        Ok(())
    } else {
        sftp.remove_file(path).await.map_err(|e| format!("{path}: {e}"))
    }
}

pub async fn read_text(sftp: &SftpSession, path: &str) -> Result<String, String> {
    let meta = sftp.metadata(path).await.map_err(err)?;
    if meta.size.unwrap_or(0) > TEXT_LIMIT {
        return Err("Arquivo grande demais para o editor (limite de 4 MiB). Baixe-o.".into());
    }
    let bytes = sftp.read(path).await.map_err(err)?;
    if bytes.iter().take(8000).any(|&b| b == 0) {
        return Err("Parece um arquivo binário; baixe-o para abrir.".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub async fn write_text(sftp: &SftpSession, path: &str, content: &str) -> Result<(), String> {
    let mut f = sftp.create(path).await.map_err(err)?;
    f.write_all(content.as_bytes()).await.map_err(err)?;
    f.shutdown().await.map_err(err)
}

/// Progresso de uma transferência; o chamador decide como reportar.
pub trait Progress: Send + Sync {
    fn report(&self, file: &str, done: u64, total: u64);
    fn cancelled(&self) -> bool;
}

pub struct NoProgress;
impl Progress for NoProgress {
    fn report(&self, _: &str, _: u64, _: u64) {}
    fn cancelled(&self) -> bool {
        false
    }
}

struct Job {
    local: PathBuf,
    remote: String,
    size: u64,
}

fn walk_local(root: &Path, remote_root: &str, dirs: &mut Vec<String>, files: &mut Vec<Job>) -> Result<(), String> {
    let meta = std::fs::metadata(root).map_err(|e| format!("{}: {e}", root.display()))?;
    if meta.is_dir() {
        dirs.push(remote_root.to_string());
        for e in std::fs::read_dir(root).map_err(err)? {
            let e = e.map_err(err)?;
            let name = e.file_name().to_string_lossy().into_owned();
            walk_local(&e.path(), &join(remote_root, &name), dirs, files)?;
        }
    } else {
        files.push(Job { local: root.to_path_buf(), remote: remote_root.to_string(), size: meta.len() });
    }
    Ok(())
}

/// Envia arquivos e pastas locais para dentro de `remote_dir`.
pub async fn upload(
    sftp: &SftpSession,
    locals: &[String],
    remote_dir: &str,
    progress: &dyn Progress,
) -> Result<u64, String> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for l in locals {
        let p = Path::new(l);
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        walk_local(p, &join(remote_dir, &name), &mut dirs, &mut files)?;
    }
    for d in &dirs {
        if !sftp.try_exists(d.clone()).await.unwrap_or(false) {
            sftp.create_dir(d.clone()).await.map_err(|e| format!("{d}: {e}"))?;
        }
    }
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut done = 0u64;
    let mut buf = vec![0u8; CHUNK];
    for job in &files {
        let mut src = tokio::fs::File::open(&job.local).await.map_err(|e| format!("{}: {e}", job.local.display()))?;
        let mut dst = sftp.create(job.remote.clone()).await.map_err(|e| format!("{}: {e}", job.remote))?;
        let label = base_name(&job.remote).to_string();
        loop {
            if progress.cancelled() {
                let _ = dst.shutdown().await;
                return Err("Transferência cancelada".into());
            }
            let n = src.read(&mut buf).await.map_err(err)?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n]).await.map_err(err)?;
            done += n as u64;
            progress.report(&label, done, total);
        }
        dst.shutdown().await.map_err(err)?;
        progress.report(&label, done, total);
    }
    Ok(done)
}

/// Baixa arquivos e pastas remotos para dentro de `local_dir`.
pub async fn download(
    sftp: &SftpSession,
    remotes: &[String],
    local_dir: &Path,
    progress: &dyn Progress,
) -> Result<u64, String> {
    let mut files: Vec<Job> = Vec::new();
    for r in remotes {
        let name = base_name(r).to_string();
        let mut stack = vec![(r.clone(), local_dir.join(&name))];
        while let Some((remote, local)) = stack.pop() {
            let meta = sftp.metadata(remote.clone()).await.map_err(|e| format!("{remote}: {e}"))?;
            if meta.is_dir() {
                std::fs::create_dir_all(&local).map_err(|e| format!("{}: {e}", local.display()))?;
                for e in sftp.read_dir(remote.clone()).await.map_err(err)? {
                    let n = e.file_name().to_string();
                    if n == "." || n == ".." {
                        continue;
                    }
                    stack.push((join(&remote, &n), local.join(&n)));
                }
            } else {
                files.push(Job { local, remote, size: meta.size.unwrap_or(0) });
            }
        }
    }
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut done = 0u64;
    let mut buf = vec![0u8; CHUNK];
    for job in &files {
        let mut src = sftp.open(job.remote.clone()).await.map_err(|e| format!("{}: {e}", job.remote))?;
        let mut dst = tokio::fs::File::create(&job.local).await.map_err(|e| format!("{}: {e}", job.local.display()))?;
        let label = base_name(&job.remote).to_string();
        loop {
            if progress.cancelled() {
                drop(dst);
                let _ = tokio::fs::remove_file(&job.local).await;
                return Err("Transferência cancelada".into());
            }
            let n = src.read(&mut buf).await.map_err(err)?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n]).await.map_err(err)?;
            done += n as u64;
            progress.report(&label, done, total);
        }
        dst.flush().await.map_err(err)?;
        progress.report(&label, done, total);
    }
    Ok(done)
}
