// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::database::error::{EncryptionError, EncryptionResult};
use keyring::{Entry, Error as KeyringError};
use log::warn;
use std::collections::HashMap;
use std::sync::Mutex;

use base64::{engine::general_purpose, Engine as _};

/// Abstraction over secret storage (OS keychain vs in-memory store for tests/CI).
pub trait SecretStore: Send + Sync {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), String>;
    fn get_secret(&self, key: &str) -> Result<Option<String>, String>;
    fn delete_secret(&self, key: &str) -> Result<(), String>;
    fn is_available(&self) -> bool;
}

/// OS keychain-backed `SecretStore` using `keyring`.
pub struct OsKeychainStore {
    app_name: String,
}

impl OsKeychainStore {
    pub fn new(app_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
        }
    }
}

impl SecretStore for OsKeychainStore {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), String> {
        let entry = Entry::new(&self.app_name, key).map_err(|e| e.to_string())?;
        entry.set_password(value).map_err(|e| e.to_string())
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, String> {
        let entry = Entry::new(&self.app_name, key).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), String> {
        let entry = Entry::new(&self.app_name, key).map_err(|e| e.to_string())?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn is_available(&self) -> bool {
        Entry::new(&format!("{}_test", self.app_name), "test").is_ok()
    }
}

/// In-memory `SecretStore` for unit tests and headless CI environments.
#[derive(Default)]
pub struct InMemorySecretStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for InMemorySecretStore {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), String> {
        self.secrets
            .lock()
            .map_err(|e| e.to_string())?
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self
            .secrets
            .lock()
            .map_err(|e| e.to_string())?
            .get(key)
            .cloned())
    }

    fn delete_secret(&self, key: &str) -> Result<(), String> {
        self.secrets
            .lock()
            .map_err(|e| e.to_string())?
            .remove(key);
        Ok(())
    }

    fn is_available(&self) -> bool {
        true
    }
}
/// System keychain integration cho auto-unlock
pub struct KeychainManager {
    app_name: String,
}

impl KeychainManager {
    /// Create new keychain manager
    pub fn new(app_name: String) -> Self {
        Self { app_name }
    }

    /// Store master password trong keychain
    pub fn store_master_password(&self, device_id: &str, password: &str) -> EncryptionResult<()> {
        let service = format!("{}_master_password", self.app_name);

        let entry = Entry::new(&service, device_id)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        entry
            .set_password(password)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        Ok(())
    }

    /// Retrieve master password from keychain
    pub fn get_master_password(&self, device_id: &str) -> EncryptionResult<Option<String>> {
        let service = format!("{}_master_password", self.app_name);

        let entry = Entry::new(&service, device_id)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        match entry.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(e) => Err(EncryptionError::KeychainError(e.to_string())),
        }
    }

    /// Delete master password from keychain
    pub fn delete_master_password(&self, device_id: &str) -> EncryptionResult<()> {
        let service = format!("{}_master_password", self.app_name);
        let entry = Entry::new(&service, device_id)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(KeyringError::NoEntry) => Ok(()), // Already deleted
            Err(e) => Err(EncryptionError::KeychainError(e.to_string())),
        }
    }

    /// Store device encryption key trong keychain
    pub fn store_device_key(&self, device_id: &str, key: &[u8]) -> EncryptionResult<()> {
        let service = format!("{}_device_key", self.app_name);
        let key_string = general_purpose::STANDARD.encode(key);

        let entry = Entry::new(&service, device_id)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        entry
            .set_password(&key_string)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        Ok(())
    }

    /// Retrieve device encryption key from keychain
    pub fn get_device_key(&self, device_id: &str) -> EncryptionResult<Option<Vec<u8>>> {
        let service = format!("{}_device_key", self.app_name);
        let entry = Entry::new(&service, device_id)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        match entry.get_password() {
            Ok(key_string) => {
                let key = general_purpose::STANDARD.decode(key_string).map_err(|e| {
                    EncryptionError::KeychainError(format!("Invalid key format: {}", e))
                })?;
                Ok(Some(key))
            }
            Err(KeyringError::NoEntry) => Ok(None),
            Err(e) => Err(EncryptionError::KeychainError(e.to_string())),
        }
    }

    /// Delete device encryption key from keychain
    pub fn delete_device_key(&self, device_id: &str) -> EncryptionResult<()> {
        let service = format!("{}_device_key", self.app_name);
        let entry = Entry::new(&service, device_id)
            .map_err(|e| EncryptionError::KeychainError(e.to_string()))?;

        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(KeyringError::NoEntry) => Ok(()), // Already deleted
            Err(e) => Err(EncryptionError::KeychainError(e.to_string())),
        }
    }

    pub fn is_available(&self) -> bool {
        let service = format!("{}_test", self.app_name);
        Entry::new(&service, "test").is_ok()
    }

    /// Clear all keychain entries for this app
    pub fn clear_all(&self, device_ids: &[String]) -> EncryptionResult<()> {
        let mut errors = Vec::new();

        for device_id in device_ids {
            if let Err(e) = self.delete_master_password(device_id) {
                errors.push(format!(
                    "Failed to delete master password for {}: {}",
                    device_id, e
                ));
            }
            if let Err(e) = self.delete_device_key(device_id) {
                errors.push(format!(
                    "Failed to delete device key for {}: {}",
                    device_id, e
                ));
            }
        }

        if !errors.is_empty() {
            warn!("Keychain cleanup warnings: {}", errors.join(", "));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{InMemorySecretStore, SecretStore};

    #[test]
    fn test_in_memory_secret_store_lifecycle() {
        let store = InMemorySecretStore::new();
        assert!(store.is_available());
        assert_eq!(store.get_secret("master_key").unwrap(), None);

        store.store_secret("master_key", "s3cr3t").unwrap();
        assert_eq!(
            store.get_secret("master_key").unwrap().as_deref(),
            Some("s3cr3t")
        );

        store.delete_secret("master_key").unwrap();
        assert_eq!(store.get_secret("master_key").unwrap(), None);
    }
}
