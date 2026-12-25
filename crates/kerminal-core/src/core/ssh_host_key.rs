// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::error::AppError;
use russh::keys::{
    check_known_hosts_path, known_hosts::learn_known_hosts_path, HashAlg, PublicKey,
    PublicKeyBase64,
};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_KNOWN_HOSTS_BYTES: u64 = 4 * 1024 * 1024;
static KNOWN_HOSTS_LOCK: Mutex<()> = Mutex::new(());
static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SshHostKeyStatus {
    Known,
    Unknown,
    Changed,
    Revoked,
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

fn validate_known_hosts_file(path: &Path) -> Result<(), AppError> {
    if !path.exists() && path.symlink_metadata().is_err() {
        return Ok(());
    }
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| AppError::terminal_error(format!("Failed to inspect known_hosts: {e}")))?;
    if meta.file_type().is_symlink() {
        return Err(AppError::terminal_error(
            "Refusing to use symlinked known_hosts file",
        ));
    }
    if meta.len() > MAX_KNOWN_HOSTS_BYTES {
        return Err(AppError::terminal_error(
            "known_hosts file exceeds maximum allowed size (4 MB)",
        ));
    }
    Ok(())
}

fn host_pattern_matches(pattern: &str, host: &str, port: u16) -> bool {
    let bracketed = format!("[{host}]:{port}");
    pattern.split(',').any(|entry| {
        entry == "*" || entry == bracketed || (port == 22 && entry == host)
    })
}

fn is_revoked_entry(content: &str, host: &str, port: u16, key: &PublicKey) -> bool {
    let key_b64 = key.public_key_base64();
    let key_fp = key.fingerprint(HashAlg::Sha256).to_string();
    for line in content.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed
            .strip_prefix("@revoked ")
            .or_else(|| trimmed.strip_prefix("@REVOKED "))
        else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let Some(hosts_field) = parts.next() else {
            continue;
        };
        if !host_pattern_matches(hosts_field, host, port) {
            continue;
        }
        let _algo = parts.next();
        if let Some(key_data) = parts.next() {
            if key_data == key_b64 || key_data == key_fp {
                return true;
            }
        }
    }
    false
}

fn atomic_write_file(path: &Path, content: &str) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!("known_hosts.tmp.{}.{seq}", std::process::id());
    let tmp_path = parent.join(tmp_name);

    let write_res = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    write_res
}

fn classify_key_status_unlocked(
    host: &str,
    port: u16,
    key: &PublicKey,
    known_hosts_path: &Path,
) -> SshHostKeyStatus {
    if validate_known_hosts_file(known_hosts_path).is_err() {
        return SshHostKeyStatus::Unknown;
    }
    if !known_hosts_path.exists() {
        return SshHostKeyStatus::Unknown;
    }
    if let Ok(content) = std::fs::read_to_string(known_hosts_path) {
        if is_revoked_entry(&content, host, port, key) {
            return SshHostKeyStatus::Revoked;
        }
    }
    match check_known_hosts_path(host, port, key, known_hosts_path) {
        Ok(true) => SshHostKeyStatus::Known,
        // Host is not present in known_hosts yet.
        Ok(false) => SshHostKeyStatus::Unknown,
        // A different key is recorded for this host: possible MITM.
        Err(russh::keys::Error::KeyChanged { .. }) => SshHostKeyStatus::Changed,
        Err(_) => SshHostKeyStatus::Unknown,
    }
}

pub fn classify_key_status(
    host: &str,
    port: u16,
    key: &PublicKey,
    known_hosts_path: &Path,
) -> SshHostKeyStatus {
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    classify_key_status_unlocked(host, port, key, known_hosts_path)
}

/// Removes plain (non-hashed) known_hosts entries for `host`/`port` so a rotated key can be trusted.
/// Preserves `@revoked` entries so revoked keys are never silently dropped.
fn remove_host_entries(host: &str, port: u16, path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let content = std::fs::read_to_string(path)?;
    let kept: Vec<&str> = content
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with("@revoked ") || trimmed.starts_with("@REVOKED ") {
                return true;
            }
            let first = trimmed.split_whitespace().next().unwrap_or("");
            !host_pattern_matches(first, host, port)
        })
        .collect();
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    atomic_write_file(path, &out)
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
        algorithm: key.algorithm().to_string(),
        fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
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

    if key.fingerprint(HashAlg::Sha256).to_string() != expected_fingerprint {
        return Err(AppError::terminal_error("Host key changed during verification"));
    }

    let default_path = get_default_known_hosts_path();
    let path = known_hosts_path.unwrap_or(&default_path);
    {
        let _guard = KNOWN_HOSTS_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        validate_known_hosts_file(path)?;
        if classify_key_status_unlocked(host, port, &key, path) == SshHostKeyStatus::Revoked {
            return Err(AppError::terminal_error(
                "Refusing to trust a host key marked @revoked in known_hosts",
            ));
        }
        remove_host_entries(host, port, path)
            .map_err(|e| AppError::terminal_error(format!("Failed to update known_hosts: {}", e)))?;
        learn_known_hosts_path(host, port, &key, path)
            .map_err(|e| AppError::terminal_error(format!("Failed to write known_hosts: {}", e)))?;
    }

    Ok(SshHostKeyInspection {
        algorithm: key.algorithm().to_string(),
        fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        host: host.to_string(),
        port,
        status: SshHostKeyStatus::Known,
    })
}

struct HostKeyProbeHandler {
    captured: Arc<Mutex<Option<PublicKey>>>,
}

impl russh::client::Handler for HostKeyProbeHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        if let Ok(mut captured) = self.captured.lock() {
            *captured = Some(server_public_key.public_key());
        }
        Ok(false) // Abort connection
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random_ed25519_keypair() -> russh::keys::PrivateKey {
        use rand::RngCore;
        let mut seed = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut seed);
        russh::keys::PrivateKey::from(russh::keys::ssh_key::private::Ed25519Keypair::from_seed(
            &seed,
        ))
    }

    #[test]
    fn classify_key_status_distinguishes_unknown_and_changed() {
        let dir = tempfile::tempdir().unwrap();
        let kh_path = dir.path().join("known_hosts");

        let kp1 = random_ed25519_keypair();
        let kp2 = random_ed25519_keypair();
        let pk1 = kp1.public_key().clone();
        let pk2 = kp2.public_key().clone();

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

    #[test]
    fn revoked_entry_is_detected_and_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let kh_path = dir.path().join("known_hosts");
        let kp = random_ed25519_keypair();
        let pk = kp.public_key().clone();

        let revoked_line = format!(
            "@revoked example.com {} {}\n",
            pk.algorithm(),
            pk.public_key_base64()
        );
        atomic_write_file(&kh_path, &revoked_line).unwrap();

        assert_eq!(
            classify_key_status("example.com", 22, &pk, &kh_path),
            SshHostKeyStatus::Revoked
        );
        remove_host_entries("example.com", 22, &kh_path).unwrap();
        assert_eq!(
            classify_key_status("example.com", 22, &pk, &kh_path),
            SshHostKeyStatus::Revoked
        );
    }

    #[test]
    fn validate_rejects_symlink_known_hosts() {
        #[cfg(unix)]
        {
            let dir = tempfile::tempdir().unwrap();
            let real = dir.path().join("real");
            let link = dir.path().join("known_hosts");
            atomic_write_file(&real, "").unwrap();
            std::os::unix::fs::symlink(&real, &link).unwrap();
            assert!(validate_known_hosts_file(&link).is_err());
        }
    }
}

