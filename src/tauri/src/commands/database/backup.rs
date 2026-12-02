// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::AppState;
use tauri::State;

/// Export backup command
#[tauri::command]
pub async fn export_backup(
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<String, String> {
    kerminal_core::services::backup::export_backup(&state.database_service, password).await
}

/// Import backup command
#[tauri::command]
pub async fn import_backup(
    state: State<'_, AppState>,
    backup_content: String,
    password: Option<String>,
) -> Result<String, String> {
    kerminal_core::services::backup::import_backup(
        &state.database_service,
        backup_content,
        password,
    )
    .await
}
