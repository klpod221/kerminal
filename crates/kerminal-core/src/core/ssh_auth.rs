// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use russh::client::{Handle, Handler};
use russh::keys::{
    check_known_hosts_path, decode_secret_key, load_openssh_certificate, load_secret_key,
    PrivateKey, PrivateKeyWithHashAlg, PublicKey,
};

use crate::models::ssh::key::ResolvedSSHKey;
use crate::models::ssh::profile::AuthData;

/// Strict known_hosts check shared across all SSH client handlers.
pub fn is_known_host_key(
    host: &str,
    port: u16,
    server_public_key: &PublicKey,
    known_hosts_path: &Path,
) -> bool {
    if known_hosts_path.as_os_str().is_empty() || !known_hosts_path.exists() {
        return false;
    }

    matches!(
        check_known_hosts_path(host, port, server_public_key, known_hosts_path),
        Ok(true)
    )
}

/// Loads a private key from either a file path (if it exists) or inline PEM/OpenSSH key text.
pub fn load_secret_key_from_str_or_path(
    key_or_path: &str,
    passphrase: Option<&str>,
) -> Result<PrivateKey, String> {
    if Path::new(key_or_path).exists() {
        load_secret_key(key_or_path, passphrase)
            .map_err(|e| format!("Failed to load SSH key: {e}"))
    } else {
        decode_secret_key(key_or_path, passphrase)
            .map_err(|e| format!("Failed to parse SSH key: {e}"))
    }
}

/// Loads an OpenSSH certificate from a file path or inline certificate text and authenticates.
async fn authenticate_certificate<H: Handler>(
    session: &mut Handle<H>,
    username: &str,
    certificate: &str,
    private_key: &str,
    passphrase: Option<&str>,
) -> Result<bool, String> {
    let key = load_secret_key_from_str_or_path(private_key, passphrase)?;

    let cert = if Path::new(certificate).exists() {
        load_openssh_certificate(certificate)
            .map_err(|e| format!("Failed to load SSH certificate: {e}"))?
    } else {
        let mut tmp = tempfile::NamedTempFile::new()
            .map_err(|e| format!("Failed to stage inline SSH certificate: {e}"))?;
        tmp.write_all(certificate.as_bytes())
            .and_then(|_| tmp.flush())
            .map_err(|e| format!("Failed to write inline SSH certificate: {e}"))?;
        load_openssh_certificate(tmp.path())
            .map_err(|e| format!("Failed to parse SSH certificate: {e}"))?
    };

    let hash_alg = session
        .best_supported_rsa_hash()
        .await
        .ok()
        .flatten()
        .flatten();
    session
        .authenticate_openssh_cert(
            username,
            PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
            cert,
        )
        .await
        .map(|res| res.success())
        .map_err(|e| format!("Certificate authentication error: {e}"))
}

/// Authenticates an already-connected `russh` session using `AuthData` without holding any locks.
pub async fn authenticate_with_auth_data<H: Handler>(
    session: &mut Handle<H>,
    username: &str,
    auth_data: &AuthData,
    resolved_key: Option<&ResolvedSSHKey>,
) -> Result<bool, String> {
    match auth_data {
        AuthData::Password { password } => session
            .authenticate_password(username, password)
            .await
            .map(|res| res.success())
            .map_err(|e| format!("Password authentication error: {e}")),
        AuthData::KeyReference { key_id } => {
            let key_data = resolved_key.ok_or_else(|| {
                format!("No resolved key data provided for KeyReference {key_id}")
            })?;
            let key = load_secret_key_from_str_or_path(
                &key_data.private_key,
                key_data.passphrase.as_deref(),
            )?;
            let hash_alg = session
                .best_supported_rsa_hash()
                .await
                .ok()
                .flatten()
                .flatten();
            session
                .authenticate_publickey(
                    username,
                    PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                )
                .await
                .map(|res| res.success())
                .map_err(|e| format!("SSH key authentication error: {e}"))
        }
        AuthData::Certificate {
            certificate,
            private_key,
            ..
        } => {
            let passphrase = resolved_key.and_then(|k| k.passphrase.as_deref());
            authenticate_certificate(session, username, certificate, private_key, passphrase).await
        }
    }
}
