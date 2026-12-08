// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileStat {
    pub is_file: bool,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalFileEntry {
    pub name: String,
    pub is_file: bool,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

pub fn read_dir(path: &str) -> Result<Vec<LocalFileEntry>, String> {
    let mut entries = Vec::new();
    let dir = fs::read_dir(path).map_err(|e| e.to_string())?;
    for entry in dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        let metadata = entry.metadata().ok();

        let (is_file, is_dir, size, modified) = if let Some(meta) = metadata {
            let mod_time = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            (meta.is_file(), meta.is_dir(), meta.len(), mod_time)
        } else {
            (false, false, 0, None)
        };

        entries.push(LocalFileEntry {
            name,
            is_file,
            is_dir,
            size,
            modified,
        });
    }
    Ok(entries)
}

const MAX_LOCAL_READ_BYTES: u64 = 16 * 1024 * 1024;

pub fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_LOCAL_READ_BYTES {
        return Err(format!(
            "File too large ({} bytes, max {} bytes)",
            meta.len(),
            MAX_LOCAL_READ_BYTES
        ));
    }
    fs::read(path).map_err(|e| e.to_string())
}

pub fn read_text_file(path: &str) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_LOCAL_READ_BYTES {
        return Err(format!(
            "File too large ({} bytes, max {} bytes)",
            meta.len(),
            MAX_LOCAL_READ_BYTES
        ));
    }
    fs::read_to_string(path).map_err(|e| e.to_string())
}

pub fn write_file(path: &str, contents: &[u8]) -> Result<(), String> {
    fs::write(path, contents).map_err(|e| e.to_string())
}

pub fn write_text_file(path: &str, contents: &str) -> Result<(), String> {
    fs::write(path, contents).map_err(|e| e.to_string())
}

pub fn stat(path: &str) -> Result<FileStat, String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());

    Ok(FileStat {
        is_file: metadata.is_file(),
        is_dir: metadata.is_dir(),
        size: metadata.len(),
        modified,
    })
}

pub fn rename(old_path: &str, new_path: &str) -> Result<(), String> {
    fs::rename(old_path, new_path).map_err(|e| e.to_string())
}

pub fn mkdir(path: &str) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| e.to_string())
}

pub fn remove(path: &str) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.file_type().is_symlink() && metadata.is_dir() {
        fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        fs::remove_file(path).map_err(|e| e.to_string())
    }
}
