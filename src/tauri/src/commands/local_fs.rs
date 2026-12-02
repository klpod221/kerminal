// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub use kerminal_core::services::local_fs::{FileStat, LocalFileEntry};
use tauri::command;

#[command]
pub fn local_fs_read_dir(path: String) -> Result<Vec<LocalFileEntry>, String> {
    kerminal_core::services::local_fs::read_dir(&path)
}

#[command]
pub fn local_fs_read_file(path: String) -> Result<Vec<u8>, String> {
    kerminal_core::services::local_fs::read_file(&path)
}

#[command]
pub fn local_fs_read_text_file(path: String) -> Result<String, String> {
    kerminal_core::services::local_fs::read_text_file(&path)
}

#[command]
pub fn local_fs_write_file(path: String, contents: Vec<u8>) -> Result<(), String> {
    kerminal_core::services::local_fs::write_file(&path, &contents)
}

#[command]
pub fn local_fs_write_text_file(path: String, contents: String) -> Result<(), String> {
    kerminal_core::services::local_fs::write_text_file(&path, &contents)
}

#[command]
pub fn local_fs_stat(path: String) -> Result<FileStat, String> {
    kerminal_core::services::local_fs::stat(&path)
}

#[command]
pub fn local_fs_rename(old_path: String, new_path: String) -> Result<(), String> {
    kerminal_core::services::local_fs::rename(&old_path, &new_path)
}

#[command]
pub fn local_fs_mkdir(path: String) -> Result<(), String> {
    kerminal_core::services::local_fs::mkdir(&path)
}

#[command]
pub fn local_fs_remove(path: String) -> Result<(), String> {
    kerminal_core::services::local_fs::remove(&path)
}
