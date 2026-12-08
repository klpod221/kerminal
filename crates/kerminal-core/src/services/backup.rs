// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::database::encryption::aes::AESEncryption;
use crate::database::service::DatabaseService;
use crate::database::traits::{Database, Encryptable};
use crate::models::saved_command::{SavedCommand, SavedCommandGroup};
use crate::models::ssh::{SSHGroup, SSHKey, SSHProfile, SSHTunnel};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;

const BACKUP_PBKDF2_ITERATIONS: u32 = 600_000;
const LEGACY_BACKUP_PBKDF2_ITERATIONS: u32 = 100_000;

/// Derive encryption key from password and salt using PBKDF2-HMAC-SHA256.
pub fn derive_key_from_password_with(
    password: &str,
    salt: &[u8; 32],
    iterations: u32,
) -> Result<[u8; 32], String> {
    let mut key: [u8; 32] = Default::default();

    pbkdf2::pbkdf2::<hmac::Hmac<sha2::Sha256>>(password.as_bytes(), salt, iterations, &mut key)
        .map_err(|_| "PBKDF2 calibration failed".to_string())?;

    Ok(key)
}

/// Derive encryption key using the current (strong) iteration count.
pub fn derive_key_from_password(password: &str, salt: &[u8; 32]) -> Result<[u8; 32], String> {
    derive_key_from_password_with(password, salt, BACKUP_PBKDF2_ITERATIONS)
}

/// Serializable backup payload across all user collections.
#[derive(Debug, Serialize, Deserialize)]
pub struct BackupData {
    pub version: String,
    pub created_at: String,
    /// When true, SSH secrets (passwords, private keys) are stored in plaintext inside the payload
    /// (the payload itself is password-encrypted) so the backup can be restored on any device.
    #[serde(default)]
    pub secrets_decrypted: bool,
    pub profiles: Vec<SSHProfile>,
    pub keys: Vec<SSHKey>,
    pub groups: Vec<SSHGroup>,
    pub tunnels: Vec<SSHTunnel>,
    pub saved_commands: Vec<SavedCommand>,
    pub saved_command_groups: Vec<SavedCommandGroup>,
}

/// Encrypts a serialized JSON backup payload with an optional password.
pub fn encrypt_backup_json(json: &str, password: Option<&str>) -> Result<String, String> {
    if let Some(pwd) = password {
        let salt = AESEncryption::generate_salt();
        let key = derive_key_from_password(pwd, &salt)?;
        let encrypted_data = AESEncryption::encrypt(&key, json.as_bytes())
            .map_err(|e| format!("Encryption failed: {}", e))?;

        let mut result = Vec::with_capacity(32 + encrypted_data.len());
        result.extend_from_slice(&salt);
        result.extend_from_slice(&encrypted_data);

        Ok(base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            result,
        ))
    } else {
        Ok(json.to_string())
    }
}

/// Decrypts an optionally password-protected backup payload into JSON.
pub fn decrypt_backup_json(backup_content: &str, password: Option<&str>) -> Result<String, String> {
    if let Some(pwd) = password {
        let encrypted_bytes = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            backup_content.trim(),
        )
        .map_err(|e| format!("Invalid base64 encoding: {}", e))?;

        if encrypted_bytes.len() < 32 {
            return Err("Invalid encrypted backup: too short".to_string());
        }

        let (salt, encrypted_data) = encrypted_bytes.split_at(32);
        let salt_array: [u8; 32] = salt
            .try_into()
            .map_err(|_| "Invalid salt size".to_string())?;

        // Try the current iteration count first, then fall back to legacy backups.
        let mut decrypted_bytes = None;
        for iterations in [BACKUP_PBKDF2_ITERATIONS, LEGACY_BACKUP_PBKDF2_ITERATIONS] {
            let key = derive_key_from_password_with(pwd, &salt_array, iterations)?;
            if let Ok(plain) = AESEncryption::decrypt(&key, encrypted_data) {
                decrypted_bytes = Some(plain);
                break;
            }
        }
        let decrypted_bytes = decrypted_bytes
            .ok_or_else(|| "Decryption failed: wrong password or corrupted backup".to_string())?;

        String::from_utf8(decrypted_bytes)
            .map_err(|e| format!("Invalid UTF-8 in decrypted data: {}", e))
    } else {
        Ok(backup_content.to_string())
    }
}

/// Exports all database collections into JSON or base64-encoded encrypted backup string.
/// With a password, SSH secrets are decrypted into the (password-encrypted) payload so the backup
/// is restorable on other devices. Without a password the device-encrypted form is exported.
pub async fn export_backup(
    database_service: &Arc<Mutex<DatabaseService>>,
    password: Option<String>,
) -> Result<String, String> {
    let service = database_service.lock().await;
    let decrypt_secrets = password.is_some();

    let mut profiles = service
        .get_ssh_profiles(None)
        .await
        .map_err(|e| e.to_string())?;
    let mut keys = service.get_ssh_keys().await.map_err(|e| e.to_string())?;
    if decrypt_secrets {
        let mp = service.get_master_password_manager_arc();
        let mp = mp.read().await;
        for p in profiles.iter_mut() {
            if p.has_encrypted_data() {
                p.decrypt_fields(&*mp).map_err(|e| e.to_string())?;
            }
        }
        for k in keys.iter_mut() {
            if k.has_encrypted_data() {
                k.decrypt_fields(&*mp).map_err(|e| e.to_string())?;
            }
        }
    }
    let groups = service.get_ssh_groups().await.map_err(|e| e.to_string())?;
    let tunnels = service.get_ssh_tunnels().await.map_err(|e| e.to_string())?;
    let saved_commands = service
        .get_saved_commands()
        .await
        .map_err(|e| e.to_string())?;
    let saved_command_groups = service
        .get_saved_command_groups()
        .await
        .map_err(|e| e.to_string())?;
    drop(service);

    let data = BackupData {
        version: "1.1".to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        secrets_decrypted: decrypt_secrets,
        profiles,
        keys,
        groups,
        tunnels,
        saved_commands,
        saved_command_groups,
    };

    let json = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || encrypt_backup_json(&json, password.as_deref()))
        .await
        .map_err(|e| format!("Backup task failed: {e}"))?
}

/// Imports a plain or encrypted backup payload into the local database.
pub async fn import_backup(
    database_service: &Arc<Mutex<DatabaseService>>,
    backup_content: String,
    password: Option<String>,
) -> Result<String, String> {
    let json_content = tokio::task::spawn_blocking(move || {
        decrypt_backup_json(&backup_content, password.as_deref())
    })
    .await
    .map_err(|e| format!("Backup task failed: {e}"))??;
    let mut data: BackupData =
        serde_json::from_str(&json_content).map_err(|e| format!("Invalid backup file: {}", e))?;

    let service = database_service.lock().await;

    // Re-encrypt secrets for this device BEFORE writing anything (fail early, no partial import).
    if data.secrets_decrypted {
        let mp = service.get_master_password_manager_arc();
        let mp = mp.read().await;
        for p in data.profiles.iter_mut() {
            if p.has_encrypted_data() {
                p.encrypt_fields(&*mp).map_err(|e| e.to_string())?;
            }
        }
        for k in data.keys.iter_mut() {
            if k.has_encrypted_data() {
                k.encrypt_fields(&*mp).map_err(|e| e.to_string())?;
            }
        }
    }

    let local_db_lock = service.get_local_database();
    let local_db = local_db_lock.write().await;

    for group in data.groups {
        local_db
            .save_ssh_group(&group)
            .await
            .map_err(|e| e.to_string())?;
    }
    for key in data.keys {
        local_db
            .save_ssh_key(&key)
            .await
            .map_err(|e| e.to_string())?;
    }
    for profile in data.profiles {
        local_db
            .save_ssh_profile(&profile)
            .await
            .map_err(|e| e.to_string())?;
    }
    for tunnel in data.tunnels {
        local_db
            .save_ssh_tunnel(&tunnel)
            .await
            .map_err(|e| e.to_string())?;
    }
    for command in data.saved_commands {
        local_db
            .save_saved_command(&command)
            .await
            .map_err(|e| e.to_string())?;
    }
    for group in data.saved_command_groups {
        local_db
            .save_saved_command_group(&group)
            .await
            .map_err(|e| e.to_string())?;
    }

    Ok("Backup imported successfully".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip_and_wrong_password() {
        let payload = r#"{"version":"1.0","test":true}"#;
        let encrypted = encrypt_backup_json(payload, Some("secret-pass")).expect("encrypt");
        assert_ne!(encrypted, payload);

        let decrypted = decrypt_backup_json(&encrypted, Some("secret-pass")).expect("decrypt");
        assert_eq!(decrypted, payload);

        let wrong = decrypt_backup_json(&encrypted, Some("wrong-pass"));
        assert!(wrong.is_err());
    }
}
