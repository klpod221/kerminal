// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::SecondsFormat;
use serde_json::Value;

use crate::database::error::{DatabaseError, DatabaseResult};

pub const ALLOWED_TABLES: &[&str] = &[
    "ssh_profiles",
    "ssh_groups",
    "ssh_keys",
    "ssh_tunnels",
    "saved_commands",
    "saved_command_groups",
];

pub fn validate_table_name(table: &str) -> DatabaseResult<()> {
    if ALLOWED_TABLES.contains(&table) {
        Ok(())
    } else {
        Err(DatabaseError::ValidationError(format!(
            "Invalid table name: {}",
            table
        )))
    }
}

pub fn allowed_columns_for_table(table: &str) -> DatabaseResult<&'static [&'static str]> {
    match table {
        "ssh_profiles" => Ok(&[
            "id",
            "name",
            "host",
            "port",
            "username",
            "group_id",
            "auth_method",
            "auth_data",
            "jump_hosts",
            "description",
            "color",
            "timeout",
            "keep_alive",
            "compression",
            "proxy",
            "command",
            "working_dir",
            "env",
            "created_at",
            "updated_at",
            "device_id",
            "version",
            "sync_status",
        ]),
        "ssh_groups" => Ok(&[
            "id",
            "name",
            "description",
            "color",
            "created_at",
            "updated_at",
            "device_id",
            "version",
            "sync_status",
        ]),
        "ssh_keys" => Ok(&[
            "id",
            "name",
            "key_type",
            "private_key",
            "public_key",
            "passphrase",
            "fingerprint",
            "description",
            "last_used",
            "created_at",
            "updated_at",
            "device_id",
            "version",
            "sync_status",
        ]),
        "ssh_tunnels" => Ok(&[
            "id",
            "name",
            "description",
            "profile_id",
            "tunnel_type",
            "local_host",
            "local_port",
            "remote_host",
            "remote_port",
            "auto_start",
            "created_at",
            "updated_at",
            "device_id",
            "version",
            "sync_status",
        ]),
        "saved_commands" => Ok(&[
            "id",
            "name",
            "description",
            "command",
            "group_id",
            "tags",
            "is_favorite",
            "usage_count",
            "last_used_at",
            "created_at",
            "updated_at",
            "device_id",
            "version",
            "sync_status",
        ]),
        "saved_command_groups" => Ok(&[
            "id",
            "name",
            "description",
            "color",
            "icon",
            "created_at",
            "updated_at",
            "device_id",
            "version",
            "sync_status",
        ]),
        _ => Err(DatabaseError::ValidationError(format!(
            "Invalid table name: {}",
            table
        ))),
    }
}

/// Validates that a derived snake_case column name is in the strict per-table allowlist.
pub fn validate_column_name(table: &str, db_col: &str) -> DatabaseResult<()> {
    let allowed = allowed_columns_for_table(table)?;
    if allowed.contains(&db_col) {
        Ok(())
    } else {
        Err(DatabaseError::ValidationError(format!(
            "Invalid column '{}' for table '{}'",
            db_col, table
        )))
    }
}

/// Convert camelCase to snake_case for SQL/MongoDB column names.
pub fn to_snake_case(s: &str) -> String {
    let mut result = String::with_capacity(s.len() + 4);
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                result.push('_');
            }
            for lc in ch.to_lowercase() {
                result.push(lc);
            }
        } else {
            result.push(ch);
        }
    }
    result
}

/// Convert snake_case to camelCase.
pub fn to_camel_case(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut capitalize_next = false;
    for ch in s.chars() {
        if ch == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            for c in ch.to_uppercase() {
                result.push(c);
            }
            capitalize_next = false;
        } else {
            result.push(ch);
        }
    }
    result
}

/// Normalize ISO 8601 / RFC3339 timestamps to canonical UTC RFC3339 (`YYYY-MM-DDTHH:MM:SSZ`)
/// so lexicographical `>` comparisons against `since_time.to_rfc3339_opts(SecondsFormat::Secs, true)`
/// work accurately on same-day updates and deserialize cleanly via `DateTime<Utc>`.
pub fn normalize_datetime_value(value: &Value) -> Value {
    if let Some(s) = value.as_str() {
        if s.contains('T') && (s.ends_with('Z') || s.contains('+') || s.contains('-')) {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
                return Value::String(
                    dt.with_timezone(&chrono::Utc)
                        .to_rfc3339_opts(SecondsFormat::Secs, true),
                );
            }
        }
    }
    value.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_sql_injection_column_names() {
        assert!(validate_column_name("ssh_profiles", "name").is_ok());
        assert!(validate_column_name("ssh_profiles", "name) VALUES (1); --").is_err());
        assert!(validate_column_name("ssh_profiles", "evil_col").is_err());
    }

    #[test]
    fn normalizes_timestamps_for_same_day_rfc3339_comparison() {
        let pushed = normalize_datetime_value(&Value::String(
            "2026-05-01T15:30:00+00:00".to_string(),
        ));
        let since = chrono::DateTime::parse_from_rfc3339("2026-05-01T10:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(SecondsFormat::Secs, true);
        assert!(pushed.as_str().unwrap() > since.as_str());
    }
}
