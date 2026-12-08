// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::models::base::BaseModel;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DatabaseType {
    #[serde(rename = "mysql")]
    MySQL,
    #[serde(rename = "postgresql")]
    PostgreSQL,
    #[serde(rename = "mongodb")]
    MongoDB,
}

impl std::fmt::Display for DatabaseType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DatabaseType::MySQL => write!(f, "mysql"),
            DatabaseType::PostgreSQL => write!(f, "postgresql"),
            DatabaseType::MongoDB => write!(f, "mongodb"),
        }
    }
}

impl std::str::FromStr for DatabaseType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "mysql" => Ok(DatabaseType::MySQL),
            "postgresql" | "postgres" => Ok(DatabaseType::PostgreSQL),
            "mongodb" | "mongo" => Ok(DatabaseType::MongoDB),
            _ => Err(format!("Unknown database type: {}", s)),
        }
    }
}

/// Connection details for external database
/// Note: Password should be encrypted before storage
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDetails {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database_name: String,
    #[serde(default)]
    pub ssl_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssl_cert: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<String>,
}

impl std::fmt::Debug for ConnectionDetails {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionDetails")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &"***REDACTED***")
            .field("database_name", &self.database_name)
            .field("ssl_enabled", &self.ssl_enabled)
            .field("ssl_cert", &self.ssl_cert.as_ref().map(|_| "<set>"))
            .field("protocol", &self.protocol)
            .field("options", &self.options)
            .finish()
    }
}

fn encode_userinfo(s: &str) -> String {
    use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

impl ConnectionDetails {
    /// Build connection string for the database type
    pub fn to_connection_string(&self, db_type: &DatabaseType) -> String {
        let protocol = self
            .protocol
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(match db_type {
                DatabaseType::MySQL => "mysql",
                DatabaseType::PostgreSQL => "postgresql",
                DatabaseType::MongoDB => "mongodb",
            });

        let host = self.host.trim();
        let database_name = self.database_name.trim();
        let user = encode_userinfo(&self.username);
        let pass = encode_userinfo(&self.password);

        // Build base URL with or without port
        let base_url = if self.port == 0 || protocol.contains("+srv") {
            format!("{}://{}:{}@{}/{}", protocol, user, pass, host, database_name)
        } else {
            format!(
                "{}://{}:{}@{}:{}/{}",
                protocol, user, pass, host, self.port, database_name
            )
        };

        let mut params: Vec<String> = Vec::new();
        if self.ssl_enabled {
            match db_type {
                DatabaseType::MySQL => params.push("ssl-mode=required".to_string()),
                DatabaseType::PostgreSQL => params.push("sslmode=require".to_string()),
                DatabaseType::MongoDB => params.push("tls=true".to_string()),
            }
            if let Some(cert) = self.ssl_cert.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                let encoded = encode_userinfo(cert);
                match db_type {
                    DatabaseType::MySQL => params.push(format!("ssl-ca={encoded}")),
                    DatabaseType::PostgreSQL => params.push(format!("sslrootcert={encoded}")),
                    DatabaseType::MongoDB => params.push(format!("tlsCAFile={encoded}")),
                }
            }
        }
        if let Some(options) = &self.options {
            let trimmed = options.trim().trim_start_matches('?');
            if !trimmed.is_empty() {
                params.push(trimmed.to_string());
            }
        }

        if params.is_empty() {
            base_url
        } else {
            format!("{}?{}", base_url, params.join("&"))
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ConflictResolutionStrategy {
    LastWriteWins,
    FirstWriteWins,
    Manual,
    LocalWins,
    RemoteWins,
}

impl std::fmt::Display for ConflictResolutionStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConflictResolutionStrategy::LastWriteWins => write!(f, "LastWriteWins"),
            ConflictResolutionStrategy::FirstWriteWins => write!(f, "FirstWriteWins"),
            ConflictResolutionStrategy::Manual => write!(f, "Manual"),
            ConflictResolutionStrategy::LocalWins => write!(f, "LocalWins"),
            ConflictResolutionStrategy::RemoteWins => write!(f, "RemoteWins"),
        }
    }
}

impl std::str::FromStr for ConflictResolutionStrategy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "LastWriteWins" => Ok(ConflictResolutionStrategy::LastWriteWins),
            "FirstWriteWins" => Ok(ConflictResolutionStrategy::FirstWriteWins),
            "Manual" => Ok(ConflictResolutionStrategy::Manual),
            "LocalWins" => Ok(ConflictResolutionStrategy::LocalWins),
            "RemoteWins" => Ok(ConflictResolutionStrategy::RemoteWins),
            "lastWriteWins" => Ok(ConflictResolutionStrategy::LastWriteWins),
            "firstWriteWins" => Ok(ConflictResolutionStrategy::FirstWriteWins),
            "manual" => Ok(ConflictResolutionStrategy::Manual),
            "localWins" => Ok(ConflictResolutionStrategy::LocalWins),
            "remoteWins" => Ok(ConflictResolutionStrategy::RemoteWins),
            _ => Err(format!("Unknown conflict resolution strategy: {}", s)),
        }
    }
}

/// External database configuration
/// Stores connection information only (not sync settings)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalDatabaseConfig {
    #[serde(flatten)]
    pub base: BaseModel,

    /// Display name for this database
    pub name: String,

    /// Database type
    pub db_type: DatabaseType,

    /// Encrypted connection details (ConnectionDetails serialized + encrypted)
    pub connection_details_encrypted: String,

    /// Whether this database connection is currently active
    #[serde(default)]
    pub is_active: bool,
}

impl ExternalDatabaseConfig {
    /// Create new external database configuration
    pub fn new(
        device_id: String,
        name: String,
        db_type: DatabaseType,
        connection_details_encrypted: String,
    ) -> Self {
        Self {
            base: BaseModel::new(device_id),
            name,
            db_type,
            connection_details_encrypted,
            is_active: false, // Default to inactive
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddExternalDatabaseRequest {
    pub name: String,
    pub db_type: DatabaseType,
    pub connection_details: ConnectionDetails,
    pub auto_sync: bool,
    pub sync_interval_minutes: u64,
    pub conflict_resolution_strategy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateExternalDatabaseRequest {
    pub id: String,
    pub name: Option<String>,
    pub connection_details: Option<ConnectionDetails>,
    pub auto_sync: Option<bool>,
    pub sync_interval_minutes: Option<u64>,
    pub conflict_resolution_strategy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionRequest {
    pub db_type: DatabaseType,
    pub connection_details: ConnectionDetails,
    pub database_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalDatabaseWithDetails {
    pub config: ExternalDatabaseConfig,
    pub connection_details: ConnectionDetails,
}
