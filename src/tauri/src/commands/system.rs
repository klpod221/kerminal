// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#[tauri::command]
pub async fn get_user_hostname() -> Result<String, String> {
    Ok(kerminal_core::utils::system::get_user_hostname())
}

#[tauri::command]
pub fn get_system_fonts() -> Vec<String> {
    kerminal_core::utils::system::get_system_fonts()
}
