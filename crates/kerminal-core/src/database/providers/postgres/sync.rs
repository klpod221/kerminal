// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::Value;
use sqlx::Row;
use std::collections::HashMap;

use crate::database::error::{DatabaseError, DatabaseResult};
use crate::database::providers::sql_sync_common::{
    normalize_datetime_value, to_camel_case, to_snake_case, validate_column_name,
    validate_table_name,
};

use super::PostgreSQLProvider;

/// Push records to PostgreSQL database using upsert (INSERT ... ON CONFLICT DO UPDATE) in a transaction.
pub async fn push_records(
    provider: &PostgreSQLProvider,
    table: &str,
    records: Vec<Value>,
) -> DatabaseResult<usize> {
    validate_table_name(table)?;
    if records.is_empty() {
        return Ok(0);
    }

    let pool = provider.get_pool()?;
    let pool = pool.read().await;
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;

    let mut count = 0;

    for record in records {
        let obj = record
            .as_object()
            .ok_or_else(|| DatabaseError::QueryFailed("Expected JSON object".to_string()))?;

        let mut column_mapping: Vec<(String, String)> = Vec::with_capacity(obj.len());
        for k in obj.keys() {
            let db_col = to_snake_case(k);
            validate_column_name(table, &db_col)?;
            column_mapping.push((k.to_string(), db_col));
        }

        let db_columns: Vec<String> = column_mapping
            .iter()
            .map(|(_, db_col)| format!("\"{}\"", db_col))
            .collect();
        let placeholders: Vec<String> = (0..db_columns.len())
            .map(|i| format!("${}", i + 1))
            .collect();
        let updates: Vec<String> = column_mapping
            .iter()
            .filter(|(_, db_col)| db_col.as_str() != "id")
            .map(|(_, db_col)| format!("\"{}\" = EXCLUDED.\"{}\"", db_col, db_col))
            .collect();

        let sql = format!(
            "INSERT INTO \"{}\" ({}) VALUES ({}) ON CONFLICT (id) DO UPDATE SET {}",
            table,
            db_columns.join(", "),
            placeholders.join(", "),
            updates.join(", ")
        );

        let mut query = sqlx::query(&sql);
        for (json_key, _) in &column_mapping {
            let value = &obj[json_key];
            let converted_value = normalize_datetime_value(value);
            query = bind_value(query, &converted_value);
        }

        query
            .execute(&mut *tx)
            .await
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

        count += 1;
    }

    tx.commit()
        .await
        .map_err(|e| DatabaseError::TransactionFailed(e.to_string()))?;

    Ok(count)
}

/// Pull records from PostgreSQL database modified since timestamp
pub async fn pull_records(
    provider: &PostgreSQLProvider,
    table: &str,
    since: Option<DateTime<Utc>>,
) -> DatabaseResult<Vec<Value>> {
    validate_table_name(table)?;
    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let sql = if since.is_some() {
        format!(
            "SELECT * FROM \"{}\" WHERE updated_at > $1 ORDER BY updated_at ASC",
            table
        )
    } else {
        format!("SELECT * FROM \"{}\" ORDER BY updated_at ASC", table)
    };

    let rows = if let Some(since_time) = since {
        sqlx::query(&sql)
            .bind(since_time.to_rfc3339_opts(SecondsFormat::Secs, true))
            .fetch_all(&*pool)
            .await
    } else {
        sqlx::query(&sql).fetch_all(&*pool).await
    }
    .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    let mut records = Vec::new();
    for row in rows {
        let record = row_to_json(&row)?;
        records.push(record);
    }

    Ok(records)
}

/// Get record versions for conflict detection
pub async fn get_record_versions(
    provider: &PostgreSQLProvider,
    table: &str,
    ids: Vec<String>,
) -> DatabaseResult<HashMap<String, u64>> {
    validate_table_name(table)?;
    if ids.is_empty() {
        return Ok(HashMap::new());
    }

    let pool = provider.get_pool()?;
    let pool = pool.read().await;

    let placeholders: Vec<String> = (0..ids.len()).map(|i| format!("${}", i + 1)).collect();
    let sql = format!(
        "SELECT id, version FROM {} WHERE id IN ({})",
        table,
        placeholders.join(", ")
    );

    let mut query = sqlx::query(&sql);
    for id in ids {
        query = query.bind(id);
    }

    let rows = query
        .fetch_all(&*pool)
        .await
        .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;

    let mut versions = HashMap::new();
    for row in rows {
        let id: String = row
            .try_get("id")
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        let version: i64 = row
            .try_get("version")
            .map_err(|e| DatabaseError::QueryFailed(e.to_string()))?;
        versions.insert(id, version as u64);
    }

    Ok(versions)
}

/// Helper function to bind JSON value to SQLx query
fn bind_value<'q>(
    query: sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>,
    value: &Value,
) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
    match value {
        Value::Null => query.bind(Option::<String>::None),
        Value::Bool(b) => query.bind(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                query.bind(i)
            } else if let Some(u) = n.as_u64() {
                query.bind(u as i64)
            } else if let Some(f) = n.as_f64() {
                query.bind(f)
            } else {
                query.bind(n.to_string())
            }
        }
        Value::String(s) => query.bind(s.clone()),
        Value::Array(_) | Value::Object(_) => query.bind(value.to_string()),
    }
}

/// Convert PostgreSQL row to JSON object
fn row_to_json(row: &sqlx::postgres::PgRow) -> DatabaseResult<Value> {
    use sqlx::Column;

    let mut obj = serde_json::Map::new();

    for (idx, col) in row.columns().iter().enumerate() {
        let col_name = col.name().to_string();
        let camel_key = to_camel_case(&col_name);

        let val = if let Ok(Some(b)) = row.try_get::<Option<bool>, _>(idx) {
            Value::Bool(b)
        } else if let Ok(Some(i)) = row.try_get::<Option<i64>, _>(idx) {
            Value::Number(serde_json::Number::from(i))
        } else if let Ok(Some(i)) = row.try_get::<Option<i32>, _>(idx) {
            Value::Number(serde_json::Number::from(i))
        } else if let Ok(Some(f)) = row.try_get::<Option<f64>, _>(idx) {
            serde_json::Number::from_f64(f)
                .map(Value::Number)
                .unwrap_or(Value::Null)
        } else if let Ok(Some(s)) = row.try_get::<Option<String>, _>(idx) {
            if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')) {
                serde_json::from_str(&s).unwrap_or(Value::String(s))
            } else {
                Value::String(s)
            }
        } else {
            Value::Null
        };

        obj.insert(camel_key, val.clone());
        if !obj.contains_key(&col_name) {
            obj.insert(col_name, val);
        }
    }

    Ok(Value::Object(obj))
}
