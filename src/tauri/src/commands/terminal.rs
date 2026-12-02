// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::error::AppError;
use crate::models::terminal::{
    CloseTerminalRequest, CreateLocalTerminalRequest, CreateSshConfigTerminalRequest,
    CreateSshTerminalRequest, CreateTerminalRequest, CreateTerminalResponse,
    GetTerminalInfoRequest, GetTerminalMetricsRequest, LocalConfig, ResizeTerminalRequest, TerminalConfig, TerminalInfo,
    TerminalType, WriteBatchTerminalRequest, WriteTerminalRequest,
};
use crate::state::AppState;
use tauri::State;

/// Create a new local terminal
#[tauri::command]
pub async fn create_terminal(
    request: CreateLocalTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<CreateTerminalResponse, AppError> {
    let config = TerminalConfig {
        terminal_type: TerminalType::Local,
        local_config: Some(LocalConfig {
            shell: request.shell,
            working_dir: request.working_dir,
            env_vars: None,
            command: request.command,
        }),
        ssh_profile_id: None,
        ssh_config_host: None,
        ssh_config_password: None,
        terminal_profile_id: request.terminal_profile_id,
    };

    let create_request = CreateTerminalRequest {
        config,
        title: request.title,
    };
    app_state
        .terminal_manager
        .create_terminal(create_request, Some(app_state.emitter.clone()))
        .await
}

/// Create a new SSH terminal using profile ID
#[tauri::command]
pub async fn create_ssh_terminal(
    request: CreateSshTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<CreateTerminalResponse, AppError> {
    app_state
        .terminal_manager
        .create_ssh_terminal(
            &app_state.ssh_service,
            request.profile_id,
            Some(app_state.emitter.clone()),
        )
        .await
}

/// Create a new SSH terminal from SSH config host
#[tauri::command]
pub async fn create_ssh_config_terminal(
    request: CreateSshConfigTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<CreateTerminalResponse, AppError> {
    app_state
        .terminal_manager
        .create_ssh_config_terminal(
            request.host_name,
            request.password,
            request.title,
            Some(app_state.emitter.clone()),
        )
        .await
}

/// Subscribe to raw binary terminal output stream
#[tauri::command]
pub async fn subscribe_terminal_output(
    channel: tauri::ipc::Channel<tauri::ipc::InvokeResponseBody>,
    app_state: State<'_, AppState>,
) -> Result<(), AppError> {
    app_state.emitter.set_output_channel(channel).await;
    Ok(())
}

/// Write data to a terminal
#[tauri::command]
pub async fn write_to_terminal(
    request: WriteTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<(), AppError> {
    app_state.terminal_manager.write_to_terminal(request).await
}

/// Write data to multiple terminals in batch
#[tauri::command]
pub async fn write_batch_to_terminal(
    request: WriteBatchTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<(), AppError> {
    app_state
        .terminal_manager
        .write_batch_to_terminal(request.requests)
        .await
}

/// Resize a terminal
#[tauri::command]
pub async fn resize_terminal(
    request: ResizeTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<(), AppError> {
    app_state.terminal_manager.resize_terminal(request).await
}

/// Close a specific terminal
#[tauri::command]
pub async fn close_terminal(
    request: CloseTerminalRequest,
    app_state: State<'_, AppState>,
) -> Result<(), AppError> {
    app_state
        .terminal_manager
        .close_terminal(request.terminal_id)
        .await
}

/// Get information about a specific terminal
#[tauri::command]
pub async fn get_terminal_info(
    request: GetTerminalInfoRequest,
    app_state: State<'_, AppState>,
) -> Result<TerminalInfo, AppError> {
    app_state
        .terminal_manager
        .get_terminal_info(request.terminal_id)
        .await
}

/// List all active terminals
#[tauri::command]
pub async fn list_terminals(app_state: State<'_, AppState>) -> Result<Vec<TerminalInfo>, AppError> {
    app_state.terminal_manager.list_terminals().await
}

/// Get metrics for a specific terminal
#[tauri::command]
pub async fn get_terminal_metrics(
    request: GetTerminalMetricsRequest,
    app_state: State<'_, AppState>,
) -> Result<crate::utils::output_buffer::TerminalMetrics, AppError> {
    app_state
        .terminal_manager
        .get_terminal_metrics(request.terminal_id)
        .await
}
