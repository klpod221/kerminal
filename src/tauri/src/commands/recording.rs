// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::recording::*;
use crate::services::recording::RecordingService;
use crate::state::AppState;
use tauri::State;

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRecordingRequest {
    terminal_id: String,
    session_name: Option<String>,
    width: Option<u16>,
    height: Option<u16>,
}

#[tauri::command]
pub async fn start_recording(
    request: StartRecordingRequest,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .recording_service
        .start_recording(
            request.terminal_id,
            request.session_name,
            request.width,
            request.height,
        )
        .await
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopRecordingRequest {
    terminal_id: String,
}

#[tauri::command]
pub async fn stop_recording(
    request: StopRecordingRequest,
    state: State<'_, AppState>,
) -> Result<SessionRecording, String> {
    state
        .recording_service
        .stop_recording(request.terminal_id, Some(state.emitter.clone()))
        .await
}

#[tauri::command]
pub async fn list_recordings(state: State<'_, AppState>) -> Result<Vec<SessionRecording>, String> {
    state.recording_service.list_recordings().await
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRecordingRequest {
    recording_id: String,
}

#[tauri::command]
pub async fn delete_recording(
    request: DeleteRecordingRequest,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .recording_service
        .delete_recording(request.recording_id, Some(state.emitter.clone()))
        .await
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRecordingRequest {
    recording_id: String,
    export_path: String,
}

#[tauri::command]
pub async fn export_recording(
    request: ExportRecordingRequest,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .recording_service
        .export_recording(request.recording_id, request.export_path)
        .await
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadCastFileRequest {
    file_path: String,
}

#[tauri::command]
pub async fn read_cast_file(request: ReadCastFileRequest) -> Result<String, String> {
    RecordingService::read_cast_file(&request.file_path).await
}
