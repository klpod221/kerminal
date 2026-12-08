// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use chrono::{DateTime, Utc};
use log::{error, warn};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::database::{
    config::MasterPasswordConfig,
    encryption::{AESEncryption, KeychainManager},
    error::{EncryptionError, EncryptionResult},
};

pub const LEGACY_PBKDF2_ITERATIONS: u32 = 100_000;
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 600_000;

/// Deterministic domain-separated salt for cross-device `"__shared__"` sync key derivation.
fn shared_sync_salt() -> [u8; 32] {
    let digest = Sha256::digest(b"kerminal-shared-sync-salt-v1");
    let mut salt = [0u8; 32];
    salt.copy_from_slice(&digest);
    salt
}

/// Artifacts produced by CPU-intensive master password creation (can be computed on a blocking thread).
pub struct DerivedMasterPasswordArtifacts {
    pub entry: MasterPasswordEntry,
    pub device_key: DeviceEncryptionKey,
    pub shared_key: DeviceEncryptionKey,
}

/// Device-specific encryption key manager
pub struct DeviceKeyManager {
    instance_id: uuid::Uuid,
    current_device_id: String,
    device_keys: HashMap<String, DeviceEncryptionKey>,
    keychain: KeychainManager,
}

/// Device encryption key information
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DeviceEncryptionKey {
    #[zeroize(skip)]
    pub device_id: String,
    #[zeroize(skip)]
    pub device_name: String,
    pub encryption_key: [u8; 32],
    pub key_salt: [u8; 32],
    #[zeroize(skip)]
    pub key_version: u32,
    #[zeroize(skip)]
    pub created_at: DateTime<Utc>,
    #[zeroize(skip)]
    pub last_used_at: DateTime<Utc>,
}

impl std::fmt::Debug for DeviceEncryptionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceEncryptionKey")
            .field("device_id", &self.device_id)
            .field("device_name", &self.device_name)
            .field("encryption_key", &"***REDACTED***")
            .field("key_salt", &"***REDACTED***")
            .field("key_version", &self.key_version)
            .field("created_at", &self.created_at)
            .field("last_used_at", &self.last_used_at)
            .finish()
    }
}

/// Master password entry information
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterPasswordEntry {
    #[zeroize(skip)]
    pub device_id: String,
    pub password_salt: [u8; 32],
    pub verification_hash: String,
    #[zeroize(skip)]
    pub kdf_iterations: u32,
    #[zeroize(skip)]
    pub auto_unlock: bool,
    #[zeroize(skip)]
    pub auto_lock_timeout: Option<u32>, // in minutes
    #[zeroize(skip)]
    pub created_at: DateTime<Utc>,
    #[zeroize(skip)]
    pub last_verified_at: Option<DateTime<Utc>>,
}

impl std::fmt::Debug for MasterPasswordEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MasterPasswordEntry")
            .field("device_id", &self.device_id)
            .field("password_salt", &"***REDACTED***")
            .field("verification_hash", &"***REDACTED***")
            .field("kdf_iterations", &self.kdf_iterations)
            .field("auto_unlock", &self.auto_unlock)
            .field("auto_lock_timeout", &self.auto_lock_timeout)
            .field("created_at", &self.created_at)
            .field("last_verified_at", &self.last_verified_at)
            .finish()
    }
}

pub fn derive_pbkdf2_key(
    password: &str,
    salt: &[u8; 32],
    iterations: u32,
) -> EncryptionResult<[u8; 32]> {
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2::<hmac::Hmac<sha2::Sha256>>(
        password.as_bytes(),
        salt,
        iterations.max(LEGACY_PBKDF2_ITERATIONS),
        &mut key,
    )
    .map_err(|e| EncryptionError::KeyDerivationFailed(format!("PBKDF2 failed: {e}")))?;
    Ok(key)
}

pub fn build_shared_device_key(password: &str, iterations: u32) -> EncryptionResult<DeviceEncryptionKey> {
    let salt = shared_sync_salt();
    let mut key_material = derive_pbkdf2_key(password, &salt, iterations)?;
    let key = DeviceEncryptionKey {
        device_id: "__shared__".to_string(),
        device_name: "Shared Cross-Device Key".to_string(),
        encryption_key: key_material,
        key_salt: salt,
        key_version: 1,
        created_at: Utc::now(),
        last_used_at: Utc::now(),
    };
    key_material.zeroize();
    Ok(key)
}

pub fn compute_create_master_password(
    device_id: String,
    password: Zeroizing<String>,
    config: MasterPasswordConfig,
) -> EncryptionResult<DerivedMasterPasswordArtifacts> {
    let salt_bytes = AESEncryption::generate_salt();
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|e| EncryptionError::KeyDerivationFailed(e.to_string()))?;

    let argon2 = Argon2::default();
    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| EncryptionError::KeyDerivationFailed(e.to_string()))?
        .to_string();

    let iterations = DEFAULT_PBKDF2_ITERATIONS;
    let mut encryption_key = derive_pbkdf2_key(&password, &salt_bytes, iterations)?;
    let device_key = DeviceEncryptionKey {
        device_id: device_id.clone(),
        device_name: "Current Device".to_string(),
        encryption_key,
        key_salt: salt_bytes,
        key_version: 1,
        created_at: Utc::now(),
        last_used_at: Utc::now(),
    };
    encryption_key.zeroize();

    let shared_key = build_shared_device_key(&password, iterations)?;

    let entry = MasterPasswordEntry {
        device_id,
        password_salt: salt_bytes,
        verification_hash: password_hash,
        kdf_iterations: iterations,
        auto_unlock: config.auto_unlock && config.use_keychain,
        auto_lock_timeout: config.session_timeout_minutes,
        created_at: Utc::now(),
        last_verified_at: Some(Utc::now()),
    };

    Ok(DerivedMasterPasswordArtifacts {
        entry,
        device_key,
        shared_key,
    })
}

pub fn compute_verify_password_hash(
    password: &str,
    verification_hash: &str,
) -> EncryptionResult<bool> {
    let parsed_hash = PasswordHash::new(verification_hash)
        .map_err(|_| EncryptionError::MasterPasswordVerificationFailed)?;
    let argon2 = Argon2::default();
    Ok(argon2
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

pub fn compute_verify_and_derive(
    password: Zeroizing<String>,
    entry: MasterPasswordEntry,
) -> EncryptionResult<Option<(DeviceEncryptionKey, DeviceEncryptionKey)>> {
    if !compute_verify_password_hash(&password, &entry.verification_hash)? {
        return Ok(None);
    }

    let iterations = entry.kdf_iterations.max(LEGACY_PBKDF2_ITERATIONS);
    let mut encryption_key = derive_pbkdf2_key(&password, &entry.password_salt, iterations)?;
    let device_key = DeviceEncryptionKey {
        device_id: entry.device_id.clone(),
        device_name: "Current Device".to_string(),
        encryption_key,
        key_salt: entry.password_salt,
        key_version: 1,
        created_at: Utc::now(),
        last_used_at: Utc::now(),
    };
    encryption_key.zeroize();

    let shared_key = build_shared_device_key(&password, iterations)?;
    Ok(Some((device_key, shared_key)))
}

impl DeviceKeyManager {
    /// Create new device key manager
    pub fn new(current_device_id: String) -> Self {
        let instance_id = uuid::Uuid::new_v4();
        Self {
            instance_id,
            current_device_id,
            device_keys: HashMap::new(),
            keychain: KeychainManager::new("kerminal".to_string()),
        }
    }

    /// Install precomputed artifacts from `compute_create_master_password` and optionally persist to keychain.
    pub fn install_created_artifacts(
        &mut self,
        artifacts: DerivedMasterPasswordArtifacts,
        password: &str,
        config: &MasterPasswordConfig,
    ) -> MasterPasswordEntry {
        if config.use_keychain && config.auto_unlock {
            if let Err(e) = self
                .keychain
                .store_master_password(&self.current_device_id, password)
            {
                warn!("Warning: Failed to store password in keychain: {}", e);
            }

            if let Err(e) = self
                .keychain
                .store_device_key(&self.current_device_id, &artifacts.device_key.encryption_key)
            {
                warn!("Warning: Failed to store device key in keychain: {}", e);
            }
        }

        self.device_keys
            .insert(self.current_device_id.clone(), artifacts.device_key);
        self.device_keys
            .insert("__shared__".to_string(), artifacts.shared_key);

        artifacts.entry
    }

    /// Install precomputed verified keys into memory.
    pub fn install_verified_keys(
        &mut self,
        device_id: &str,
        device_key: DeviceEncryptionKey,
        shared_key: DeviceEncryptionKey,
    ) {
        self.device_keys.insert(device_id.to_string(), device_key);
        self.device_keys.insert("__shared__".to_string(), shared_key);
    }

    /// Install a single device key into memory (e.g. raw key from keychain).
    pub fn insert_device_key(&mut self, device_id: &str, device_key: DeviceEncryptionKey) {
        self.device_keys.insert(device_id.to_string(), device_key);
    }

    /// Create master password entry for current device (blocking KDF; prefer `compute_create_master_password` + `install_created_artifacts`).
    pub fn create_master_password(
        &mut self,
        password: &str,
        config: &MasterPasswordConfig,
    ) -> EncryptionResult<MasterPasswordEntry> {
        let artifacts = compute_create_master_password(
            self.current_device_id.clone(),
            Zeroizing::new(password.to_string()),
            config.clone(),
        )?;
        Ok(self.install_created_artifacts(artifacts, password, config))
    }

    /// Verify master password and load device key
    pub fn verify_master_password(
        &mut self,
        password: &str,
        entry: &MasterPasswordEntry,
    ) -> EncryptionResult<bool> {
        if let Some((device_key, shared_key)) =
            compute_verify_and_derive(Zeroizing::new(password.to_string()), entry.clone())?
        {
            self.install_verified_keys(&entry.device_id, device_key, shared_key);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Try to auto-unlock using keychain with stored password
    pub fn try_auto_unlock_with_password(
        &mut self,
        device_id: &str,
        entry: &MasterPasswordEntry,
    ) -> EncryptionResult<bool> {
        if !self.keychain.is_available() {
            return Ok(false);
        }

        if let Ok(Some(password)) = self.keychain.get_master_password(device_id) {
            let password = Zeroizing::new(password);
            if let Some((device_key, shared_key)) =
                compute_verify_and_derive(password, entry.clone())?
            {
                self.install_verified_keys(device_id, device_key, shared_key);
                return Ok(true);
            }
        }

        match self.keychain.get_device_key(device_id) {
            Ok(Some(mut key_bytes)) => {
                if key_bytes.len() == 32 {
                    let mut key_array = [0u8; 32];
                    key_array.copy_from_slice(&key_bytes);
                    key_bytes.zeroize();

                    let device_key = DeviceEncryptionKey {
                        device_id: device_id.to_string(),
                        device_name: "Auto-unlocked".to_string(),
                        encryption_key: key_array,
                        key_salt: [0u8; 32],
                        key_version: 1,
                        created_at: Utc::now(),
                        last_used_at: Utc::now(),
                    };
                    key_array.zeroize();

                    self.device_keys.insert(device_id.to_string(), device_key);
                    return Ok(true);
                }
                key_bytes.zeroize();
            }
            Ok(None) => {}
            Err(e) => {
                error!(
                    "DeviceKeyManager: Error retrieving device key from keychain: {}",
                    e
                );
            }
        }

        Ok(false)
    }

    /// Get device encryption key
    pub fn get_device_key(&mut self, device_id: &str) -> Option<&DeviceEncryptionKey> {
        if let Some(key) = self.device_keys.get_mut(device_id) {
            key.last_used_at = Utc::now();
            Some(key)
        } else {
            None
        }
    }

    /// Encrypt data with device key
    pub fn encrypt_with_device(
        &mut self,
        data: &[u8],
        device_id: Option<&str>,
    ) -> EncryptionResult<Vec<u8>> {
        let device_id_str = device_id.unwrap_or(&self.current_device_id).to_string();

        let device_key = self
            .get_device_key(&device_id_str)
            .ok_or_else(|| EncryptionError::UnknownDeviceKey(device_id_str.clone()))?;

        AESEncryption::encrypt(&device_key.encryption_key, data)
    }

    /// Decrypt data with device key
    pub fn decrypt_with_device(
        &mut self,
        encrypted_data: &[u8],
        device_id: Option<&str>,
    ) -> EncryptionResult<Vec<u8>> {
        let device_id_str = device_id.unwrap_or(&self.current_device_id).to_string();

        let device_key = self
            .get_device_key(&device_id_str)
            .ok_or_else(|| EncryptionError::UnknownDeviceKey(device_id_str.clone()))?;

        AESEncryption::decrypt(&device_key.encryption_key, encrypted_data)
    }

    /// Try to decrypt with all known device keys
    pub fn try_decrypt_with_any_device(
        &mut self,
        encrypted_data: &[u8],
    ) -> EncryptionResult<(Vec<u8>, String)> {
        for (device_id, device_key) in &self.device_keys {
            if let Ok(decrypted) =
                AESEncryption::decrypt(&device_key.encryption_key, encrypted_data)
            {
                return Ok((decrypted, device_id.clone()));
            }
        }

        Err(EncryptionError::DecryptionFailed(
            "No device key could decrypt this data".to_string(),
        ))
    }

    /// Ensure shared device key exists for cross-device encryption
    pub fn ensure_shared_device_key(
        &mut self,
        password: &str,
        password_entry: &MasterPasswordEntry,
    ) -> EncryptionResult<()> {
        if self.device_keys.contains_key("__shared__") {
            return Ok(());
        }

        let shared_key = build_shared_device_key(
            password,
            password_entry.kdf_iterations.max(LEGACY_PBKDF2_ITERATIONS),
        )?;
        self.device_keys
            .insert("__shared__".to_string(), shared_key);

        Ok(())
    }

    /// Change master password for current device
    pub fn change_master_password(
        &mut self,
        old_password: &str,
        new_password: &str,
        entry: &MasterPasswordEntry,
        config: &MasterPasswordConfig,
    ) -> EncryptionResult<MasterPasswordEntry> {
        if !compute_verify_password_hash(old_password, &entry.verification_hash)? {
            return Err(EncryptionError::MasterPasswordVerificationFailed);
        }

        self.device_keys.remove("__shared__");
        let new_entry = self.create_master_password(new_password, config)?;
        Ok(new_entry)
    }

    /// Clear all device keys from memory (each DeviceEncryptionKey implements ZeroizeOnDrop)
    pub fn clear_all_keys(&mut self) {
        self.device_keys.clear();
    }

    /// Get loaded device IDs
    pub fn get_loaded_device_ids(&self) -> Vec<String> {
        self.device_keys.keys().cloned().collect()
    }

    /// Try to ensure shared key after auto-unlock
    pub fn ensure_shared_key_from_keychain(
        &mut self,
        device_id: &str,
        entry: &MasterPasswordEntry,
    ) -> EncryptionResult<()> {
        if self.device_keys.contains_key("__shared__") {
            return Ok(());
        }

        if let Ok(Some(password)) = self.keychain.get_master_password(device_id) {
            let password = Zeroizing::new(password);
            self.ensure_shared_device_key(&password, entry)?;
        }

        Ok(())
    }

    /// Check if device key exists
    pub fn has_device_key(&self, device_id: &str) -> bool {
        self.device_keys.contains_key(device_id)
    }

    /// Fallback when only raw device key was loaded without password:
    /// cannot derive deterministic cross-device key without password, so fall back to current device key.
    pub fn ensure_shared_device_key_from_current(&mut self) -> EncryptionResult<()> {
        if self.device_keys.contains_key("__shared__") {
            return Ok(());
        }

        let current_key = self.device_keys.get(&self.current_device_id)
            .ok_or_else(|| {
                error!("DeviceKeyManager[{}]: ensure_shared_device_key_from_current: Current device key not found!",
                    self.instance_id);
                EncryptionError::UnknownDeviceKey(self.current_device_id.clone())
            })?;

        let shared_key = DeviceEncryptionKey {
            device_id: "__shared__".to_string(),
            device_name: "Shared Cross-Device Key".to_string(),
            encryption_key: current_key.encryption_key,
            key_salt: current_key.key_salt,
            key_version: current_key.key_version,
            created_at: Utc::now(),
            last_used_at: Utc::now(),
        };

        self.device_keys
            .insert("__shared__".to_string(), shared_key);

        Ok(())
    }
}
