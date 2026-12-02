// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::database::service::DatabaseService;
use crate::events::CoreEventEmitter;
use crate::models::recording::SessionRecording;
use crate::services::recording::SessionRecorder;
use crate::services::terminal::TerminalManager;
use log::warn;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Framework-agnostic orchestration service for asciicast session recordings.
pub struct RecordingService {
    database_service: Arc<Mutex<DatabaseService>>,
    terminal_manager: Arc<TerminalManager>,
    recordings_dir: PathBuf,
}

impl RecordingService {
    pub fn new(
        database_service: Arc<Mutex<DatabaseService>>,
        terminal_manager: Arc<TerminalManager>,
        recordings_dir: PathBuf,
    ) -> Self {
        Self {
            database_service,
            terminal_manager,
            recordings_dir,
        }
    }

    pub async fn start_recording(
        &self,
        terminal_id: String,
        session_name: Option<String>,
        width: Option<u16>,
        height: Option<u16>,
    ) -> Result<String, String> {
        let recording_id = uuid::Uuid::new_v4().to_string();
        let name = session_name.unwrap_or_else(|| {
            format!(
                "Session {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
            )
        });

        tokio::fs::create_dir_all(&self.recordings_dir)
            .await
            .map_err(|e| format!("Failed to create recordings dir: {}", e))?;

        let file_path = self.recordings_dir.join(format!("{}.cast", recording_id));
        let cols = width.unwrap_or(80);
        let rows = height.unwrap_or(24);
        let terminal_type = "Local".to_string();

        let recorder = SessionRecorder::new(
            recording_id.clone(),
            file_path.to_string_lossy().to_string(),
            cols,
            rows,
            Some(name),
            terminal_type,
        )
        .await
        .map_err(|e| e.to_string())?;

        recorder.write_header().await.map_err(|e| e.to_string())?;

        self.terminal_manager
            .recorders
            .write()
            .await
            .insert(terminal_id, Arc::new(recorder));

        Ok(recording_id)
    }

    pub async fn stop_recording(
        &self,
        terminal_id: String,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<SessionRecording, String> {
        let recorder = self
            .terminal_manager
            .recorders
            .write()
            .await
            .remove(&terminal_id)
            .ok_or_else(|| "No active recording for this terminal".to_string())?;

        recorder.stop().await.map_err(|e| e.to_string())?;

        let file_size = tokio::fs::metadata(&recorder.file_path)
            .await
            .map(|m| m.len() as i64)
            .unwrap_or(0);

        let recording = SessionRecording {
            id: recorder.recording_id.clone(),
            terminal_id,
            session_name: recorder.session_name.clone(),
            terminal_type: recorder.terminal_type.clone(),
            started_at: recorder.started_at,
            ended_at: Some(chrono::Utc::now()),
            duration_ms: Some(recorder.get_duration_ms()),
            file_path: recorder.file_path.clone(),
            file_size,
            width: recorder.header.width,
            height: recorder.header.height,
            metadata: None,
            created_at: recorder.started_at,
        };

        let db = self.database_service.lock().await;
        db.save_session_recording(&recording)
            .await
            .map_err(|e| format!("Failed to save recording to database: {}", e))?;

        if let Some(em) = emitter {
            if let Ok(val) = serde_json::to_value(&recording) {
                em.emit_event("recording_saved", val);
            }
        }

        Ok(recording)
    }

    pub async fn list_recordings(&self) -> Result<Vec<SessionRecording>, String> {
        let db = self.database_service.lock().await;
        db.list_session_recordings()
            .await
            .map_err(|e| format!("Failed to list recordings: {}", e))
    }

    pub async fn delete_recording(
        &self,
        recording_id: String,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<(), String> {
        let db = self.database_service.lock().await;
        if let Some(recording) = db
            .get_session_recording(&recording_id)
            .await
            .map_err(|e| format!("Failed to get recording: {}", e))?
        {
            if let Err(e) = tokio::fs::remove_file(&recording.file_path).await {
                warn!("Warning: Failed to delete recording file: {}", e);
            }
        }

        db.delete_session_recording(&recording_id)
            .await
            .map_err(|e| format!("Failed to delete recording from database: {}", e))?;

        if let Some(em) = emitter {
            em.emit_event(
                "recording_deleted",
                serde_json::json!({ "id": recording_id }),
            );
        }

        Ok(())
    }

    pub async fn export_recording(
        &self,
        recording_id: String,
        export_path: String,
    ) -> Result<String, String> {
        let db = self.database_service.lock().await;
        let recording = db
            .get_session_recording(&recording_id)
            .await
            .map_err(|e| format!("Failed to get recording: {}", e))?
            .ok_or_else(|| format!("Recording not found: {}", recording_id))?;

        tokio::fs::copy(&recording.file_path, &export_path)
            .await
            .map_err(|e| format!("Failed to copy recording file: {}", e))?;

        Ok(export_path)
    }

    pub async fn read_cast_file(file_path: &str) -> Result<String, String> {
        tokio::fs::read_to_string(file_path)
            .await
            .map_err(|e| format!("Failed to read file: {}", e))
    }
}
