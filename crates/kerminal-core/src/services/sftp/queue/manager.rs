// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::sync::Arc;
use chrono::Utc;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::events::CoreEventEmitter;
use crate::models::sftp::{
    error::SFTPError,
    transfer::{TransferDirection, TransferProgress, TransferStatus},
};
use crate::services::sftp::queue::checkpoint::CheckpointStore;
use crate::services::sftp::queue::task::TransferMetadata;
use crate::services::sftp::service::SFTPService;
use crate::services::sftp::transfer_io::{
    download_file_pipelined, upload_file_pipelined, DownloadOptions, UploadOptions,
};

/// Default maximum concurrent transfers
pub const DEFAULT_MAX_CONCURRENT: usize = 3;

/// Transfer Manager for handling file transfers with pipelined streaming and queue processing
#[derive(Clone)]
pub struct TransferManager {
    active_transfers: Arc<RwLock<HashMap<String, TransferProgress>>>,
    metadata: Arc<RwLock<HashMap<String, TransferMetadata>>>,
    cancellation_tokens: Arc<RwLock<HashMap<String, CancellationToken>>>,
    checkpoints: Arc<CheckpointStore>,
    sftp_service: std::sync::Weak<SFTPService>,
    max_concurrent: usize,
    emitter: Arc<RwLock<Option<Arc<dyn CoreEventEmitter>>>>,
    queue_notify: Arc<tokio::sync::Notify>,
    shutdown: CancellationToken,
}

impl TransferManager {
    /// Create new transfer manager
    pub fn new(sftp_service: Arc<SFTPService>) -> Self {
        Self {
            active_transfers: Arc::new(RwLock::new(HashMap::new())),
            metadata: Arc::new(RwLock::new(HashMap::new())),
            cancellation_tokens: Arc::new(RwLock::new(HashMap::new())),
            checkpoints: Arc::new(CheckpointStore::new()),
            sftp_service: Arc::downgrade(&sftp_service),
            max_concurrent: DEFAULT_MAX_CONCURRENT,
            emitter: Arc::new(RwLock::new(None)),
            queue_notify: Arc::new(tokio::sync::Notify::new()),
            shutdown: CancellationToken::new(),
        }
    }

    pub async fn set_emitter(&self, emitter: Arc<dyn CoreEventEmitter>) {
        let mut em = self.emitter.write().await;
        *em = Some(emitter);
    }

    async fn get_emitter(&self) -> Option<Arc<dyn CoreEventEmitter>> {
        self.emitter.read().await.clone()
    }

    /// Start processing the transfer queue (event-driven via `Notify` + `CancellationToken`).
    pub fn start_queue_processor(&self, emitter: Option<Arc<dyn CoreEventEmitter>>) {
        let manager = self.clone();
        crate::utils::spawn(async move {
            if let Some(em) = emitter {
                manager.set_emitter(em).await;
            }
            loop {
                manager.process_queue().await;
                tokio::select! {
                    _ = manager.shutdown.cancelled() => break,
                    _ = manager.queue_notify.notified() => {}
                }
            }
        });
    }

    pub fn shutdown(&self) {
        self.shutdown.cancel();
    }

    /// Upload file to remote server (queues transfer)
    pub async fn upload_file(
        &self,
        session_id: String,
        local_path: String,
        remote_path: String,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<String, SFTPError> {
        let local_meta = tokio::fs::metadata(&local_path)
            .await
            .map_err(|e| SFTPError::IoError {
                message: format!("Failed to stat local file {}: {}", local_path, e),
            })?;

        let transfer_id = Uuid::new_v4().to_string();
        let progress = TransferProgress {
            transfer_id: transfer_id.clone(),
            status: TransferStatus::Queued,
            direction: TransferDirection::Upload,
            local_path: local_path.clone(),
            remote_path: remote_path.clone(),
            total_bytes: local_meta.len(),
            transferred_bytes: 0,
            speed_bytes_per_sec: None,
            eta_seconds: None,
            error: None,
            started_at: Utc::now(),
            completed_at: None,
            priority: 0,
            retry_count: 0,
            max_retries: 3,
            next_retry_at: None,
        };

        let meta = TransferMetadata::new(
            transfer_id.clone(),
            session_id,
            local_path,
            remote_path,
            TransferDirection::Upload,
        );

        self.active_transfers.write().await.insert(transfer_id.clone(), progress.clone());
        self.metadata.write().await.insert(transfer_id.clone(), meta);

        let em = match emitter {
            Some(e) => Some(e),
            None => self.get_emitter().await,
        };

        if let Some(e) = em {
            e.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                transfer_id: transfer_id.clone(),
                transferred: 0,
                total: progress.total_bytes,
                status: "queued".to_string(),
            });
        }
        self.queue_notify.notify_one();

        Ok(transfer_id)
    }

    /// Download file from remote server (queues transfer)
    pub async fn download_file(
        &self,
        session_id: String,
        remote_path: String,
        local_path: String,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<String, SFTPError> {
        let sftp_service = self
            .sftp_service
            .upgrade()
            .ok_or_else(|| SFTPError::Other {
                message: "SFTP service unavailable".to_string(),
            })?;

        let remote_entry = sftp_service
            .stat(session_id.clone(), remote_path.clone())
            .await?;

        let transfer_id = Uuid::new_v4().to_string();
        let progress = TransferProgress {
            transfer_id: transfer_id.clone(),
            status: TransferStatus::Queued,
            direction: TransferDirection::Download,
            local_path: local_path.clone(),
            remote_path: remote_path.clone(),
            total_bytes: remote_entry.size.unwrap_or(0),
            transferred_bytes: 0,
            speed_bytes_per_sec: None,
            eta_seconds: None,
            error: None,
            started_at: Utc::now(),
            completed_at: None,
            priority: 0,
            retry_count: 0,
            max_retries: 3,
            next_retry_at: None,
        };

        let meta = TransferMetadata::new(
            transfer_id.clone(),
            session_id,
            local_path,
            remote_path,
            TransferDirection::Download,
        );

        self.active_transfers.write().await.insert(transfer_id.clone(), progress.clone());
        self.metadata.write().await.insert(transfer_id.clone(), meta);

        let em = match emitter {
            Some(e) => Some(e),
            None => self.get_emitter().await,
        };

        if let Some(e) = em {
            e.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                transfer_id: transfer_id.clone(),
                transferred: 0,
                total: progress.total_bytes,
                status: "queued".to_string(),
            });
        }
        self.queue_notify.notify_one();

        Ok(transfer_id)
    }

    /// Process queued transfers atomically under write lock to prevent duplicate starts or slot overflow.
    pub async fn process_queue(&self) {
        let queued_ids = {
            let mut transfers = self.active_transfers.write().await;
            let active_count = transfers
                .values()
                .filter(|t| t.status == TransferStatus::InProgress)
                .count();
            if active_count >= self.max_concurrent {
                return;
            }
            let slots = self.max_concurrent - active_count;
            let mut list: Vec<(String, u8)> = transfers
                .values()
                .filter(|t| t.status == TransferStatus::Queued)
                .map(|t| (t.transfer_id.clone(), t.priority))
                .collect();
            list.sort_by_key(|(_, prio)| std::cmp::Reverse(*prio));

            let chosen: Vec<String> = list.into_iter().take(slots).map(|(id, _)| id).collect();
            for id in &chosen {
                if let Some(t) = transfers.get_mut(id) {
                    t.status = TransferStatus::InProgress;
                }
            }
            chosen
        };

        for transfer_id in queued_ids {
            let token = CancellationToken::new();
            self.cancellation_tokens
                .write()
                .await
                .insert(transfer_id.clone(), token.clone());

            let manager = self.clone();
            crate::utils::spawn(async move {
                manager.execute_transfer(transfer_id, token).await;
            });
        }
    }

    /// Execute single transfer using pipelined I/O
    async fn execute_transfer(
        &self,
        transfer_id: String,
        token: CancellationToken,
    ) {
        let (meta, start_offset, part_path) = {
            let metas = self.metadata.read().await;
            let m = match metas.get(&transfer_id) {
                Some(m) => m.clone(),
                None => return,
            };
            let cp = self.checkpoints.get(&transfer_id).await;
            let offset = cp.as_ref().map(|c| c.confirmed_offset).unwrap_or(0);
            let part = cp.map(|c| c.partial_path);
            (m, offset, part)
        };

        let sftp_service = match self.sftp_service.upgrade() {
            Some(s) => s,
            None => return,
        };

        let conn = match sftp_service.get_connection(&meta.session_id).await {
            Ok(c) => c,
            Err(e) => {
                self.fail_transfer(&transfer_id, &e.to_string()).await;
                return;
            }
        };

        let tid_progress = transfer_id.clone();
        let transfers_ref = self.active_transfers.clone();
        let current_emitter = self.get_emitter().await;

        let on_progress = move |snap: crate::services::sftp::transfer_io::ProgressSnapshot| {
            if let Ok(mut tr) = transfers_ref.try_write() {
                if let Some(t) = tr.get_mut(&tid_progress) {
                    t.transferred_bytes = snap.bytes_transferred;
                    t.speed_bytes_per_sec = Some(snap.speed_bytes_per_sec);
                    t.eta_seconds = snap.eta_seconds;
                }
            }

            if let Some(ref em) = current_emitter {
                em.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                    transfer_id: tid_progress.clone(),
                    transferred: snap.bytes_transferred,
                    total: snap.total_bytes,
                    status: "in_progress".to_string(),
                });
            }
        };

        let res = match meta.direction {
            TransferDirection::Upload => {
                upload_file_pipelined(
                    &conn.sftp,
                    UploadOptions {
                        local_path: meta.local_path.clone(),
                        remote_path: meta.remote_path.clone(),
                        start_offset,
                        custom_part_path: part_path,
                    },
                    token.clone(),
                    on_progress,
                )
                .await
                .map(|r| (r.completed, r.partial_path, r.bytes_transferred, r.total_bytes))
            }
            TransferDirection::Download => {
                download_file_pipelined(
                    &conn.sftp,
                    DownloadOptions {
                        remote_path: meta.remote_path.clone(),
                        local_path: meta.local_path.clone(),
                        start_offset,
                        custom_part_path: part_path,
                    },
                    token.clone(),
                    on_progress,
                )
                .await
                .map(|r| (r.completed, r.partial_path, r.bytes_transferred, r.total_bytes))
            }
        };

        match res {
            Ok((completed, partial_path, transferred, total)) => {
                if completed {
                    self.checkpoints.remove(&transfer_id).await;
                    let mut transfers = self.active_transfers.write().await;
                    if let Some(t) = transfers.get_mut(&transfer_id) {
                        t.status = TransferStatus::Completed;
                        t.transferred_bytes = total;
                        t.completed_at = Some(Utc::now());
                    }
                    if let Some(em) = self.get_emitter().await {
                        em.emit_event(crate::events::CoreEvent::SftpTransferComplete {
                            transfer_id: transfer_id.clone(),
                        });
                    }
                } else {
                    let is_cancelled = {
                        let transfers = self.active_transfers.read().await;
                        transfers.get(&transfer_id).map(|t| t.status == TransferStatus::Cancelled).unwrap_or(false)
                    };

                    if !is_cancelled {
                        // Paused or interrupted: save checkpoint
                        self.checkpoints.update(&transfer_id, transferred, &partial_path, total).await;
                        let mut transfers = self.active_transfers.write().await;
                        if let Some(t) = transfers.get_mut(&transfer_id) {
                            if t.status == TransferStatus::InProgress {
                                t.status = TransferStatus::Paused;
                            }
                        }
                    } else {
                        // Clean up partial file on cancel (remote for upload, local for download)
                        match meta.direction {
                            TransferDirection::Upload => {
                                let _ = conn.sftp.remove(&partial_path).await;
                            }
                            TransferDirection::Download => {
                                let _ = tokio::fs::remove_file(&partial_path).await;
                            }
                        }
                    }
                }
            }
            Err(e) => {
                self.fail_transfer(&transfer_id, &e.to_string()).await;
            }
        }

        {
            let mut tokens = self.cancellation_tokens.write().await;
            if tokens
                .get(&transfer_id)
                .is_some_and(|existing| existing.is_cancelled() == token.is_cancelled())
            {
                tokens.remove(&transfer_id);
            }
        }
        self.queue_notify.notify_one();
    }

    async fn fail_transfer(&self, transfer_id: &str, error: &str) {
        let mut transfers = self.active_transfers.write().await;
        if let Some(t) = transfers.get_mut(transfer_id) {
            t.status = TransferStatus::Failed;
            t.error = Some(error.to_string());
        }
        if let Some(em) = self.get_emitter().await {
            em.emit_event(crate::events::CoreEvent::SftpTransferError {
                transfer_id: transfer_id.to_string(),
                error: error.to_string(),
            });
        }
    }

    /// Pause active transfer
    pub async fn pause_transfer(&self, transfer_id: String) -> Result<(), SFTPError> {
        if let Some(token) = self.cancellation_tokens.read().await.get(&transfer_id) {
            token.cancel();
        }
        let mut transfers = self.active_transfers.write().await;
        if let Some(t) = transfers.get_mut(&transfer_id) {
            if t.status == TransferStatus::InProgress || t.status == TransferStatus::Queued {
                t.status = TransferStatus::Paused;
                if let Some(em) = self.get_emitter().await {
                    em.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred: t.transferred_bytes,
                        total: t.total_bytes,
                        status: "paused".to_string(),
                    });
                }
                return Ok(());
            }
            return Err(SFTPError::TransferNotResumable { transfer_id });
        }
        Err(SFTPError::TransferNotFound { transfer_id })
    }

    /// Resume paused transfer
    pub async fn resume_transfer(&self, transfer_id: String) -> Result<(), SFTPError> {
        let mut transfers = self.active_transfers.write().await;
        if let Some(t) = transfers.get_mut(&transfer_id) {
            if t.status == TransferStatus::Paused || t.status == TransferStatus::Failed {
                t.status = TransferStatus::Queued;
                t.error = None;
                if let Some(em) = self.get_emitter().await {
                    em.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred: t.transferred_bytes,
                        total: t.total_bytes,
                        status: "queued".to_string(),
                    });
                }
                self.queue_notify.notify_one();
                return Ok(());
            }
            return Err(SFTPError::TransferNotResumable { transfer_id });
        }
        Err(SFTPError::TransferNotFound { transfer_id })
    }

    /// Cancel transfer
    pub async fn cancel_transfer(&self, transfer_id: String) -> Result<(), SFTPError> {
        if let Some(token) = self.cancellation_tokens.read().await.get(&transfer_id) {
            token.cancel();
        }
        self.checkpoints.remove(&transfer_id).await;
        let mut transfers = self.active_transfers.write().await;
        if let Some(t) = transfers.get_mut(&transfer_id) {
            t.status = TransferStatus::Cancelled;
            if let Some(em) = self.get_emitter().await {
                em.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                    transfer_id: transfer_id.clone(),
                    transferred: t.transferred_bytes,
                    total: t.total_bytes,
                    status: "cancelled".to_string(),
                });
            }
            return Ok(());
        }
        Err(SFTPError::TransferNotFound { transfer_id })
    }

    /// Retry failed transfer
    pub async fn retry_transfer(&self, transfer_id: String) -> Result<(), SFTPError> {
        let mut transfers = self.active_transfers.write().await;
        if let Some(t) = transfers.get_mut(&transfer_id) {
            if t.status == TransferStatus::Failed || t.status == TransferStatus::Cancelled {
                t.status = TransferStatus::Queued;
                t.retry_count += 1;
                t.error = None;
                if let Some(em) = self.get_emitter().await {
                    em.emit_event(crate::events::CoreEvent::SftpTransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred: t.transferred_bytes,
                        total: t.total_bytes,
                        status: "queued".to_string(),
                    });
                }
                self.queue_notify.notify_one();
                return Ok(());
            }
            return Err(SFTPError::TransferNotResumable { transfer_id });
        }
        Err(SFTPError::TransferNotFound { transfer_id })
    }

    /// Set transfer priority
    pub async fn set_priority(&self, transfer_id: String, priority: u8) -> Result<(), SFTPError> {
        let mut transfers = self.active_transfers.write().await;
        if let Some(t) = transfers.get_mut(&transfer_id) {
            t.priority = priority;
            return Ok(());
        }
        Err(SFTPError::TransferNotFound { transfer_id })
    }

    /// Reorder queue
    pub async fn reorder_queue(&self, transfer_ids: Vec<String>) -> Result<(), SFTPError> {
        let mut transfers = self.active_transfers.write().await;
        let total = transfer_ids.len();
        for (index, id) in transfer_ids.iter().enumerate() {
            if let Some(t) = transfers.get_mut(id) {
                t.priority = (total - index).min(255) as u8;
            }
        }
        Ok(())
    }

    /// Get transfer progress
    pub async fn get_progress(&self, transfer_id: String) -> Result<TransferProgress, SFTPError> {
        let transfers = self.active_transfers.read().await;
        transfers.get(&transfer_id).cloned().ok_or(SFTPError::TransferNotFound { transfer_id })
    }

    /// Get all transfers with optional status filter
    pub async fn get_all_transfers(
        &self,
        status_filter: Option<TransferStatus>,
    ) -> Vec<TransferProgress> {
        let transfers = self.active_transfers.read().await;
        transfers
            .values()
            .filter(|t| {
                if let Some(ref filter) = status_filter {
                    &t.status == filter
                } else {
                    true
                }
            })
            .cloned()
            .collect()
    }

    /// Clear completed and cancelled transfers
    pub async fn clear_completed(&self) {
        let mut transfers = self.active_transfers.write().await;
        transfers.retain(|_, t| t.status != TransferStatus::Completed && t.status != TransferStatus::Cancelled);
        let mut metadata = self.metadata.write().await;
        metadata.retain(|id, _| transfers.contains_key(id));
    }
}
