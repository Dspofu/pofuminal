//! Configuração local (hosts, ações, fluxos, preferências) e segredos no cofre do sistema.
//!
//! Senhas nunca vão para o config.json: ficam no Gerenciador de Credenciais do Windows
//! (Keychain no macOS, Secret Service no Linux) e o frontend não tem como lê-las de volta.

use std::path::{Path, PathBuf};

use crate::ssh::err;

const SERVICE: &str = "pofuminal";

pub fn config_file(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn known_hosts_file(dir: &Path) -> PathBuf {
    dir.join("known_hosts")
}

pub fn load(dir: &Path) -> serde_json::Value {
    std::fs::read_to_string(config_file(dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null)
}

/// Grava em arquivo temporário e renomeia, para nunca deixar um config.json pela metade.
pub fn save(dir: &Path, value: &serde_json::Value) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(err)?;
    let tmp = dir.join("config.json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(err)?;
    std::fs::write(&tmp, text).map_err(err)?;
    let target = config_file(dir);
    if target.exists() {
        let _ = std::fs::copy(&target, dir.join("config.json.bak"));
    }
    std::fs::rename(&tmp, &target).map_err(err)
}

pub fn secret_set(host_id: &str, secret: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICE, host_id)
        .and_then(|e| e.set_password(secret))
        .map_err(|e| format!("Não foi possível salvar no cofre do sistema: {e}"))
}

pub fn secret_get(host_id: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, host_id).ok()?.get_password().ok()
}

pub fn secret_delete(host_id: &str) -> Result<(), String> {
    match keyring::Entry::new(SERVICE, host_id).and_then(|e| e.delete_credential()) {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
