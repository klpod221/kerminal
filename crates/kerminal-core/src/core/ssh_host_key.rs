// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::error::AppError;
use russh_keys::{
    check_known_hosts_path, learn_known_hosts_path,
    key::PublicKey,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SshHostKeyStatus {
    Known,
    Unknown,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHostKeyInspection {
    pub algorithm: String,
    pub fingerprint: String,
    pub host: String,
    pub port: u16,
    pub status: SshHostKeyStatus,
}

pub fn get_default_known_hosts_path() -> PathBuf {
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("com.klpod221.kerminal");
    std::fs::create_dir_all(&data_dir).ok();
    data_dir.join("known_hosts")
}

pub fn classify_key_status(
    host: &str,
    port: u16,
    key: &PublicKey,
    known_hosts_path: &Path,
) -> SshHostKeyStatus {
    if !known_hosts_path.exists() {
        return SshHostKeyStatus::Unknown;
    }
    match check_known_hosts_path(host, port, key, known_hosts_path) {
        Ok(true) => SshHostKeyStatus::Known,
        // Host is not present in known_hosts yet.
        Ok(false) => SshHostKeyStatus::Unknown,
        // A different key is recorded for this host: possible MITM.
        Err(russh_keys::Error::KeyChanged { .. }) => SshHostKeyStatus::Changed,
        Err(_) => SshHostKeyStatus::Unknown,
    }
}

/// Removes plain (non-hashed) known_hosts entries for `host`/`port` so a rotated key can be trusted.
fn remove_host_entries(host: &str, port: u16, path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let content = std::fs::read_to_string(path)?;
    let bracketed = format!("[{host}]:{port}");
    let kept: Vec<&str> = content
        .lines()
        .filter(|line| {
            let first = line.split_whitespace().next().unwrap_or("");
            !first.split(',').any(|h| {
                h == bracketed || (port == 22 && h == host)
            })
        })
        .collect();
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    std::fs::write(path, out)
}

pub async fn probe_server_key(host: &str, port: u16) -> Result<PublicKey, AppError> {
    let captured = Arc::new(Mutex::new(None));
    let handler = HostKeyProbeHandler {
        captured: Arc::clone(&captured),
    };
    let config = Arc::new(russh::client::Config {
        inactivity_timeout: Some(Duration::from_secs(8)),
        ..Default::default()
    });
    let connect = russh::client::connect(config, (host, port), handler);
    let _ = tokio::time::timeout(Duration::from_secs(8), connect).await;

    let captured_key = captured
        .lock()
        .map_err(|_| AppError::terminal_error("Lock poisoned"))?
        .clone();

    captured_key.ok_or_else(|| AppError::terminal_error("Failed to probe SSH host key"))
}

pub async fn inspect_host_key(
    host: &str,
    port: u16,
    known_hosts_path: Option<&Path>,
) -> Result<SshHostKeyInspection, AppError> {
    let key = probe_server_key(host, port).await?;
    let default_path = get_default_known_hosts_path();
    let path = known_hosts_path.unwrap_or(&default_path);
    let status = classify_key_status(host, port, &key, path);

    Ok(SshHostKeyInspection {
        algorithm: key.name().to_string(),
        fingerprint: key.fingerprint(),
        host: host.to_string(),
        port,
        status,
    })
}

pub async fn trust_host_key(
    host: &str,
    port: u16,
    expected_fingerprint: &str,
    known_hosts_path: Option<&Path>,
) -> Result<SshHostKeyInspection, AppError> {
    let key = probe_server_key(host, port).await?;

    if key.fingerprint() != expected_fingerprint {
        return Err(AppError::terminal_error("Host key changed during verification"));
    }

    let default_path = get_default_known_hosts_path();
    let path = known_hosts_path.unwrap_or(&default_path);
    remove_host_entries(host, port, path)
        .map_err(|e| AppError::terminal_error(format!("Failed to update known_hosts: {}", e)))?;
    learn_known_hosts_path(host, port, &key, path)
        .map_err(|e| AppError::terminal_error(format!("Failed to write known_hosts: {}", e)))?;

    Ok(SshHostKeyInspection {
        algorithm: key.name().to_string(),
        fingerprint: key.fingerprint(),
        host: host.to_string(),
        port,
        status: SshHostKeyStatus::Known,
    })
}

struct HostKeyProbeHandler {
    captured: Arc<Mutex<Option<PublicKey>>>,
}

#[async_trait::async_trait]
impl russh::client::Handler for HostKeyProbeHandler {
    type Error = russh::Error;

    async fn check_server_key(&mut self, server_public_key: &PublicKey) -> Result<bool, Self::Error> {
        if let Ok(mut captured) = self.captured.lock() {
            *captured = Some(server_public_key.clone());
        }
        Ok(false) // Abort connection
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_key_status_distinguishes_unknown_and_changed() {
        let dir = tempfile::tempdir().unwrap();
        let kh_path = dir.path().join("known_hosts");

        let kp1 = russh_keys::key::KeyPair::generate_ed25519().unwrap();
        let kp2 = russh_keys::key::KeyPair::generate_ed25519().unwrap();
        let pk1 = kp1.clone_public_key().unwrap();
        let pk2 = kp2.clone_public_key().unwrap();

        // Missing file -> Unknown
        assert_eq!(
            classify_key_status("example.com", 22, &pk1, &kh_path),
            SshHostKeyStatus::Unknown
        );

        // Trust kp1 -> Known for kp1, Unknown for different host, Changed for kp2
        learn_known_hosts_path("example.com", 22, &pk1, &kh_path).unwrap();
        assert_eq!(
            classify_key_status("example.com", 22, &pk1, &kh_path),
            SshHostKeyStatus::Known
        );
        assert_eq!(
            classify_key_status("other.example.com", 22, &pk1, &kh_path),
            SshHostKeyStatus::Unknown
        );
        assert_eq!(
            classify_key_status("example.com", 22, &pk2, &kh_path),
            SshHostKeyStatus::Changed
        );
    }
}

