// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::{DateTime, Utc};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::database::{
    error::{DatabaseError, DatabaseResult},
    service::DatabaseService,
    traits::Database,
};
use crate::models::sync::{
    external_db::ExternalDatabaseConfig,
    log::{SyncDirection, SyncLog, SyncStatus},
    ConflictResolutionStrategy,
};
use crate::services::sync::manager::SyncManager;

/// Apply a serialized remote record to the local SQLite database.
/// Logs a warning on deserialization failure rather than silently dropping the record.
pub(crate) async fn apply_remote_record(
    local_guard: &crate::database::providers::SQLiteProvider,
    table: &str,
    record: &serde_json::Value,
) -> DatabaseResult<bool> {
    use crate::services::sync::SyncSerializable;

    match table {
        "ssh_profiles" => match crate::models::ssh::SSHProfile::from_json(record) {
            Ok(profile) => {
                local_guard.save_ssh_profile(&profile).await?;
                Ok(true)
            }
            Err(e) => {
                log::warn!("[SyncEngine] Failed to deserialize ssh_profiles record: {}", e);
                Ok(false)
            }
        },
        "ssh_groups" => match crate::models::ssh::SSHGroup::from_json(record) {
            Ok(group) => {
                local_guard.save_ssh_group(&group).await?;
                Ok(true)
            }
            Err(e) => {
                log::warn!("[SyncEngine] Failed to deserialize ssh_groups record: {}", e);
                Ok(false)
            }
        },
        "ssh_keys" => match crate::models::ssh::SSHKey::from_json(record) {
            Ok(key) => {
                local_guard.save_ssh_key(&key).await?;
                Ok(true)
            }
            Err(e) => {
                log::warn!("[SyncEngine] Failed to deserialize ssh_keys record: {}", e);
                Ok(false)
            }
        },
        "saved_command_groups" => {
            match crate::models::saved_command::SavedCommandGroup::from_json(record) {
                Ok(group) => {
                    local_guard.save_saved_command_group(&group).await?;
                    Ok(true)
                }
                Err(e) => {
                    log::warn!(
                        "[SyncEngine] Failed to deserialize saved_command_groups record: {}",
                        e
                    );
                    Ok(false)
                }
            }
        }
        "saved_commands" => match crate::models::saved_command::SavedCommand::from_json(record) {
            Ok(command) => {
                local_guard.save_saved_command(&command).await?;
                Ok(true)
            }
            Err(e) => {
                log::warn!(
                    "[SyncEngine] Failed to deserialize saved_commands record: {}",
                    e
                );
                Ok(false)
            }
        },
        "ssh_tunnels" => match crate::models::ssh::SSHTunnel::from_json(record) {
            Ok(tunnel) => {
                local_guard.save_ssh_tunnel(&tunnel).await?;
                Ok(true)
            }
            Err(e) => {
                log::warn!("[SyncEngine] Failed to deserialize ssh_tunnels record: {}", e);
                Ok(false)
            }
        },
        _ => Ok(false),
    }
}

fn parse_record_ts(record: &serde_json::Value, camel: &str, snake: &str) -> Option<DateTime<Utc>> {
    record
        .get(camel)
        .or_else(|| record.get(snake))
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

fn is_suppressed_by_tombstone(
    tombstones: &std::collections::HashMap<String, DateTime<Utc>>,
    id: &str,
    record: &serde_json::Value,
) -> bool {
    if let Some(&deleted_at) = tombstones.get(id) {
        match parse_record_ts(record, "updatedAt", "updated_at") {
            Some(remote_updated) => remote_updated <= deleted_at,
            None => true,
        }
    } else {
        false
    }
}

/// Sync engine for managing data synchronization
pub struct SyncEngine {
    database_service: Arc<Mutex<DatabaseService>>,
    sync_manager: Arc<SyncManager>,
}

impl SyncEngine {
    pub fn new(
        database_service: Arc<Mutex<DatabaseService>>,
        sync_manager: Arc<SyncManager>,
    ) -> Self {
        Self {
            database_service,
            sync_manager,
        }
    }

    /// Push local data to remote database
    pub async fn push(&self, config: &ExternalDatabaseConfig) -> DatabaseResult<SyncLog> {
        let mut sync_log = self.create_sync_log(config, SyncDirection::Push).await?;

        match self.push_internal(config).await {
            Ok(stats) => {
                sync_log.status = SyncStatus::Completed;
                sync_log.records_synced = stats.total_synced as i32;
                sync_log.conflicts_resolved = stats.conflicts_resolved as i32;
                sync_log.manual_conflicts = stats.manual_conflicts as i32;
                sync_log.completed_at = Some(Utc::now());
            }
            Err(e) => {
                sync_log.status = SyncStatus::Failed;
                sync_log.error_message = Some(e.to_string());
                sync_log.completed_at = Some(Utc::now());
            }
        }

        self.save_sync_log(&sync_log).await?;
        Ok(sync_log)
    }

    /// Pull remote data to local database
    pub async fn pull(&self, config: &ExternalDatabaseConfig) -> DatabaseResult<SyncLog> {
        let mut sync_log = self.create_sync_log(config, SyncDirection::Pull).await?;

        match self.pull_internal(config).await {
            Ok(stats) => {
                sync_log.status = SyncStatus::Completed;
                sync_log.records_synced = stats.total_synced as i32;
                sync_log.conflicts_resolved = stats.conflicts_resolved as i32;
                sync_log.manual_conflicts = stats.manual_conflicts as i32;
                sync_log.completed_at = Some(Utc::now());
            }
            Err(e) => {
                sync_log.status = SyncStatus::Failed;
                sync_log.error_message = Some(e.to_string());
                sync_log.completed_at = Some(Utc::now());
            }
        }

        self.save_sync_log(&sync_log).await?;
        Ok(sync_log)
    }

    /// Full bidirectional sync with conflict resolution
    pub async fn sync(&self, config: &ExternalDatabaseConfig) -> DatabaseResult<SyncLog> {
        let mut sync_log = self
            .create_sync_log(config, SyncDirection::Bidirectional)
            .await?;

        match self.sync_internal(config).await {
            Ok(stats) => {
                sync_log.status = SyncStatus::Completed;
                sync_log.records_synced = stats.total_synced as i32;
                sync_log.conflicts_resolved = stats.conflicts_resolved as i32;
                sync_log.manual_conflicts = stats.manual_conflicts as i32;
                sync_log.completed_at = Some(Utc::now());
            }
            Err(e) => {
                sync_log.status = SyncStatus::Failed;
                sync_log.error_message = Some(e.to_string());
                sync_log.completed_at = Some(Utc::now());
            }
        }

        self.save_sync_log(&sync_log).await?;
        Ok(sync_log)
    }

    /// Internal push implementation - Push local data to remote
    async fn push_internal(&self, config: &ExternalDatabaseConfig) -> DatabaseResult<SyncStats> {
        use crate::services::sync::SyncSerializable;

        self.sync_manager.ensure_connection(config).await?;
        let remote = self.sync_manager.get_provider(&config.base.id).await?;

        let mut stats = SyncStats::default();

        let db_service = self.database_service.lock().await;
        let local = db_service.get_local_database();
        let local_guard = local.read().await;

        let profiles = local_guard.find_all_ssh_profiles().await?;
        let json_profiles: Vec<_> = profiles.iter().filter_map(|p| p.to_json().ok()).collect();
        if !json_profiles.is_empty() {
            let count = remote.push_records("ssh_profiles", json_profiles).await?;
            stats.total_synced += count;
        }

        let groups = local_guard.find_all_ssh_groups().await?;
        let json_groups: Vec<_> = groups.iter().filter_map(|g| g.to_json().ok()).collect();
        if !json_groups.is_empty() {
            let count = remote.push_records("ssh_groups", json_groups).await?;
            stats.total_synced += count;
        }

        let keys = local_guard.find_all_ssh_keys().await?;
        let json_keys: Vec<_> = keys.iter().filter_map(|k| k.to_json().ok()).collect();
        if !json_keys.is_empty() {
            let count = remote.push_records("ssh_keys", json_keys).await?;
            stats.total_synced += count;
        }

        let cmd_groups = local_guard.find_all_saved_command_groups().await?;
        let json_cmd_groups: Vec<_> = cmd_groups.iter().filter_map(|g| g.to_json().ok()).collect();
        if !json_cmd_groups.is_empty() {
            let count = remote
                .push_records("saved_command_groups", json_cmd_groups)
                .await?;
            stats.total_synced += count;
        }

        let commands = local_guard.find_all_saved_commands().await?;
        let json_commands: Vec<_> = commands.iter().filter_map(|c| c.to_json().ok()).collect();
        if !json_commands.is_empty() {
            let count = remote.push_records("saved_commands", json_commands).await?;
            stats.total_synced += count;
        }

        let tunnels = local_guard.find_all_ssh_tunnels().await?;
        let json_tunnels: Vec<_> = tunnels.iter().filter_map(|t| t.to_json().ok()).collect();
        if !json_tunnels.is_empty() {
            let count = remote.push_records("ssh_tunnels", json_tunnels).await?;
            stats.total_synced += count;
        }

        Ok(stats)
    }

    /// Internal pull implementation - Pull remote data to local in FK order
    async fn pull_internal(&self, config: &ExternalDatabaseConfig) -> DatabaseResult<SyncStats> {
        self.sync_manager.ensure_connection(config).await?;
        let remote = self.sync_manager.get_provider(&config.base.id).await?;

        let mut stats = SyncStats::default();

        let last_sync = self.get_last_sync_time(&config.base.id).await?;

        let db_service = self.database_service.lock().await;
        let local = db_service.get_local_database();
        drop(db_service);

        let local_guard = local.write().await;

        for table in [
            "ssh_groups",
            "ssh_keys",
            "ssh_profiles",
            "ssh_tunnels",
            "saved_command_groups",
            "saved_commands",
        ] {
            let tombstones = local_guard.get_tombstones(table).await?;
            let records = remote.pull_records(table, last_sync).await?;
            for json in records {
                let id = json.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                if !id.is_empty() && is_suppressed_by_tombstone(&tombstones, id, &json) {
                    continue;
                }
                if apply_remote_record(&local_guard, table, &json).await? {
                    stats.total_synced += 1;
                }
            }
        }

        Ok(stats)
    }

    /// Internal bidirectional sync with conflict resolution
    async fn sync_internal(&self, config: &ExternalDatabaseConfig) -> DatabaseResult<SyncStats> {
        use crate::models::sync::ConflictResolutionStrategy;

        self.sync_manager.ensure_connection(config).await?;
        let remote = self.sync_manager.get_provider(&config.base.id).await?;

        let last_sync = self.get_last_sync_time(&config.base.id).await?;

        let strategy = {
            let db_service = self.database_service.lock().await;
            let local = db_service.get_local_database();
            let sync_settings = {
                let guard = local.read().await;
                guard.get_global_sync_settings().await?
            };
            drop(db_service); // Explicitly drop lock before proceeding
            sync_settings
                .map(|s| s.conflict_strategy)
                .unwrap_or(ConflictResolutionStrategy::Manual)
        };

        // Sync tables sequentially in FK dependency order
        let group_stats = self
            .sync_table_bidirectional(&remote, "ssh_groups", last_sync, strategy)
            .await?;
        let key_stats = self
            .sync_table_bidirectional(&remote, "ssh_keys", last_sync, strategy)
            .await?;
        let profile_stats = self
            .sync_table_bidirectional(&remote, "ssh_profiles", last_sync, strategy)
            .await?;
        let tunnel_stats = self
            .sync_table_bidirectional(&remote, "ssh_tunnels", last_sync, strategy)
            .await?;
        let cmd_group_stats = self
            .sync_table_bidirectional(&remote, "saved_command_groups", last_sync, strategy)
            .await?;
        let cmd_stats = self
            .sync_table_bidirectional(&remote, "saved_commands", last_sync, strategy)
            .await?;

        // Merge all stats
        let mut stats = SyncStats::default();
        stats.merge(profile_stats);
        stats.merge(group_stats);
        stats.merge(key_stats);
        stats.merge(tunnel_stats);
        stats.merge(cmd_group_stats);
        stats.merge(cmd_stats);

        Ok(stats)
    }

    /// Sync a single table bidirectionally with conflict resolution
    async fn sync_table_bidirectional(
        &self,
        remote: &Arc<dyn crate::database::traits_sync::SyncTarget>,
        table: &str,
        last_sync: Option<DateTime<Utc>>,
        strategy: ConflictResolutionStrategy,
    ) -> DatabaseResult<SyncStats> {
        use crate::services::sync::SyncSerializable;
        use chrono::Utc;
        use serde_json::Value;
        use std::collections::HashMap;

        let mut stats = SyncStats::default();

        let db_service = self.database_service.lock().await;
        let local = db_service.get_local_database();
        drop(db_service);

        let (local_records, tombstones) = {
            let local_guard = local.read().await;
            let tombstones = local_guard.get_tombstones(table).await?;
            let records = match table {
                "ssh_profiles" => {
                    let profiles = local_guard.find_all_ssh_profiles().await?;
                    profiles
                        .iter()
                        .filter_map(|p| p.to_json().ok())
                        .collect::<Vec<_>>()
                }
                "ssh_groups" => {
                    let groups = local_guard.find_all_ssh_groups().await?;
                    groups
                        .iter()
                        .filter_map(|g| g.to_json().ok())
                        .collect::<Vec<_>>()
                }
                "ssh_keys" => {
                    let keys = local_guard.find_all_ssh_keys().await?;
                    keys.iter()
                        .filter_map(|k| k.to_json().ok())
                        .collect::<Vec<_>>()
                }
                "saved_command_groups" => {
                    let groups = local_guard.find_all_saved_command_groups().await?;
                    groups
                        .iter()
                        .filter_map(|g| g.to_json().ok())
                        .collect::<Vec<_>>()
                }
                "saved_commands" => {
                    let commands = local_guard.find_all_saved_commands().await?;
                    commands
                        .iter()
                        .filter_map(|c| c.to_json().ok())
                        .collect::<Vec<_>>()
                }
                "ssh_tunnels" => {
                    let tunnels = local_guard.find_all_ssh_tunnels().await?;
                    tunnels
                        .iter()
                        .filter_map(|t| t.to_json().ok())
                        .collect::<Vec<_>>()
                }
                _ => vec![],
            };
            (records, tombstones)
        };

        let remote_records = remote.pull_records(table, last_sync).await?;

        let local_ids: Vec<String> = local_records
            .iter()
            .filter_map(|r| r.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();

        let remote_versions = remote.get_record_versions(table, local_ids.clone()).await?;

        let local_versions: HashMap<String, u64> = local_records
            .iter()
            .filter_map(|r| {
                let id = r.get("id")?.as_str()?.to_string();
                let version = r.get("version")?.as_u64()?;
                Some((id, version))
            })
            .collect();

        let remote_records_map: HashMap<String, Value> = remote_records
            .into_iter()
            .filter_map(|r| {
                let id = r.get("id").and_then(|v| v.as_str())?.to_string();
                Some((id, r))
            })
            .collect();

        let mut records_to_push = Vec::new();
        let mut ids_remote_should_apply = std::collections::HashSet::new();

        for local_record in local_records {
            if let Some(id) = local_record.get("id").and_then(|v| v.as_str()) {
                if let Some(&remote_version) = remote_versions.get(id) {
                    let local_version = local_versions.get(id).copied().unwrap_or(0);
                    let remote_record = remote_records_map.get(id);

                    let local_updated = parse_record_ts(&local_record, "updatedAt", "updated_at");
                    let remote_updated =
                        remote_record.and_then(|r| parse_record_ts(r, "updatedAt", "updated_at"));
                    let both_modified_since_sync = matches!(
                        (last_sync, local_updated, remote_updated),
                        (Some(ls), Some(l), Some(r)) if l > ls && r > ls && l != r
                    );

                    if local_version > remote_version && !both_modified_since_sync {
                        records_to_push.push(local_record);
                    } else if remote_version > local_version
                        || (local_version == remote_version && both_modified_since_sync)
                        || (local_version > remote_version && both_modified_since_sync)
                    {
                        match strategy {
                            ConflictResolutionStrategy::LocalWins => {
                                records_to_push.push(local_record);
                                stats.conflicts_resolved += 1;
                            }
                            ConflictResolutionStrategy::RemoteWins => {
                                ids_remote_should_apply.insert(id.to_string());
                                stats.conflicts_resolved += 1;
                            }
                            ConflictResolutionStrategy::LastWriteWins => {
                                match (local_updated, remote_updated) {
                                    (Some(l), Some(r)) if l >= r => {
                                        records_to_push.push(local_record);
                                    }
                                    _ => {
                                        ids_remote_should_apply.insert(id.to_string());
                                    }
                                }
                                stats.conflicts_resolved += 1;
                            }
                            ConflictResolutionStrategy::FirstWriteWins => {
                                let local_created =
                                    parse_record_ts(&local_record, "createdAt", "created_at");
                                let remote_created = remote_record
                                    .and_then(|r| parse_record_ts(r, "createdAt", "created_at"));

                                match (local_created, remote_created) {
                                    (Some(l), Some(r)) if l <= r => {
                                        records_to_push.push(local_record);
                                    }
                                    _ => {
                                        ids_remote_should_apply.insert(id.to_string());
                                    }
                                }
                                stats.conflicts_resolved += 1;
                            }
                            ConflictResolutionStrategy::Manual => {
                                let conflict = crate::models::sync::conflict::ConflictResolution {
                                    id: uuid::Uuid::new_v4().to_string(),
                                    entity_type: table.to_string(),
                                    entity_id: id.to_string(),
                                    local_data: local_record.clone(),
                                    remote_data: remote_record.cloned().unwrap_or(Value::Null),
                                    resolution_strategy: None,
                                    resolved_at: None,
                                    created_at: Utc::now(),
                                };
                                local.write().await.save_conflict_resolution(&conflict).await?;
                                stats.manual_conflicts += 1;
                            }
                        }
                    }
                } else {
                    records_to_push.push(local_record);
                }
            }
        }

        if !records_to_push.is_empty() {
            let count = remote.push_records(table, records_to_push).await?;
            stats.total_synced += count;
        }

        for (id, remote_record) in &remote_records_map {
            // Apply if remote record is new (not in local) or explicitly chosen to win,
            // unless suppressed by a newer local deletion tombstone.
            let should_apply =
                !local_versions.contains_key(id) || ids_remote_should_apply.contains(id);
            if should_apply && is_suppressed_by_tombstone(&tombstones, id, remote_record) {
                continue;
            }

            if should_apply {
                let local_guard = local.write().await;
                if apply_remote_record(&local_guard, table, remote_record).await? {
                    stats.total_synced += 1;
                }
            }
        }

        Ok(stats)
    }

    /// Create a new sync log entry
    async fn create_sync_log(
        &self,
        config: &ExternalDatabaseConfig,
        direction: SyncDirection,
    ) -> DatabaseResult<SyncLog> {
        let db_service = self.database_service.lock().await;
        let local = db_service.get_local_database();
        let local_guard = local.read().await;
        let device = local_guard
            .get_current_device()
            .await?
            .ok_or_else(|| DatabaseError::NotFound("Current device not found".to_string()))?;

        Ok(SyncLog {
            id: uuid::Uuid::new_v4().to_string(),
            database_id: config.base.id.clone(),
            device_id: device.device_id.clone(),
            direction,
            status: SyncStatus::InProgress,
            started_at: Utc::now(),
            completed_at: None,
            records_synced: 0,
            conflicts_resolved: 0,
            manual_conflicts: 0,
            error_message: None,
        })
    }

    /// Save sync log to database
    async fn save_sync_log(&self, log: &SyncLog) -> DatabaseResult<()> {
        let db_service = self.database_service.lock().await;
        let local = db_service.get_local_database();
        let guard = local.write().await;
        guard.save_sync_log(log).await
    }

    /// Get last completed sync time for a database
    async fn get_last_sync_time(&self, database_id: &str) -> DatabaseResult<Option<DateTime<Utc>>> {
        let db_service = self.database_service.lock().await;
        let local = db_service.get_local_database();
        let guard = local.read().await;
        let logs = guard.get_sync_logs(database_id, Some(20)).await?;

        Ok(logs
            .into_iter()
            .find(|log| log.status == SyncStatus::Completed)
            .and_then(|log| log.completed_at))
    }

}

/// Sync statistics
#[derive(Debug, Default, Clone)]
struct SyncStats {
    total_synced: usize,
    conflicts_resolved: usize,
    manual_conflicts: usize,
}

impl SyncStats {
    fn merge(&mut self, other: SyncStats) {
        self.total_synced += other.total_synced;
        self.conflicts_resolved += other.conflicts_resolved;
        self.manual_conflicts += other.manual_conflicts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_stats_merge() {
        let mut stats1 = SyncStats {
            total_synced: 10,
            conflicts_resolved: 2,
            manual_conflicts: 1,
        };

        let stats2 = SyncStats {
            total_synced: 5,
            conflicts_resolved: 1,
            manual_conflicts: 0,
        };

        stats1.merge(stats2);

        assert_eq!(stats1.total_synced, 15);
        assert_eq!(stats1.conflicts_resolved, 3);
        assert_eq!(stats1.manual_conflicts, 1);
    }

    #[test]
    fn test_tombstone_suppression() {
        let now = Utc::now();
        let mut tombstones = std::collections::HashMap::new();
        tombstones.insert("rec-1".to_string(), now);

        let older = serde_json::json!({
            "id": "rec-1",
            "updatedAt": (now - chrono::Duration::seconds(10)).to_rfc3339(),
        });
        assert!(is_suppressed_by_tombstone(&tombstones, "rec-1", &older));

        let newer = serde_json::json!({
            "id": "rec-1",
            "updatedAt": (now + chrono::Duration::seconds(10)).to_rfc3339(),
        });
        assert!(!is_suppressed_by_tombstone(&tombstones, "rec-1", &newer));
        assert!(!is_suppressed_by_tombstone(&tombstones, "rec-2", &older));
    }
}
