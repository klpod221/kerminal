// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;
use anyhow::Result;
use log::{error, info, warn};
use tokio::fs;
use tokio::sync::RwLock;

use crate::events::CoreEventEmitter;
use crate::models::sftp::sync::{DiffEntry, DiffType, SyncDirection, SyncOperation};
use crate::models::sync::SyncProgressEvent;
use crate::services::sftp::service::SFTPService;
use crate::services::sftp::sync::compare::{
    build_local_tree, build_remote_tree, compare_trees, safe_join_relative,
};

/// Sync Service for comparing and synchronizing directories
pub struct SyncService {
    sftp_service: Arc<SFTPService>,
    emitter: Arc<RwLock<Option<Arc<dyn CoreEventEmitter>>>>,
}

impl SyncService {
    /// Create new sync service
    pub fn new(sftp_service: Arc<SFTPService>) -> Self {
        Self {
            sftp_service,
            emitter: Arc::new(RwLock::new(None)),
        }
    }

    /// Set event emitter
    pub async fn set_emitter(&self, emitter: Arc<dyn CoreEventEmitter>) {
        let mut em = self.emitter.write().await;
        *em = Some(emitter);
    }

    /// Emit progress event
    async fn emit_progress(&self, event: SyncProgressEvent) {
        if let Some(ref em) = *self.emitter.read().await {
            let percentage = if event.total > 0 {
                ((event.processed * 100) / event.total).min(100) as u8
            } else {
                0
            };
            em.emit_event(crate::events::CoreEvent::SyncProgress {
                percentage,
                message: format!("{}: {}", event.operation, event.current_item),
            });
        }
    }

    /// Compare local and remote directories
    pub async fn compare_directories(
        &self,
        session_id: String,
        local_path: String,
        remote_path: String,
        clock_skew_seconds: Option<i64>,
    ) -> Result<Vec<DiffEntry>, anyhow::Error> {
        let local_files = build_local_tree(&local_path).await?;
        let remote_files = build_remote_tree(&self.sftp_service, &session_id, &remote_path).await?;

        Ok(compare_trees(
            &local_path,
            &remote_path,
            &local_files,
            &remote_files,
            clock_skew_seconds,
        ))
    }

    /// Synchronize directories according to sync operation
    pub async fn sync_directories(
        &self,
        session_id: String,
        operation: SyncOperation,
    ) -> Result<(), anyhow::Error> {
        match operation.direction {
            SyncDirection::LocalToRemote => self.sync_local_to_remote(session_id, operation).await,
            SyncDirection::RemoteToLocal => self.sync_remote_to_local(session_id, operation).await,
            SyncDirection::Bidirectional => self.sync_bidirectional(session_id, operation).await,
        }
    }

    /// Sync from local to remote
    async fn sync_local_to_remote(
        &self,
        session_id: String,
        operation: SyncOperation,
    ) -> Result<(), anyhow::Error> {
        self.emit_progress(SyncProgressEvent::sftp_progress("comparing", "", 0, 0))
            .await;

        let diffs = self
            .compare_directories(
                session_id.clone(),
                operation.local_path.clone(),
                operation.remote_path.clone(),
                operation.clock_skew_seconds,
            )
            .await?;

        let upload_diffs: Vec<_> = diffs
            .iter()
            .filter(|diff| {
                if self.should_exclude(&diff.path, &operation.exclude_patterns) {
                    return false;
                }
                matches!(
                    diff.diff_type,
                    DiffType::OnlyLocal | DiffType::SizeDiffers | DiffType::TimeDiffers
                )
            })
            .collect();

        let total = upload_diffs.len() as u32;
        let mut processed = 0u32;

        for diff in upload_diffs {
            if let Some(max_size) = operation.max_file_size {
                if let Some(ref entry) = diff.local_entry {
                    if entry.size.unwrap_or(0) > max_size {
                        warn!("[SFTP Sync] Skipping large file: {}", diff.path);
                        continue;
                    }
                }
            }

            let local_path = safe_join_relative(Path::new(&operation.local_path), &diff.path)
                .map_err(anyhow::Error::msg)?;
            let remote_path = format!("{}/{}", operation.remote_path.trim_end_matches('/'), diff.path);

            let Ok(lmeta) = fs::symlink_metadata(&local_path).await else {
                continue;
            };
            if lmeta.is_dir() {
                continue;
            }
            if lmeta.file_type().is_symlink() && !operation.preserve_symlinks {
                continue;
            }

            self.emit_progress(SyncProgressEvent::sftp_progress(
                "uploading",
                &diff.path,
                processed,
                total,
            ))
            .await;

            if lmeta.is_file() || (lmeta.file_type().is_symlink() && operation.preserve_symlinks) {
                if let Some(parent) = Path::new(&remote_path).parent().and_then(|p| p.to_str()) {
                    let _ = self.ensure_remote_dirs(&session_id, parent).await;
                }
                match self
                    .sftp_service
                    .upload_file_bytes(
                        session_id.clone(),
                        local_path.to_string_lossy().to_string(),
                        remote_path.clone(),
                    )
                    .await
                {
                    Ok(_) => {
                        info!("[SFTP Sync] Uploaded: {}", diff.path);
                        processed += 1;
                    }
                    Err(e) => {
                        error!("[SFTP Sync] Failed to upload {}: {}", diff.path, e);
                        self.emit_progress(SyncProgressEvent::sftp_error(&e.to_string()))
                            .await;
                    }
                }
            }
        }

        self.emit_progress(SyncProgressEvent::sftp_completed(processed))
            .await;
        Ok(())
    }

    /// Sync from remote to local
    async fn sync_remote_to_local(
        &self,
        session_id: String,
        operation: SyncOperation,
    ) -> Result<(), anyhow::Error> {
        self.emit_progress(SyncProgressEvent::sftp_progress("comparing", "", 0, 0))
            .await;

        let diffs = self
            .compare_directories(
                session_id.clone(),
                operation.local_path.clone(),
                operation.remote_path.clone(),
                operation.clock_skew_seconds,
            )
            .await?;

        let download_diffs: Vec<_> = diffs
            .iter()
            .filter(|diff| {
                if self.should_exclude(&diff.path, &operation.exclude_patterns) {
                    return false;
                }
                matches!(
                    diff.diff_type,
                    DiffType::OnlyRemote | DiffType::SizeDiffers | DiffType::TimeDiffers
                )
            })
            .collect();

        let total = download_diffs.len() as u32;
        let mut processed = 0u32;

        for diff in download_diffs {
            if let Some(max_size) = operation.max_file_size {
                if let Some(ref entry) = diff.remote_entry {
                    if entry.size.unwrap_or(0) > max_size {
                        warn!("[SFTP Sync] Skipping large file: {}", diff.path);
                        continue;
                    }
                }
            }

            let remote_path = format!("{}/{}", operation.remote_path.trim_end_matches('/'), diff.path);
            let local_path = safe_join_relative(Path::new(&operation.local_path), &diff.path)
                .map_err(anyhow::Error::msg)?;

            if let Some(ref entry) = diff.remote_entry {
                if entry.is_directory() {
                    let _ = fs::create_dir_all(&local_path).await;
                    continue;
                }
            }

            self.emit_progress(SyncProgressEvent::sftp_progress(
                "downloading",
                &diff.path,
                processed,
                total,
            ))
            .await;

            match self
                .sftp_service
                .download_file_bytes(
                    session_id.clone(),
                    remote_path.clone(),
                    local_path.to_string_lossy().to_string(),
                )
                .await
            {
                Ok(_) => {
                    info!("[SFTP Sync] Downloaded: {}", diff.path);
                    processed += 1;
                }
                Err(e) => {
                    error!("[SFTP Sync] Failed to download {}: {}", diff.path, e);
                    self.emit_progress(SyncProgressEvent::sftp_error(&e.to_string()))
                        .await;
                }
            }
        }

        self.emit_progress(SyncProgressEvent::sftp_completed(processed))
            .await;
        Ok(())
    }

    /// Bidirectional sync with conflict resolution
    async fn sync_bidirectional(
        &self,
        session_id: String,
        operation: SyncOperation,
    ) -> Result<(), anyhow::Error> {
        let diffs = self
            .compare_directories(
                session_id.clone(),
                operation.local_path.clone(),
                operation.remote_path.clone(),
                operation.clock_skew_seconds,
            )
            .await?;

        for diff in diffs {
            if self.should_exclude(&diff.path, &operation.exclude_patterns) {
                continue;
            }

            match diff.diff_type {
                DiffType::OnlyLocal => {
                    let local_path =
                        safe_join_relative(Path::new(&operation.local_path), &diff.path)
                            .map_err(anyhow::Error::msg)?;
                    let remote_path =
                        format!("{}/{}", operation.remote_path.trim_end_matches('/'), diff.path);

                    if let Ok(meta) = fs::metadata(&local_path).await {
                        if meta.is_file() {
                            if let Some(parent) =
                                Path::new(&remote_path).parent().and_then(|p| p.to_str())
                            {
                                let _ = self.ensure_remote_dirs(&session_id, parent).await;
                            }
                            if let Err(e) = self
                                .sftp_service
                                .upload_file_bytes(
                                    session_id.clone(),
                                    local_path.to_string_lossy().to_string(),
                                    remote_path,
                                )
                                .await
                            {
                                error!("[SFTP Sync] Failed to upload {}: {}", diff.path, e);
                                self.emit_progress(SyncProgressEvent::sftp_error(&e.to_string()))
                                    .await;
                            }
                        }
                    }
                }
                DiffType::OnlyRemote => {
                    let remote_path =
                        format!("{}/{}", operation.remote_path.trim_end_matches('/'), diff.path);
                    let local_path =
                        safe_join_relative(Path::new(&operation.local_path), &diff.path)
                            .map_err(anyhow::Error::msg)?;

                    if let Some(ref entry) = diff.remote_entry {
                        if entry.is_directory() {
                            fs::create_dir_all(&local_path).await?;
                            continue;
                        }
                    }

                    if let Err(e) = self
                        .sftp_service
                        .download_file_bytes(
                            session_id.clone(),
                            remote_path,
                            local_path.to_string_lossy().to_string(),
                        )
                        .await
                    {
                        error!("[SFTP Sync] Failed to download {}: {}", diff.path, e);
                        self.emit_progress(SyncProgressEvent::sftp_error(&e.to_string()))
                            .await;
                    }
                }
                DiffType::SizeDiffers | DiffType::TimeDiffers => {
                    let local_path =
                        safe_join_relative(Path::new(&operation.local_path), &diff.path)
                            .map_err(anyhow::Error::msg)?;
                    let remote_path =
                        format!("{}/{}", operation.remote_path.trim_end_matches('/'), diff.path);

                    let local_time = diff.local_entry.as_ref().map(|e| e.modified);
                    let remote_time = diff.remote_entry.as_ref().map(|e| e.modified);

                    match (local_time, remote_time) {
                        (Some(local_modified), Some(remote_modified)) => {
                            if local_modified > remote_modified {
                                if fs::metadata(&local_path)
                                    .await
                                    .map(|m| m.is_file())
                                    .unwrap_or(false)
                                {
                                    if let Err(e) = self
                                        .sftp_service
                                        .upload_file_bytes(
                                            session_id.clone(),
                                            local_path.to_string_lossy().to_string(),
                                            remote_path,
                                        )
                                        .await
                                    {
                                        error!(
                                            "[SFTP Sync] Failed to upload {}: {}",
                                            diff.path, e
                                        );
                                        self.emit_progress(SyncProgressEvent::sftp_error(
                                            &e.to_string(),
                                        ))
                                        .await;
                                    }
                                }
                            } else if let Err(e) = self
                                .sftp_service
                                .download_file_bytes(
                                    session_id.clone(),
                                    remote_path,
                                    local_path.to_string_lossy().to_string(),
                                )
                                .await
                            {
                                error!("[SFTP Sync] Failed to download {}: {}", diff.path, e);
                                self.emit_progress(SyncProgressEvent::sftp_error(&e.to_string()))
                                    .await;
                            }
                        }
                        _ => {
                            error!(
                                "[SFTP Sync] Conflict: cannot determine newer version for {}",
                                diff.path
                            );
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(())
    }

    async fn ensure_remote_dirs(&self, session_id: &str, remote_dir: &str) -> Result<(), anyhow::Error> {
        let mut current = if remote_dir.starts_with('/') {
            String::from("/")
        } else {
            String::new()
        };
        for comp in remote_dir.split('/').filter(|s| !s.is_empty()) {
            if !current.is_empty() && current != "/" {
                current.push('/');
            }
            current.push_str(comp);
            let _ = self
                .sftp_service
                .create_directory(session_id.to_string(), current.clone())
                .await;
        }
        Ok(())
    }

    /// Check if path matches any exclude patterns
    fn should_exclude(&self, path: &str, patterns: &[String]) -> bool {
        for pattern in patterns {
            if pattern.contains("**") {
                let parts: Vec<&str> = pattern.split("**").collect();
                if parts.len() == 2 {
                    let (prefix, suffix) = (parts[0], parts[1]);
                    if (prefix.is_empty() || path.starts_with(prefix))
                        && (suffix.is_empty() || path.ends_with(suffix))
                    {
                        return true;
                    }
                }
            } else if pattern.contains('*') {
                let parts: Vec<&str> = pattern.split('*').collect();
                if parts.len() == 2 {
                    let (prefix, suffix) = (parts[0], parts[1]);
                    if path.starts_with(prefix) && path.ends_with(suffix) {
                        return true;
                    }
                }
            } else if path.contains(pattern) {
                return true;
            }
        }
        false
    }
}
