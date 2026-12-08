// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod engine;
mod manager;
mod queue;
mod scheduler;
mod serializer;

pub use engine::SyncEngine;
pub use manager::SyncManager;
pub use queue::SyncQueue;
pub use scheduler::SyncScheduler;
pub use serializer::SyncSerializable;

use log::{error, info, warn};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::database::{error::DatabaseResult, service::DatabaseService};
use crate::models::sync::{log::SyncLog, SyncDirection};

/// High-level sync service that orchestrates all sync operations
pub struct SyncService {
    database_service: Arc<Mutex<DatabaseService>>,
    sync_manager: Arc<SyncManager>,
    sync_engine: Arc<SyncEngine>,
    sync_scheduler: Arc<SyncScheduler>,
    sync_queue: Arc<SyncQueue>,
}

impl SyncService {
    pub fn new(database_service: Arc<Mutex<DatabaseService>>) -> Self {
        let sync_manager = Arc::new(SyncManager::new(database_service.clone()));
        let sync_engine = Arc::new(SyncEngine::new(
            database_service.clone(),
            sync_manager.clone(),
        ));
        let sync_queue = Arc::new(SyncQueue::new(1)); // Max 1 concurrent sync
        let sync_scheduler = Arc::new(SyncScheduler::new(
            database_service.clone(),
            sync_engine.clone(),
            sync_queue.clone(),
        ));

        Self {
            database_service,
            sync_manager,
            sync_engine,
            sync_scheduler,
            sync_queue,
        }
    }

    /// Initialize sync service (start scheduler, load enabled databases)
    pub async fn initialize(&self) -> DatabaseResult<()> {
        let is_unlocked = {
            let db_service = self.database_service.lock().await;
            let manager = db_service.get_master_password_manager_arc();
            let manager_guard = manager.read().await;
            let status = manager_guard.get_status().await;
            status.is_unlocked
        };

        if !is_unlocked {
            return Ok(());
        }

        let configs = {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let local_guard = local_db.read().await;
            local_guard.get_all_external_databases().await?
        }; // Drop locks

        let auto_sync_enabled = {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let sync_settings = {
                let guard = local_db.read().await;
                guard.get_global_sync_settings().await?
            };

            sync_settings
                .as_ref()
                .map(|s| s.auto_sync_enabled)
                .unwrap_or(false)
        };

        if auto_sync_enabled {
            for config in configs {
                if let Err(e) = self.sync_manager.connect(&config).await {
                    error!("Failed to auto-connect to {}: {}", config.name, e);
                } else {
                    self.sync_scheduler
                        .enable_database(config.base.id.clone())
                        .await?;
                }
            }
        }

        // Cleanup old sync logs (older than 30 days)
        {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let local_guard = local_db.read().await;
            match local_guard.delete_old_sync_logs(30).await {
                Ok(deleted) => {
                    if deleted > 0 {
                        info!("[SyncService] Cleaned up {} old sync logs", deleted);
                    }
                }
                Err(e) => {
                    warn!(
                        "[SyncService] Warning: Failed to cleanup old sync logs: {}",
                        e
                    );
                }
            }
        }

        self.sync_scheduler.start().await?;

        Ok(())
    }
    /// Shutdown sync service
    pub async fn shutdown(&self) -> DatabaseResult<()> {
        self.sync_scheduler.stop().await?;

        self.sync_manager.disconnect_all().await?;

        Ok(())
    }

    /// Connect to an external database
    pub async fn connect(&self, database_id: &str) -> DatabaseResult<()> {
        let config = {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let local_db_guard = local_db.read().await;

            local_db_guard
                .find_external_database_by_id(database_id)
                .await?
                .ok_or_else(|| {
                    crate::database::error::DatabaseError::NotFound(format!(
                        "External database not found: {}",
                        database_id
                    ))
                })?
                .clone() // Clone to move out of the lock
        }; // Drop locks here

        self.sync_manager.connect(&config).await
    }

    /// Disconnect from an external database
    pub async fn disconnect(&self, database_id: &str) -> DatabaseResult<()> {
        self.sync_manager.disconnect(database_id).await
    }

    /// Check if database is connected
    pub async fn is_connected(&self, database_id: &str) -> bool {
        self.sync_manager.is_connected(database_id).await
    }

    /// Perform a sync operation
    pub async fn sync(
        &self,
        database_id: &str,
        direction: SyncDirection,
    ) -> DatabaseResult<SyncLog> {
        // Acquire sync queue slot to prevent concurrent syncs
        let _guard = self.sync_queue.acquire(database_id).await.ok_or_else(|| {
            crate::database::error::DatabaseError::SyncError(
                "Sync already in progress for this database".to_string(),
            )
        })?;

        let config = {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let local_db_guard = local_db.read().await;

            local_db_guard
                .find_external_database_by_id(database_id)
                .await?
                .ok_or_else(|| {
                    crate::database::error::DatabaseError::NotFound(format!(
                        "External database not found: {}",
                        database_id
                    ))
                })?
                .clone()
        }; // Drop locks here

        let result = match direction {
            SyncDirection::Push => self.sync_engine.push(&config).await,
            SyncDirection::Pull => self.sync_engine.pull(&config).await,
            SyncDirection::Bidirectional => self.sync_engine.sync(&config).await,
        };

        match &result {
            Ok(log) => info!(
                "SyncService::sync: Sync completed successfully. Records synced: {}",
                log.records_synced
            ),
            Err(e) => error!("SyncService::sync: Sync failed: {}", e),
        }

        result
        // _guard drops here, releasing the sync slot
    }

    /// Get sync status for a database
    pub async fn get_status(&self, database_id: &str) -> DatabaseResult<SyncServiceStatus> {
        let is_connected = self.sync_manager.is_connected(database_id).await;

        let db_service = self.database_service.lock().await;
        let local_db = db_service.get_local_database();
        let last_sync_log = local_db
            .read()
            .await
            .get_sync_logs(database_id, Some(1))
            .await?
            .into_iter()
            .next();

        let scheduler_enabled = self
            .sync_scheduler
            .get_enabled_databases()
            .await
            .contains(&database_id.to_string());

        Ok(SyncServiceStatus {
            is_connected,
            last_sync: last_sync_log,
            scheduler_enabled,
        })
    }

    /// Enable auto-sync for a database
    pub async fn enable_auto_sync(&self, database_id: &str) -> DatabaseResult<()> {
        let db_service = self.database_service.lock().await;
        let local_db = db_service.get_local_database();
        let config = local_db
            .read()
            .await
            .find_external_database_by_id(database_id)
            .await?
            .ok_or_else(|| {
                crate::database::error::DatabaseError::NotFound(format!(
                    "External database not found: {}",
                    database_id
                ))
            })?;

        let update_request = crate::models::sync::UpdateSyncSettingsRequest {
            is_active: None,
            auto_sync_enabled: Some(true),
            sync_interval_minutes: None,
            conflict_strategy: None,
            sync_direction: None,
            selected_database_id: None,
        };

        local_db
            .write()
            .await
            .update_sync_settings(&update_request)
            .await?;

        self.sync_scheduler
            .enable_database(config.base.id.clone())
            .await
    }

    /// Disable auto-sync for a database
    pub async fn disable_auto_sync(&self, database_id: &str) -> DatabaseResult<()> {
        let db_service = self.database_service.lock().await;
        let local_db = db_service.get_local_database();
        let config = local_db
            .read()
            .await
            .find_external_database_by_id(database_id)
            .await?
            .ok_or_else(|| {
                crate::database::error::DatabaseError::NotFound(format!(
                    "External database not found: {}",
                    database_id
                ))
            })?;

        let update_request = crate::models::sync::UpdateSyncSettingsRequest {
            is_active: None,
            auto_sync_enabled: Some(false),
            sync_interval_minutes: None,
            conflict_strategy: None,
            sync_direction: None,
            selected_database_id: None,
        };

        local_db
            .write()
            .await
            .update_sync_settings(&update_request)
            .await?;

        let _ = config; // Suppress unused warning

        self.sync_scheduler.disable_database(database_id).await
    }

    /// Resolve a manual sync conflict by applying the winning record locally and remotely (if connected)
    pub async fn resolve_conflict(
        &self,
        conflict_id: &str,
        strategy: crate::models::sync::ConflictResolutionStrategy,
    ) -> DatabaseResult<()> {
        use crate::models::sync::ConflictResolutionStrategy;
        use chrono::{DateTime, Utc};

        if matches!(strategy, ConflictResolutionStrategy::Manual) {
            return Err(crate::database::error::DatabaseError::SyncError(
                "Cannot resolve conflict with Manual strategy".to_string(),
            ));
        }

        let (conflict, selected_db_id) = {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let local_guard = local_db.read().await;
            let unresolved = local_guard.get_unresolved_conflict_resolutions().await?;
            let conflict = unresolved
                .into_iter()
                .find(|c| c.id == conflict_id)
                .ok_or_else(|| {
                    crate::database::error::DatabaseError::NotFound(format!(
                        "Conflict resolution not found: {}",
                        conflict_id
                    ))
                })?;
            let selected_db_id = local_guard
                .get_global_sync_settings()
                .await?
                .and_then(|s| s.selected_database_id);
            (conflict, selected_db_id)
        };

        let parse_ts = |val: &serde_json::Value, camel: &str, snake: &str| -> Option<DateTime<Utc>> {
            val.get(camel)
                .or_else(|| val.get(snake))
                .and_then(|v| v.as_str())
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc))
        };

        let winner = match strategy {
            ConflictResolutionStrategy::LocalWins => conflict.local_data.clone(),
            ConflictResolutionStrategy::RemoteWins => conflict.remote_data.clone(),
            ConflictResolutionStrategy::LastWriteWins => {
                let l = parse_ts(&conflict.local_data, "updatedAt", "updated_at");
                let r = parse_ts(&conflict.remote_data, "updatedAt", "updated_at");
                match (l, r) {
                    (Some(lt), Some(rt)) if lt >= rt => conflict.local_data.clone(),
                    _ => conflict.remote_data.clone(),
                }
            }
            ConflictResolutionStrategy::FirstWriteWins => {
                let l = parse_ts(&conflict.local_data, "createdAt", "created_at");
                let r = parse_ts(&conflict.remote_data, "createdAt", "created_at");
                match (l, r) {
                    (Some(lt), Some(rt)) if lt <= rt => conflict.local_data.clone(),
                    _ => conflict.remote_data.clone(),
                }
            }
            ConflictResolutionStrategy::Manual => unreachable!(),
        };

        {
            let db_service = self.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let local_guard = local_db.write().await;
            if !winner.is_null() {
                engine::apply_remote_record(&local_guard, &conflict.entity_type, &winner).await?;
            }
            local_guard
                .resolve_conflict_resolution(conflict_id, strategy)
                .await?;
        }

        if !winner.is_null() {
            if let Some(db_id) = selected_db_id {
                if self.sync_manager.is_connected(&db_id).await {
                    let remote = self.sync_manager.get_provider(&db_id).await?;
                    remote
                        .push_records(&conflict.entity_type, vec![winner])
                        .await?;
                }
            }
        }

        Ok(())
    }

    /// Get overall service statistics
    pub async fn get_statistics(&self) -> SyncServiceStatistics {
        let connection_stats = self.sync_manager.get_connection_stats().await;
        let scheduler_stats = self.sync_scheduler.get_stats().await;

        SyncServiceStatistics {
            active_connections: connection_stats.total_connections,
            scheduler_running: scheduler_stats.is_running,
            auto_sync_enabled_count: scheduler_stats.enabled_databases_count,
        }
    }
}

/// Sync service status
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncServiceStatus {
    pub is_connected: bool,
    pub last_sync: Option<SyncLog>,
    pub scheduler_enabled: bool,
}

/// Service-wide statistics
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncServiceStatistics {
    pub active_connections: usize,
    pub scheduler_running: bool,
    pub auto_sync_enabled_count: usize,
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_sync_service_creation() {}
}
