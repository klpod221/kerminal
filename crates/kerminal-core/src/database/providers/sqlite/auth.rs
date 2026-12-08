// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use sqlx::{Row, SqliteExecutor};

use crate::{
    database::{
        encryption::device_keys::{MasterPasswordEntry, LEGACY_PBKDF2_ITERATIONS},
        error::{DatabaseError, DatabaseResult},
    },
    models::auth::Device,
};

use super::SQLiteProvider;

fn map_device_row(row: &sqlx::sqlite::SqliteRow) -> DatabaseResult<Device> {
    let device_id: String = row
        .try_get("device_id")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let device_name: String = row
        .try_get("device_name")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let device_type_str: String = row
        .try_get("device_type")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let os_type: String = row
        .try_get("os_name")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let os_version: String = row
        .try_get("os_version")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let created_at_str: String = row
        .try_get("created_at")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let last_seen_str: String = row
        .try_get("last_seen_at")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
    let is_current: bool = row
        .try_get("is_current")
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(Device {
        device_id,
        device_name,
        device_type: serde_json::from_str(&device_type_str)
            .unwrap_or(crate::models::auth::DeviceType::Unknown),
        os_info: crate::models::auth::OsInfo {
            os_type,
            os_version,
            arch: String::new(),
            hostname: String::new(),
        },
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?
            .with_timezone(&chrono::Utc),
        last_seen: chrono::DateTime::parse_from_rfc3339(&last_seen_str)
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?
            .with_timezone(&chrono::Utc),
        is_current,
    })
}

pub(super) async fn save_master_password_entry_exec<'e, E>(
    executor: E,
    entry: &MasterPasswordEntry,
) -> DatabaseResult<()>
where
    E: SqliteExecutor<'e>,
{
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO master_passwords (
            device_id, password_salt, verification_hash, kdf_iterations, auto_unlock,
            auto_lock_timeout, created_at, last_verified_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
    "#,
    )
    .bind(&entry.device_id)
    .bind(entry.password_salt.to_vec())
    .bind(&entry.verification_hash)
    .bind(entry.kdf_iterations as i64)
    .bind(entry.auto_unlock)
    .bind(entry.auto_lock_timeout.map(|t| t as i64))
    .bind(entry.created_at)
    .bind(entry.last_verified_at)
    .execute(executor)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(())
}

pub async fn save_master_password_entry(
    provider: &SQLiteProvider,
    entry: &MasterPasswordEntry,
) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;
    save_master_password_entry_exec(&*pool, entry).await
}

pub async fn get_master_password_entry(
    provider: &SQLiteProvider,
    device_id: &str,
) -> DatabaseResult<Option<MasterPasswordEntry>> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    let row = sqlx::query("SELECT * FROM master_passwords WHERE device_id = ?")
        .bind(device_id)
        .fetch_optional(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    if let Some(row) = row {
        let salt_bytes: Vec<u8> = row
            .try_get("password_salt")
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        if salt_bytes.len() != 32 {
            return Err(DatabaseError::ParseError(format!(
                "Invalid password_salt length: expected 32 bytes, got {}",
                salt_bytes.len()
            )));
        }
        let mut salt_array = [0u8; 32];
        salt_array.copy_from_slice(&salt_bytes);

        let kdf_iterations = row
            .try_get::<Option<i64>, _>("kdf_iterations")
            .ok()
            .flatten()
            .filter(|&v| v > 0)
            .map(|v| v as u32)
            .unwrap_or(LEGACY_PBKDF2_ITERATIONS);

        let entry = MasterPasswordEntry {
            device_id: row
                .try_get("device_id")
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?,
            password_salt: salt_array,
            verification_hash: row
                .try_get("verification_hash")
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?,
            kdf_iterations,
            auto_unlock: row
                .try_get("auto_unlock")
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?,
            auto_lock_timeout: row
                .try_get::<Option<i64>, _>("auto_lock_timeout")
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?
                .map(|t| t as u32),
            created_at: row
                .try_get("created_at")
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?,
            last_verified_at: row
                .try_get("last_verified_at")
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?,
        };
        Ok(Some(entry))
    } else {
        Ok(None)
    }
}

pub async fn delete_master_password_entry(
    provider: &SQLiteProvider,
    device_id: &str,
) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    sqlx::query("DELETE FROM master_passwords WHERE device_id = ?")
        .bind(device_id)
        .execute(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(())
}

pub async fn get_current_device(provider: &SQLiteProvider) -> DatabaseResult<Option<Device>> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    let row = sqlx::query("SELECT * FROM devices WHERE is_current = true LIMIT 1")
        .fetch_optional(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    row.as_ref().map(map_device_row).transpose()
}

pub(super) async fn save_device_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    device: &Device,
) -> DatabaseResult<()> {
    sqlx::query("UPDATE devices SET is_current = false")
        .execute(&mut **tx)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    let device_type_json = serde_json::to_string(&device.device_type)?;
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO devices (
            device_id, device_name, device_type, os_name, os_version,
            created_at, last_seen_at, is_current
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&device.device_id)
    .bind(&device.device_name)
    .bind(device_type_json)
    .bind(&device.os_info.os_type)
    .bind(&device.os_info.os_version)
    .bind(device.created_at.to_rfc3339())
    .bind(device.last_seen.to_rfc3339())
    .bind(device.is_current)
    .execute(&mut **tx)
    .await
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    Ok(())
}

pub async fn save_device(provider: &SQLiteProvider, device: &Device) -> DatabaseResult<()> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
    save_device_in_tx(&mut tx, device).await?;
    tx.commit()
        .await
        .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;

    Ok(())
}

pub async fn get_all_devices(provider: &SQLiteProvider) -> DatabaseResult<Vec<Device>> {
    let pool_arc = provider.get_pool()?;
    let pool = pool_arc.read().await;

    let rows = sqlx::query("SELECT * FROM devices ORDER BY last_seen_at DESC")
        .fetch_all(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    rows.iter().map(map_device_row).collect()
}

impl SQLiteProvider {
    /// Atomically persist a new master password entry together with all re-encrypted secrets.
    pub async fn apply_master_password_change(
        &self,
        entry: &MasterPasswordEntry,
        device: &Device,
        profiles: &[crate::models::ssh::SSHProfile],
        keys: &[crate::models::ssh::SSHKey],
        external_dbs: &[(String, String)],
    ) -> DatabaseResult<()> {
        let pool_arc = self.get_pool()?;
        let pool = pool_arc.read().await;
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;

        save_master_password_entry_exec(&mut *tx, entry).await?;
        save_device_in_tx(&mut tx, device).await?;

        for p in profiles {
            sqlx::query("UPDATE ssh_profiles SET auth_data = ?, updated_at = ? WHERE id = ?")
                .bind(serde_json::to_string(&p.auth_data)?)
                .bind(p.base.updated_at)
                .bind(&p.base.id)
                .execute(&mut *tx)
                .await
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        }
        for k in keys {
            sqlx::query(
                "UPDATE ssh_keys SET private_key = ?, passphrase = ?, updated_at = ? WHERE id = ?",
            )
            .bind(&k.private_key)
            .bind(&k.passphrase)
            .bind(k.base.updated_at.to_rfc3339())
            .bind(&k.base.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        }
        for (id, enc) in external_dbs {
            sqlx::query(
                "UPDATE external_databases SET connection_details_encrypted = ?, updated_at = ? WHERE id = ?",
            )
            .bind(enc)
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
        Ok(())
    }

    /// Delete every encrypted artifact and SSH data atomically (used by master password reset).
    pub async fn reset_encrypted_data(
        &self,
        device_id: &str,
        device: &Device,
    ) -> DatabaseResult<()> {
        let pool_arc = self.get_pool()?;
        let pool = pool_arc.read().await;
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;

        sqlx::query("DELETE FROM master_passwords WHERE device_id = ?")
            .bind(device_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        for table in [
            "ssh_tunnels",
            "ssh_profiles",
            "ssh_groups",
            "ssh_keys",
            "external_databases",
        ] {
            sqlx::query(&format!("DELETE FROM {table}"))
                .execute(&mut *tx)
                .await
                .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        }
        save_device_in_tx(&mut tx, device).await?;

        tx.commit()
            .await
            .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;
        Ok(())
    }

    pub async fn save_master_password_entry(
        &self,
        entry: &MasterPasswordEntry,
    ) -> DatabaseResult<()> {
        save_master_password_entry(self, entry).await
    }

    pub async fn get_master_password_entry(
        &self,
        device_id: &str,
    ) -> DatabaseResult<Option<MasterPasswordEntry>> {
        get_master_password_entry(self, device_id).await
    }

    pub async fn delete_master_password_entry(&self, device_id: &str) -> DatabaseResult<()> {
        delete_master_password_entry(self, device_id).await
    }

    pub async fn get_current_device(&self) -> DatabaseResult<Option<Device>> {
        get_current_device(self).await
    }

    pub async fn save_device(&self, device: &Device) -> DatabaseResult<()> {
        save_device(self, device).await
    }

    pub async fn get_all_devices(&self) -> DatabaseResult<Vec<Device>> {
        get_all_devices(self).await
    }
}
