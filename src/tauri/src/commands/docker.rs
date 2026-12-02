// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::AppState;
pub use kerminal_core::services::docker::{ContainerInfo, ContainerStatInfo};
use std::collections::HashMap;
use tauri::State;

#[tauri::command]
pub async fn get_container_list(
    profile_id: Option<String>,
    engine: Option<String>,
    app_state: State<'_, AppState>,
) -> Result<Vec<ContainerInfo>, String> {
    app_state
        .docker_service
        .get_container_list(profile_id.as_deref(), engine.as_deref())
        .await
}

#[tauri::command]
pub async fn execute_container_action(
    profile_id: Option<String>,
    action: String,
    container_id: String,
    engine: Option<String>,
    app_state: State<'_, AppState>,
) -> Result<(), String> {
    app_state
        .docker_service
        .execute_container_action(
            profile_id.as_deref(),
            &action,
            &container_id,
            engine.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn get_container_logs(
    profile_id: Option<String>,
    container_id: String,
    tail: Option<u32>,
    engine: Option<String>,
    app_state: State<'_, AppState>,
) -> Result<String, String> {
    app_state
        .docker_service
        .get_container_logs(
            profile_id.as_deref(),
            &container_id,
            tail,
            engine.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn get_container_stats(
    profile_id: Option<String>,
    engine: Option<String>,
    app_state: State<'_, AppState>,
) -> Result<HashMap<String, ContainerStatInfo>, String> {
    app_state
        .docker_service
        .get_container_stats(profile_id.as_deref(), engine.as_deref())
        .await
}
