// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::utils::system::get_app_data_dir;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

/// Framework-agnostic JSON key-value store compatible with `tauri-plugin-store` (`settings.json`).
pub struct SettingsStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl SettingsStore {
    /// Creates a `SettingsStore` backed by the given JSON file path.
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    /// Creates the default `settings.json` store in `com.klpod221.kerminal`.
    pub fn default_settings() -> Self {
        Self::new(get_app_data_dir().join("settings.json"))
    }

    /// Loads all key-value pairs from disk, returning an empty map if the file does not exist.
    pub fn load_all(&self) -> Map<String, Value> {
        let _guard = self.lock.lock().expect("settings lock");
        self.read_map_unlocked()
    }

    /// Reads and deserializes a single key from the settings JSON file.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let _guard = self.lock.lock().expect("settings lock");
        let map = self.read_map_unlocked();
        map.get(key)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    /// Serializes and atomically persists a single key-value entry.
    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<(), String> {
        let _guard = self.lock.lock().expect("settings lock");
        let mut map = self.read_map_unlocked();
        let json_val = serde_json::to_value(value).map_err(|e| e.to_string())?;
        map.insert(key.to_string(), json_val);
        self.write_map_unlocked(&map)
    }

    /// Removes a key from the settings JSON file if present.
    pub fn delete(&self, key: &str) -> Result<(), String> {
        let _guard = self.lock.lock().expect("settings lock");
        let mut map = self.read_map_unlocked();
        if map.remove(key).is_some() {
            self.write_map_unlocked(&map)?;
        }
        Ok(())
    }

    fn read_map_unlocked(&self) -> Map<String, Value> {
        let Ok(content) = fs::read_to_string(&self.path) else {
            return Map::new();
        };
        serde_json::from_str::<Map<String, Value>>(&content).unwrap_or_default()
    }

    fn write_map_unlocked(&self, map: &Map<String, Value>) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
        let tmp_path = self.path.with_extension("json.tmp");
        fs::write(&tmp_path, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp_path, &self.path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_store_roundtrip() {
        let temp_path = std::env::temp_dir()
            .join(format!("kerminal_settings_test_{}.json", uuid::Uuid::new_v4()));
        let store = SettingsStore::new(temp_path.clone());

        assert!(store.get::<String>("terminal-theme").is_none());
        store
            .set("terminal-theme", &"Catppuccin Mocha".to_string())
            .expect("set string");
        store.set("font-size", &14u16).expect("set u16");

        assert_eq!(
            store.get::<String>("terminal-theme").as_deref(),
            Some("Catppuccin Mocha")
        );
        assert_eq!(store.get::<u16>("font-size"), Some(14));

        store.delete("font-size").expect("delete");
        assert_eq!(store.get::<u16>("font-size"), None);

        let _ = fs::remove_file(&temp_path);
    }
}
