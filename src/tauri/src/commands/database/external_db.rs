// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::sync::external_db::{
    AddExternalDatabaseRequest, ExternalDatabaseConfig, ExternalDatabaseWithDetails,
    TestConnectionRequest, UpdateExternalDatabaseRequest,
};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn add_external_database(
    request: AddExternalDatabaseRequest,
    app_state: State<'_, AppState>,
) -> Result<ExternalDatabaseConfig, String> {
    app_state
        .external_db_service
        .add_external_database(request, Some(app_state.emitter.clone()))
        .await
}

#[tauri::command]
pub async fn get_external_databases(
    app_state: State<'_, AppState>,
) -> Result<Vec<ExternalDatabaseConfig>, String> {
    app_state.external_db_service.get_external_databases().await
}

#[tauri::command]
pub async fn get_external_database_with_details(
    id: String,
    app_state: State<'_, AppState>,
) -> Result<ExternalDatabaseWithDetails, String> {
    app_state
        .external_db_service
        .get_external_database_with_details(&id)
        .await
}

#[tauri::command]
pub async fn update_external_database(
    request: UpdateExternalDatabaseRequest,
    app_state: State<'_, AppState>,
) -> Result<ExternalDatabaseConfig, String> {
    app_state
        .external_db_service
        .update_external_database(request, Some(app_state.emitter.clone()))
        .await
}

#[tauri::command]
pub async fn delete_external_database(
    id: String,
    app_state: State<'_, AppState>,
) -> Result<(), String> {
    app_state
        .external_db_service
        .delete_external_database(&id, Some(app_state.emitter.clone()))
        .await
}

#[tauri::command]
pub async fn test_external_database_connection(
    request: TestConnectionRequest,
    app_state: State<'_, AppState>,
) -> Result<bool, String> {
    app_state
        .external_db_service
        .test_external_database_connection(request)
        .await
}

#[tauri::command]
pub async fn connect_to_database(
    database_id: String,
    app_state: State<'_, AppState>,
) -> Result<(), String> {
    app_state
        .sync_service
        .connect(&database_id)
        .await
        .map_err(|e| format!("Failed to connect to database: {}", e))
}

#[tauri::command]
pub async fn disconnect_from_database(
    database_id: String,
    app_state: State<'_, AppState>,
) -> Result<(), String> {
    app_state
        .sync_service
        .disconnect(&database_id)
        .await
        .map_err(|e| format!("Failed to disconnect from database: {}", e))
}
