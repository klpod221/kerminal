// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use base64::{engine::general_purpose, Engine as _};
use chrono::{DateTime, Utc};
use log::{debug, error, warn};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use zeroize::Zeroizing;

use crate::database::{
    config::MasterPasswordConfig,
    encryption::{
        device_keys::{
            compute_create_master_password, compute_verify_and_derive, compute_verify_password_hash,
            MasterPasswordEntry,
        },
        DeviceKeyManager, KeychainManager,
    },
    error::{EncryptionError, EncryptionResult},
    traits::EncryptionService,
};

/// Master password manager - orchestrates all master password operations
pub struct MasterPasswordManager {
    device_key_manager: Arc<RwLock<DeviceKeyManager>>,
    keychain_manager: KeychainManager,
    current_device_id: String,
    config: MasterPasswordConfig,
    session_start: Option<DateTime<Utc>>,
}

/// Master password setup request
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupMasterPasswordRequest {
    pub device_name: String,
    pub password: String,
    pub confirm_password: String,
    pub auto_unlock: bool,
    pub use_keychain: bool,
    pub auto_lock_timeout: Option<u32>, // in minutes
}

impl std::fmt::Debug for SetupMasterPasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetupMasterPasswordRequest")
            .field("device_name", &self.device_name)
            .field("password", &"***REDACTED***")
            .field("confirm_password", &"***REDACTED***")
            .field("auto_unlock", &self.auto_unlock)
            .field("use_keychain", &self.use_keychain)
            .field("auto_lock_timeout", &self.auto_lock_timeout)
            .finish()
    }
}

/// Master password verification request
#[derive(Clone)]
pub struct VerifyMasterPasswordRequest {
    pub password: String,
    pub device_id: Option<String>,
}

impl std::fmt::Debug for VerifyMasterPasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifyMasterPasswordRequest")
            .field("password", &"***REDACTED***")
            .field("device_id", &self.device_id)
            .finish()
    }
}

/// Master password status
#[derive(Debug, Clone)]
pub struct MasterPasswordStatus {
    pub is_setup: bool,
    pub is_unlocked: bool,
    pub auto_unlock_enabled: bool,
    pub keychain_available: bool,
    pub session_active: bool,
    pub session_expires_at: Option<DateTime<Utc>>,
    pub loaded_device_count: usize,
}

impl MasterPasswordManager {
    /// Create new master password manager
    pub fn new(current_device_id: String, config: MasterPasswordConfig) -> Self {
        let device_key_manager = Arc::new(RwLock::new(DeviceKeyManager::new(
            current_device_id.clone(),
        )));

        Self {
            device_key_manager,
            keychain_manager: KeychainManager::new("kerminal".to_string()),
            current_device_id,
            config,
            session_start: None,
        }
    }

    /// Setup master password for the first time
    pub async fn setup_master_password(
        &mut self,
        request: SetupMasterPasswordRequest,
    ) -> EncryptionResult<MasterPasswordEntry> {
        self.validate_setup_request(&request)?;

        self.config.auto_unlock = request.auto_unlock && request.use_keychain;
        self.config.use_keychain = request.use_keychain;
        self.config.session_timeout_minutes =
            request.auto_lock_timeout.filter(|&timeout| timeout != 0);

        let device_id = self.current_device_id.clone();
        let password = Zeroizing::new(request.password.clone());
        let config_clone = self.config.clone();

        let artifacts = tokio::task::spawn_blocking(move || {
            compute_create_master_password(device_id, password, config_clone)
        })
        .await
        .map_err(|e| EncryptionError::KeyDerivationFailed(format!("Task join error: {e}")))??;

        let mut manager = self.device_key_manager.write().await;
        let entry = manager.install_created_artifacts(artifacts, &request.password, &self.config);
        self.session_start = Some(Utc::now());

        Ok(entry)
    }

    /// Verify master password
    pub async fn verify_master_password(
        &mut self,
        request: VerifyMasterPasswordRequest,
        stored_entry: &MasterPasswordEntry,
    ) -> EncryptionResult<bool> {
        let device_id = request
            .device_id
            .as_ref()
            .unwrap_or(&self.current_device_id);

        if device_id != &self.current_device_id {
            return self
                .verify_device_password(&request.password, stored_entry)
                .await;
        }

        let password = Zeroizing::new(request.password);
        let entry_clone = stored_entry.clone();
        let derived = tokio::task::spawn_blocking(move || {
            compute_verify_and_derive(password, entry_clone)
        })
        .await
        .map_err(|e| EncryptionError::KeyDerivationFailed(format!("Task join error: {e}")))??;

        if let Some((device_key, shared_key)) = derived {
            let mut manager = self.device_key_manager.write().await;
            manager.install_verified_keys(&stored_entry.device_id, device_key, shared_key);
            self.session_start = Some(Utc::now());
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Try auto-unlock with stored password entry from database
    pub async fn try_auto_unlock_with_entry(
        &mut self,
        entry: &crate::database::encryption::device_keys::MasterPasswordEntry,
    ) -> EncryptionResult<bool> {
        if !self.config.auto_unlock || !self.config.use_keychain {
            return Ok(false);
        }

        let device_id = self.current_device_id.clone();
        let entry_clone = entry.clone();
        let keychain = KeychainManager::new("kerminal".to_string());

        enum AutoUnlockOutcome {
            WithPassword {
                device_key: crate::database::encryption::device_keys::DeviceEncryptionKey,
                shared_key: crate::database::encryption::device_keys::DeviceEncryptionKey,
            },
            WithRawKey(crate::database::encryption::device_keys::DeviceEncryptionKey),
            Failed,
        }

        let outcome = tokio::task::spawn_blocking(move || -> EncryptionResult<AutoUnlockOutcome> {
            if !keychain.is_available() {
                return Ok(AutoUnlockOutcome::Failed);
            }

            if let Ok(Some(pwd)) = keychain.get_master_password(&device_id) {
                let pwd = Zeroizing::new(pwd);
                if let Some((device_key, shared_key)) = compute_verify_and_derive(pwd, entry_clone)? {
                    return Ok(AutoUnlockOutcome::WithPassword {
                        device_key,
                        shared_key,
                    });
                }
            }

            match keychain.get_device_key(&device_id) {
                Ok(Some(mut key_bytes)) => {
                    if key_bytes.len() == 32 {
                        let mut key_array = [0u8; 32];
                        key_array.copy_from_slice(&key_bytes);
                        zeroize::Zeroize::zeroize(&mut key_bytes);
                        let device_key =
                            crate::database::encryption::device_keys::DeviceEncryptionKey {
                                device_id,
                                device_name: "Auto-unlocked".to_string(),
                                encryption_key: key_array,
                                key_salt: [0u8; 32],
                                key_version: 1,
                                created_at: Utc::now(),
                                last_used_at: Utc::now(),
                            };
                        zeroize::Zeroize::zeroize(&mut key_array);
                        return Ok(AutoUnlockOutcome::WithRawKey(device_key));
                    }
                    zeroize::Zeroize::zeroize(&mut key_bytes);
                }
                Ok(None) => {}
                Err(e) => {
                    error!(
                        "DeviceKeyManager: Error retrieving device key from keychain: {}",
                        e
                    );
                }
            }

            Ok(AutoUnlockOutcome::Failed)
        })
        .await
        .map_err(|e| EncryptionError::KeyDerivationFailed(format!("Task join error: {e}")))??;

        let success = match outcome {
            AutoUnlockOutcome::WithPassword {
                device_key,
                shared_key,
            } => {
                let mut manager = self.device_key_manager.write().await;
                manager.install_verified_keys(&self.current_device_id, device_key, shared_key);
                self.session_start = Some(Utc::now());
                true
            }
            AutoUnlockOutcome::WithRawKey(device_key) => {
                let mut manager = self.device_key_manager.write().await;
                manager.insert_device_key(&self.current_device_id, device_key);
                self.session_start = Some(Utc::now());
                true
            }
            AutoUnlockOutcome::Failed => {
                warn!("Auto-unlock failed");
                false
            }
        };

        Ok(success)
    }

    /// Change master password
    pub async fn change_master_password(
        &mut self,
        old_password: String,
        new_password: String,
        stored_entry: &MasterPasswordEntry,
    ) -> EncryptionResult<MasterPasswordEntry> {
        let old_password = Zeroizing::new(old_password);
        let new_password = Zeroizing::new(new_password);
        self.validate_password(&new_password)?;

        let verification_hash = stored_entry.verification_hash.clone();
        let device_id = self.current_device_id.clone();
        let config_clone = self.config.clone();
        let new_pw_for_kdf = Zeroizing::new((*new_password).clone());

        let artifacts = tokio::task::spawn_blocking(move || {
            if !compute_verify_password_hash(&old_password, &verification_hash)? {
                return Err(EncryptionError::MasterPasswordVerificationFailed);
            }
            compute_create_master_password(device_id, new_pw_for_kdf, config_clone)
        })
        .await
        .map_err(|e| EncryptionError::KeyDerivationFailed(format!("Task join error: {e}")))??;

        let mut manager = self.device_key_manager.write().await;
        let new_entry = manager.install_created_artifacts(artifacts, &new_password, &self.config);
        self.session_start = Some(Utc::now());

        Ok(new_entry)
    }

    /// Lock session (clear keys from memory)
    pub async fn lock_session(&mut self) {
        let mut manager = self.device_key_manager.write().await;
        manager.clear_all_keys();
        self.session_start = None;
    }

    /// Check if session is expired
    pub fn is_session_expired(&self) -> bool {
        if let Some(start_time) = self.session_start {
            if let Some(timeout_minutes) = self.config.session_timeout_minutes {
                let timeout_duration = chrono::Duration::minutes(timeout_minutes as i64);
                (Utc::now() - start_time) > timeout_duration
            } else {
                false // No timeout configured
            }
        } else {
            true // No active session
        }
    }

    /// Check and auto-lock if session expired
    pub async fn check_and_auto_lock(&mut self) -> bool {
        if self.is_session_expired() && self.session_start.is_some() {
            self.lock_session().await;
            true // Session was locked
        } else {
            false // Session is still valid
        }
    }

    /// Get master password status
    pub async fn get_status(&self) -> MasterPasswordStatus {
        let manager = self.device_key_manager.read().await;
        let loaded_devices = manager.get_loaded_device_ids();

        let session_expires_at = if let Some(start_time) = self.session_start {
            self.config
                .session_timeout_minutes
                .map(|timeout| start_time + chrono::Duration::minutes(timeout as i64))
        } else {
            None
        };

        let is_unlocked = self.session_start.is_some() && !self.is_session_expired();

        MasterPasswordStatus {
            is_setup: false, // Will be set from database check
            is_unlocked,
            auto_unlock_enabled: self.config.auto_unlock,
            keychain_available: self.keychain_manager.is_available(),
            session_active: self.session_start.is_some(),
            session_expires_at,
            loaded_device_count: loaded_devices.len(),
        }
    }

    /// Update master password configuration
    pub async fn update_config(
        &mut self,
        auto_unlock: bool,
        auto_lock_timeout: Option<u32>,
    ) -> EncryptionResult<()> {
        self.config.auto_unlock = auto_unlock;
        self.config.require_on_startup = !auto_unlock;

        self.config.session_timeout_minutes =
            auto_lock_timeout.filter(|&timeout| timeout != 0);

        if !auto_unlock {
            if let Err(e) = self
                .keychain_manager
                .delete_master_password(&self.current_device_id)
            {
                warn!("Warning: Failed to remove password from keychain: {}", e);
            }

            if let Err(e) = self
                .keychain_manager
                .delete_device_key(&self.current_device_id)
            {
                warn!("Warning: Failed to remove device key from keychain: {}", e);
            }
        }

        Ok(())
    }

    /// Update master password configuration with keychain update
    pub async fn update_config_with_keychain(
        &mut self,
        auto_unlock: bool,
        auto_lock_timeout: Option<u32>,
        password: Option<String>,
    ) -> EncryptionResult<()> {
        self.config.auto_unlock = auto_unlock;
        self.config.require_on_startup = !auto_unlock;

        self.config.session_timeout_minutes =
            auto_lock_timeout.filter(|&timeout| timeout != 0);

        if !auto_unlock {
            if let Err(e) = self
                .keychain_manager
                .delete_master_password(&self.current_device_id)
            {
                warn!("Warning: Failed to remove password from keychain: {}", e);
            }

            if let Err(e) = self
                .keychain_manager
                .delete_device_key(&self.current_device_id)
            {
                warn!("Warning: Failed to remove device key from keychain: {}", e);
            }
        } else if let Some(pwd) = password {
            if let Err(e) = self
                .keychain_manager
                .store_master_password(&self.current_device_id, &pwd)
            {
                warn!("Warning: Failed to store password in keychain: {}", e);
                return Err(EncryptionError::KeychainError(format!(
                    "Failed to store password: {}",
                    e
                )));
            }

            let mut device_key_manager = self.device_key_manager.write().await;
            if let Some(device_key) = device_key_manager.get_device_key(&self.current_device_id) {
                if let Err(e) = self
                    .keychain_manager
                    .store_device_key(&self.current_device_id, &device_key.encryption_key)
                {
                    warn!("Warning: Failed to store device key in keychain: {}", e);
                }
            }
        }

        Ok(())
    }

    /// Get current configuration
    pub fn get_config(&self) -> &MasterPasswordConfig {
        &self.config
    }

    /// Reset master password (removes all encrypted data)
    pub async fn reset_master_password(&mut self) -> EncryptionResult<()> {
        let mut manager = self.device_key_manager.write().await;
        let mut device_ids = manager.get_loaded_device_ids();
        if !device_ids.contains(&self.current_device_id) {
            device_ids.push(self.current_device_id.clone());
        }
        manager.clear_all_keys();

        if let Err(e) = self.keychain_manager.clear_all(&device_ids) {
            warn!("Warning: Failed to clear keychain: {}", e);
        }

        self.session_start = None;

        Ok(())
    }

    /// Verify password for different device
    async fn verify_device_password(
        &self,
        password: &str,
        stored_entry: &MasterPasswordEntry,
    ) -> EncryptionResult<bool> {
        let pwd = Zeroizing::new(password.to_string());
        let hash = stored_entry.verification_hash.clone();
        tokio::task::spawn_blocking(move || compute_verify_password_hash(&pwd, &hash))
            .await
            .map_err(|e| EncryptionError::KeyDerivationFailed(format!("Task join error: {e}")))?
    }

    /// Validate setup request
    fn validate_setup_request(&self, request: &SetupMasterPasswordRequest) -> EncryptionResult<()> {
        if request.password != request.confirm_password {
            return Err(EncryptionError::InvalidKey(
                "Passwords do not match".to_string(),
            ));
        }

        self.validate_password(&request.password)?;

        if request.device_name.trim().is_empty() {
            return Err(EncryptionError::InvalidKey(
                "Device name cannot be empty".to_string(),
            ));
        }

        if request.auto_unlock && request.use_keychain && !self.keychain_manager.is_available() {
            return Err(EncryptionError::KeychainError(
                "Keychain not available".to_string(),
            ));
        }

        Ok(())
    }

    /// Validate password strength
    fn validate_password(&self, password: &str) -> EncryptionResult<()> {
        let char_count = password.chars().count();
        if char_count < 8 {
            return Err(EncryptionError::InvalidKey(
                "Password must be at least 8 characters".to_string(),
            ));
        }

        if char_count > 128 {
            return Err(EncryptionError::InvalidKey(
                "Password must be less than 128 characters".to_string(),
            ));
        }

        let has_upper = password.chars().any(|c| c.is_uppercase());
        let has_lower = password.chars().any(|c| c.is_lowercase());
        let has_digit = password.chars().any(|c| c.is_ascii_digit());

        if !has_upper || !has_lower || !has_digit {
            return Err(EncryptionError::InvalidKey(
                "Password must contain uppercase, lowercase, and numbers".to_string(),
            ));
        }

        let common_passwords = ["password", "12345678", "qwerty", "admin", "letmein"];
        if common_passwords
            .iter()
            .any(|&common| password.to_lowercase().contains(common))
        {
            return Err(EncryptionError::InvalidKey(
                "Password is too common".to_string(),
            ));
        }

        Ok(())
    }
}

/// Implement EncryptionService trait
#[async_trait::async_trait]
impl EncryptionService for MasterPasswordManager {
    async fn encrypt(
        &self,
        data: &[u8],
        device_id: Option<&str>,
    ) -> crate::database::error::DatabaseResult<Vec<u8>> {
        if self.is_session_expired() {
            return Err(crate::database::error::DatabaseError::EncryptionError(
                EncryptionError::UnknownDeviceKey(
                    "Session expired or locked. Please unlock first.".to_string(),
                ),
            ));
        }

        let mut manager = self.device_key_manager.write().await;

        if device_id == Some("__shared__") && !manager.has_device_key("__shared__") {
            if manager.has_device_key(&self.current_device_id) {
                manager
                    .ensure_shared_device_key_from_current()
                    .map_err(|e| {
                        error!("encrypt: Failed to create shared key: {}", e);
                        crate::database::error::DatabaseError::EncryptionError(e)
                    })?;
            } else {
                error!("encrypt: No current device key available, cannot create shared key");
                return Err(crate::database::error::DatabaseError::EncryptionError(
                    crate::database::error::EncryptionError::UnknownDeviceKey(
                        "No device key available for encryption. Please unlock first.".to_string(),
                    ),
                ));
            }
        }

        manager.encrypt_with_device(data, device_id).map_err(|e| {
            error!(
                "encrypt: Encryption failed with device {:?}: {}",
                device_id, e
            );
            e.into()
        })
    }

    async fn decrypt(
        &self,
        encrypted_data: &[u8],
        device_id: Option<&str>,
    ) -> crate::database::error::DatabaseResult<Vec<u8>> {
        if self.is_session_expired() {
            return Err(crate::database::error::DatabaseError::EncryptionError(
                EncryptionError::UnknownDeviceKey(
                    "Session expired or locked. Please unlock first.".to_string(),
                ),
            ));
        }

        let mut manager = self.device_key_manager.write().await;
        if let Some(device_id) = device_id {
            if let Ok(data) = manager.decrypt_with_device(encrypted_data, Some(device_id)) {
                return Ok(data);
            } else {
                debug!("decrypt: Failed to decrypt with device: {}", device_id);
            }
        }

        manager
            .try_decrypt_with_any_device(encrypted_data)
            .map(|(data, _device_id)| data)
            .map_err(|e| {
                error!("decrypt: Failed to decrypt with any device key: {}", e);
                e.into()
            })
    }

    async fn encrypt_string(
        &self,
        data: &str,
        device_id: Option<&str>,
    ) -> crate::database::error::DatabaseResult<String> {
        let encrypted = self.encrypt(data.as_bytes(), device_id).await?;
        Ok(general_purpose::STANDARD.encode(encrypted))
    }

    async fn decrypt_string(
        &self,
        encrypted_data: &str,
        device_id: Option<&str>,
    ) -> crate::database::error::DatabaseResult<String> {
        let encrypted_bytes = general_purpose::STANDARD
            .decode(encrypted_data)
            .map_err(|_e| EncryptionError::InvalidFormat)?;

        let decrypted = self.decrypt(&encrypted_bytes, device_id).await?;

        String::from_utf8(decrypted)
            .map_err(|e| EncryptionError::DecryptionFailed(format!("Invalid UTF-8: {}", e)).into())
    }
}
