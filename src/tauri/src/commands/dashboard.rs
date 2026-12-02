// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::system::SystemInfo;
use crate::state::AppState;
pub use kerminal_core::services::dashboard::{
    DockerContainer, ServerMetrics, SystemIntegrityStatus,
};
use tauri::State;

#[tauri::command]
pub fn verify_system_integrity() -> SystemIntegrityStatus {
    kerminal_core::services::dashboard::verify_system_integrity()
}

#[tauri::command]
pub async fn get_system_info() -> Result<SystemInfo, String> {
    kerminal_core::services::dashboard::get_system_info().await
}

#[tauri::command]
pub async fn execute_remote_docker_command(
    profile_id: String,
    action: String,
    container_id: Option<String>,
    app_state: State<'_, AppState>,
) -> Result<Vec<DockerContainer>, String> {
    kerminal_core::services::dashboard::execute_remote_docker_command(
        &app_state.sftp_service,
        &profile_id,
        &action,
        container_id.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn get_remote_server_metrics(
    profile_id: String,
    app_state: State<'_, AppState>,
) -> Result<ServerMetrics, String> {
    kerminal_core::services::dashboard::get_remote_server_metrics(
        &app_state.sftp_service,
        &profile_id,
    )
    .await
}
