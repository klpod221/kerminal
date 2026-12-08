// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use sqlx::Row;

use crate::{
    database::error::{DatabaseError, DatabaseResult},
    models::ssh::{SSHGroup, SSHKey, SSHProfile},
};

use super::SQLiteProvider;

pub async fn save_ssh_profile(provider: &SQLiteProvider, model: &SSHProfile) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query(
        r#"
        INSERT INTO ssh_profiles (
            id, name, host, port, username, group_id, auth_method, auth_data, jump_hosts,
            description, color, timeout, keep_alive, compression, proxy, command, working_dir, env, created_at, updated_at,
            device_id, version, sync_status
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
            name = excluded.name,
            host = excluded.host,
            port = excluded.port,
            username = excluded.username,
            group_id = excluded.group_id,
            auth_method = excluded.auth_method,
            auth_data = excluded.auth_data,
            jump_hosts = excluded.jump_hosts,
            description = excluded.description,
            color = excluded.color,
            timeout = excluded.timeout,
            keep_alive = excluded.keep_alive,
            compression = excluded.compression,
            proxy = excluded.proxy,
            command = excluded.command,
            working_dir = excluded.working_dir,
            env = excluded.env,
            updated_at = excluded.updated_at,
            device_id = excluded.device_id,
            version = excluded.version,
            sync_status = excluded.sync_status
    "#,
    )
    .bind(&model.base.id)
    .bind(&model.name)
    .bind(&model.host)
    .bind(model.port as i32)
    .bind(&model.username)
    .bind(&model.group_id)
    .bind(serde_json::to_string(&model.auth_method).unwrap_or_default())
    .bind(serde_json::to_string(&model.auth_data).unwrap_or_default())
    .bind(model.jump_hosts.as_ref().map(|jh| serde_json::to_string(jh).unwrap_or_default()))
    .bind(&model.description)
    .bind(&model.color)
    .bind(model.timeout.map(|t| t as i32))
    .bind(model.keep_alive)
    .bind(model.compression)
    .bind(model.proxy.as_ref().map(|p| serde_json::to_string(p).unwrap_or_default()))
    .bind(&model.command)
    .bind(&model.working_dir)
    .bind(serde_json::to_string(&model.env).unwrap_or_default())
    .bind(model.base.created_at)
    .bind(model.base.updated_at)
    .bind(&model.base.device_id)
    .bind(model.base.version as i64)
    .bind(serde_json::to_string(&model.base.sync_status).unwrap_or_default())
    .execute(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(())
}

pub async fn find_ssh_profile_by_id(
    provider: &SQLiteProvider,
    id: &str,
) -> DatabaseResult<Option<SSHProfile>> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let row = sqlx::query(
        "SELECT id, name, host, port, username, group_id, auth_method, auth_data, jump_hosts, description, color, timeout, keep_alive, compression, proxy, command, working_dir, env, created_at, updated_at, device_id, version, sync_status FROM ssh_profiles WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    if let Some(row) = row {
        let profile = SSHProfile {
            base: crate::models::base::BaseModel {
                id: row.get("id"),
                created_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("created_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                updated_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("updated_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                device_id: row.get("device_id"),
                version: row.get::<i64, _>("version") as u64,
                sync_status: serde_json::from_str(&row.get::<String, _>("sync_status"))
                    .unwrap_or(crate::database::traits::SyncStatus::Synced),
            },
            name: row.get("name"),
            host: row.get("host"),
            port: row.get::<i32, _>("port") as u16,
            username: row.get("username"),
            group_id: row.get("group_id"),
            auth_method: serde_json::from_str(&row.get::<String, _>("auth_method"))
                .map_err(DatabaseError::SerializationError)?,
            auth_data: serde_json::from_str(&row.get::<String, _>("auth_data"))
                .map_err(DatabaseError::SerializationError)?,
            timeout: row.get::<Option<i32>, _>("timeout").map(|t| t as u32),
            keep_alive: row.get("keep_alive"),
            compression: row.get("compression"),
            proxy: row
                .get::<Option<String>, _>("proxy")
                .and_then(|s| serde_json::from_str(&s).ok()),
            jump_hosts: row
                .get::<Option<String>, _>("jump_hosts")
                .and_then(|s| serde_json::from_str(&s).ok()),
            color: row.get("color"),
            description: row.get("description"),
            command: row.get("command"),
            working_dir: row.get("working_dir"),
            env: serde_json::from_str(&row.get::<String, _>("env")).ok(),
        };
        Ok(Some(profile))
    } else {
        Ok(None)
    }
}

pub async fn find_all_ssh_profiles(provider: &SQLiteProvider) -> DatabaseResult<Vec<SSHProfile>> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let rows = sqlx::query(
        "SELECT id, name, host, port, username, group_id, auth_method, auth_data, jump_hosts, description, color, timeout, keep_alive, compression, proxy, command, working_dir, env, created_at, updated_at, device_id, version, sync_status FROM ssh_profiles ORDER BY name"
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    let mut profiles = Vec::new();
    for row in rows {
        let profile = SSHProfile {
            base: crate::models::base::BaseModel {
                id: row.get("id"),
                created_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("created_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                updated_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("updated_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                device_id: row.get("device_id"),
                version: row.get::<i64, _>("version") as u64,
                sync_status: serde_json::from_str(&row.get::<String, _>("sync_status"))
                    .unwrap_or(crate::database::traits::SyncStatus::Synced),
            },
            name: row.get("name"),
            host: row.get("host"),
            port: row.get::<i32, _>("port") as u16,
            username: row.get("username"),
            group_id: row.get("group_id"),
            auth_method: serde_json::from_str(&row.get::<String, _>("auth_method"))
                .map_err(DatabaseError::SerializationError)?,
            auth_data: serde_json::from_str(&row.get::<String, _>("auth_data"))
                .map_err(DatabaseError::SerializationError)?,
            timeout: row.get::<Option<i32>, _>("timeout").map(|t| t as u32),
            keep_alive: row.get("keep_alive"),
            compression: row.get("compression"),
            proxy: row
                .get::<Option<String>, _>("proxy")
                .and_then(|s| serde_json::from_str(&s).ok()),
            jump_hosts: row
                .get::<Option<String>, _>("jump_hosts")
                .and_then(|s| serde_json::from_str(&s).ok()),
            color: row.get("color"),
            description: row.get("description"),
            command: row.get("command"),
            working_dir: row.get("working_dir"),
            env: serde_json::from_str(&row.get::<String, _>("env")).ok(),
        };
        profiles.push(profile);
    }

    Ok(profiles)
}

pub async fn update_ssh_profile(
    provider: &SQLiteProvider,
    model: &SSHProfile,
) -> DatabaseResult<()> {
    save_ssh_profile(provider, model).await
}

pub async fn delete_ssh_profile(provider: &SQLiteProvider, id: &str) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query("DELETE FROM ssh_profiles WHERE id = ?")
        .bind(id)
        .execute(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    drop(pool);
    provider.record_tombstone("ssh_profiles", id).await?;

    Ok(())
}

pub async fn save_ssh_group(provider: &SQLiteProvider, model: &SSHGroup) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query(
        r#"
        INSERT OR REPLACE INTO ssh_groups (
            id, name, description, color,
            created_at, updated_at, device_id, version, sync_status
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
    "#,
    )
    .bind(&model.base.id)
    .bind(&model.name)
    .bind(&model.description)
    .bind(&model.color)
    .bind(model.base.created_at)
    .bind(model.base.updated_at)
    .bind(&model.base.device_id)
    .bind(model.base.version as i64)
    .bind(serde_json::to_string(&model.base.sync_status).unwrap_or_default())
    .execute(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(())
}

pub async fn find_ssh_group_by_id(
    provider: &SQLiteProvider,
    id: &str,
) -> DatabaseResult<Option<SSHGroup>> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let row = sqlx::query(
        "SELECT id, name, description, color, created_at, updated_at, device_id, version, sync_status FROM ssh_groups WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    if let Some(row) = row {
        let group = SSHGroup {
            base: crate::models::base::BaseModel {
                id: row.get("id"),
                created_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("created_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                updated_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("updated_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                device_id: row.get("device_id"),
                version: row.get::<i64, _>("version") as u64,
                sync_status: serde_json::from_str(&row.get::<String, _>("sync_status"))
                    .unwrap_or(crate::database::traits::SyncStatus::Synced),
            },
            name: row.get("name"),
            description: row.get("description"),
            color: row.get("color"),
        };
        Ok(Some(group))
    } else {
        Ok(None)
    }
}

pub async fn find_all_ssh_groups(provider: &SQLiteProvider) -> DatabaseResult<Vec<SSHGroup>> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let rows = sqlx::query(
        "SELECT id, name, description, color, created_at, updated_at, device_id, version, sync_status FROM ssh_groups ORDER BY name"
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    let mut groups = Vec::new();
    for row in rows {
        let group = SSHGroup {
            base: crate::models::base::BaseModel {
                id: row.get("id"),
                created_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("created_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                updated_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("updated_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                device_id: row.get("device_id"),
                version: row.get::<i64, _>("version") as u64,
                sync_status: serde_json::from_str(&row.get::<String, _>("sync_status"))
                    .unwrap_or(crate::database::traits::SyncStatus::Synced),
            },
            name: row.get("name"),
            description: row.get("description"),
            color: row.get("color"),
        };
        groups.push(group);
    }

    Ok(groups)
}

pub async fn delete_ssh_group(provider: &SQLiteProvider, id: &str) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query("DELETE FROM ssh_groups WHERE id = ?")
        .bind(id)
        .execute(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    drop(pool);
    provider.record_tombstone("ssh_groups", id).await?;

    Ok(())
}

pub async fn save_ssh_key(provider: &SQLiteProvider, model: &SSHKey) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query(
        r#"
        INSERT OR REPLACE INTO ssh_keys (
            id, name, key_type, private_key, public_key, passphrase,
            fingerprint, description, last_used, created_at, updated_at,
            device_id, version, sync_status
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    "#,
    )
    .bind(&model.base.id)
    .bind(&model.name)
    .bind(serde_json::to_string(&model.key_type).unwrap())
    .bind(&model.private_key)
    .bind(&model.public_key)
    .bind(&model.passphrase)
    .bind(&model.fingerprint)
    .bind(&model.description)
    .bind(model.last_used.map(|dt| dt.to_rfc3339()))
    .bind(model.base.created_at.to_rfc3339())
    .bind(model.base.updated_at.to_rfc3339())
    .bind(&model.base.device_id)
    .bind(model.base.version as i64)
    .bind(serde_json::to_string(&model.base.sync_status).unwrap())
    .execute(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(())
}

pub async fn find_ssh_key_by_id(
    provider: &SQLiteProvider,
    id: &str,
) -> DatabaseResult<Option<SSHKey>> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let result = sqlx::query(
        "SELECT id, name, key_type, private_key, public_key, passphrase, fingerprint, description, last_used, created_at, updated_at, device_id, version, sync_status FROM ssh_keys WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    if let Some(row) = result {
        let key = SSHKey {
            base: crate::models::base::BaseModel {
                id: row.get("id"),
                created_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("created_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                updated_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("updated_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                device_id: row.get("device_id"),
                version: row.get::<i64, _>("version") as u64,
                sync_status: serde_json::from_str(&row.get::<String, _>("sync_status"))
                    .unwrap_or(crate::database::traits::SyncStatus::Synced),
            },
            name: row.get("name"),
            key_type: serde_json::from_str(&row.get::<String, _>("key_type"))
                .map_err(DatabaseError::SerializationError)?,
            private_key: row.get("private_key"),
            public_key: row.get("public_key"),
            passphrase: row.get("passphrase"),
            fingerprint: row.get("fingerprint"),
            description: row.get("description"),
            last_used: row
                .get::<Option<String>, _>("last_used")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc)),
        };
        Ok(Some(key))
    } else {
        Ok(None)
    }
}

pub async fn find_all_ssh_keys(provider: &SQLiteProvider) -> DatabaseResult<Vec<SSHKey>> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let rows = sqlx::query(
        "SELECT id, name, key_type, private_key, public_key, passphrase, fingerprint, description, last_used, created_at, updated_at, device_id, version, sync_status FROM ssh_keys ORDER BY name"
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    let mut keys = Vec::new();
    for row in rows {
        let key = SSHKey {
            base: crate::models::base::BaseModel {
                id: row.get("id"),
                created_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("created_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                updated_at: chrono::DateTime::parse_from_rfc3339(
                    &row.get::<String, _>("updated_at"),
                )
                .map_err(|e| DatabaseError::ParseError(format!("Parse error: {}", e)))?
                .with_timezone(&chrono::Utc),
                device_id: row.get("device_id"),
                version: row.get::<i64, _>("version") as u64,
                sync_status: serde_json::from_str(&row.get::<String, _>("sync_status"))
                    .unwrap_or(crate::database::traits::SyncStatus::Synced),
            },
            name: row.get("name"),
            key_type: serde_json::from_str(&row.get::<String, _>("key_type"))
                .map_err(DatabaseError::SerializationError)?,
            private_key: row.get("private_key"),
            public_key: row.get("public_key"),
            passphrase: row.get("passphrase"),
            fingerprint: row.get("fingerprint"),
            description: row.get("description"),
            last_used: row
                .get::<Option<String>, _>("last_used")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc)),
        };
        keys.push(key);
    }

    Ok(keys)
}

pub async fn delete_ssh_key(provider: &SQLiteProvider, id: &str) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query("DELETE FROM ssh_keys WHERE id = ?")
        .bind(id)
        .execute(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    drop(pool);
    provider.record_tombstone("ssh_keys", id).await?;

    Ok(())
}

pub async fn count_profiles_using_key(
    provider: &SQLiteProvider,
    key_id: &str,
) -> DatabaseResult<u32> {
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let count = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*) FROM ssh_profiles
        WHERE auth_data LIKE '%"keyId":"' || ? || '"%'
           OR auth_data LIKE '%"key_id":"' || ? || '"%'
    "#,
    )
    .bind(key_id)
    .bind(key_id)
    .fetch_one(&*pool)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(count as u32)
}

impl SQLiteProvider {
    /// Atomically reassign (or delete) all profiles of a group and then delete the group.
    /// target: Some(Some(id)) moves profiles to group id, Some(None) ungroups them, None deletes them.
    pub async fn delete_ssh_group_atomic(
        &self,
        group_id: &str,
        target: Option<Option<&str>>,
    ) -> DatabaseResult<()> {
        let pool_arc = self.get_pool()?;
        let pool = pool_arc.read().await;
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
        let now = chrono::Utc::now();

        match target {
            Some(new_group) => {
                sqlx::query("UPDATE ssh_profiles SET group_id = ?, updated_at = ? WHERE group_id = ?")
                    .bind(new_group)
                    .bind(now)
                    .bind(group_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
            }
            None => {
                sqlx::query(
                    "INSERT OR REPLACE INTO sync_tombstones (table_name, record_id, deleted_at) SELECT 'ssh_profiles', id, ? FROM ssh_profiles WHERE group_id = ?",
                )
                .bind(now)
                .bind(group_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
                sqlx::query("DELETE FROM ssh_profiles WHERE group_id = ?")
                    .bind(group_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
            }
        }
        sqlx::query(
            "INSERT OR REPLACE INTO sync_tombstones (table_name, record_id, deleted_at) VALUES ('ssh_groups', ?, ?)",
        )
        .bind(group_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        sqlx::query("DELETE FROM ssh_groups WHERE id = ?")
            .bind(group_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
        Ok(())
    }

    /// Atomically ungroup all saved commands in a group and delete the group.
    pub async fn delete_saved_command_group_atomic(&self, group_id: &str) -> DatabaseResult<()> {
        let pool_arc = self.get_pool()?;
        let pool = pool_arc.read().await;
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE saved_commands SET group_id = NULL, updated_at = ?, version = version + 1 WHERE group_id = ?",
        )
        .bind(&now)
        .bind(group_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        sqlx::query(
            "INSERT OR REPLACE INTO sync_tombstones (table_name, record_id, deleted_at) VALUES ('saved_command_groups', ?, ?)",
        )
        .bind(group_id)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        sqlx::query("DELETE FROM saved_command_groups WHERE id = ?")
            .bind(group_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        tx.commit()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
        Ok(())
    }
}
