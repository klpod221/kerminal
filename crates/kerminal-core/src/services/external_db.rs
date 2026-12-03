// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::database::encryption::ExternalDbEncryptor;
use crate::database::providers::{MongoDBProvider, MySQLProvider, PostgreSQLProvider};
use crate::database::service::DatabaseService;
use crate::database::traits_sync::SyncTarget;
use crate::events::CoreEventEmitter;
use crate::models::sync::external_db::{
    AddExternalDatabaseRequest, DatabaseType, ExternalDatabaseConfig, ExternalDatabaseWithDetails,
    TestConnectionRequest, UpdateExternalDatabaseRequest,
};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Framework-agnostic service for managing external sync database configurations.
pub struct ExternalDbService {
    database_service: Arc<Mutex<DatabaseService>>,
}

impl ExternalDbService {
    pub fn new(database_service: Arc<Mutex<DatabaseService>>) -> Self {
        Self { database_service }
    }

    pub async fn add_external_database(
        &self,
        request: AddExternalDatabaseRequest,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<ExternalDatabaseConfig, String> {
        let database_service = self.database_service.lock().await;
        let device_id = database_service.get_device_id().to_string();

        let master_password_manager = database_service.get_master_password_manager_arc();
        let encryptor = ExternalDbEncryptor::new(master_password_manager);

        let encrypted_connection_details = encryptor
            .encrypt_connection_details(&request.connection_details)
            .await
            .map_err(|e| format!("Failed to encrypt connection details: {}", e))?;

        let config = ExternalDatabaseConfig::new(
            device_id,
            request.name,
            request.db_type,
            encrypted_connection_details,
        );

        database_service
            .save_external_database(&config)
            .await
            .map_err(|e| format!("Failed to save external database: {}", e))?;

        if let Some(em) = emitter {
            em.emit_event(crate::events::CoreEvent::SyncDatabaseChanged {
                action: "created",
                id: config.base.id.clone(),
            });
        }
        Ok(config)
    }

    pub async fn get_external_databases(&self) -> Result<Vec<ExternalDatabaseConfig>, String> {
        let database_service = self.database_service.lock().await;
        database_service
            .find_all_external_databases()
            .await
            .map_err(|e| format!("Failed to retrieve external databases: {}", e))
    }

    pub async fn get_external_database_with_details(
        &self,
        id: &str,
    ) -> Result<ExternalDatabaseWithDetails, String> {
        let database_service = self.database_service.lock().await;
        let config = database_service
            .find_external_database_by_id(id)
            .await
            .map_err(|e| format!("Failed to get external database: {}", e))?
            .ok_or_else(|| "External database not found".to_string())?;

        let master_password_manager = database_service.get_master_password_manager_arc();
        let encryptor = ExternalDbEncryptor::new(master_password_manager);

        let connection_details = encryptor
            .decrypt_connection_details(&config.connection_details_encrypted)
            .await
            .map_err(|e| format!("Failed to decrypt connection details: {}", e))?;

        Ok(ExternalDatabaseWithDetails {
            config,
            connection_details,
        })
    }

    pub async fn update_external_database(
        &self,
        request: UpdateExternalDatabaseRequest,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<ExternalDatabaseConfig, String> {
        let database_service = self.database_service.lock().await;
        let mut config = database_service
            .find_external_database_by_id(&request.id)
            .await
            .map_err(|e| format!("Failed to find external database: {}", e))?
            .ok_or_else(|| "External database not found".to_string())?;

        if let Some(name) = request.name {
            config.name = name;
        }

        if let Some(connection_details) = request.connection_details {
            let master_password_manager = database_service.get_master_password_manager_arc();
            let encryptor = ExternalDbEncryptor::new(master_password_manager);

            let encrypted = encryptor
                .encrypt_connection_details(&connection_details)
                .await
                .map_err(|e| format!("Failed to encrypt connection details: {}", e))?;
            config.connection_details_encrypted = encrypted;
        }

        config.base.touch();

        database_service
            .save_external_database(&config)
            .await
            .map_err(|e| format!("Failed to update external database: {}", e))?;

        if let Some(em) = emitter {
            em.emit_event(crate::events::CoreEvent::SyncDatabaseChanged {
                action: "updated",
                id: config.base.id.clone(),
            });
        }
        Ok(config)
    }

    pub async fn delete_external_database(
        &self,
        id: &str,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<(), String> {
        let database_service = self.database_service.lock().await;
        database_service
            .delete_external_database(id)
            .await
            .map_err(|e| format!("Failed to delete external database: {}", e))?;

        if let Some(em) = emitter {
            em.emit_event(crate::events::CoreEvent::SyncDatabaseChanged {
                action: "deleted",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub async fn test_external_database_connection(
        &self,
        request: TestConnectionRequest,
    ) -> Result<bool, String> {
        let database_service = self.database_service.lock().await;

        let connection_details = if let (true, Some(db_id)) = (
            request.connection_details.password.is_empty(),
            request.database_id.as_deref(),
        ) {
            let config = database_service
                .find_external_database_by_id(db_id)
                .await
                .map_err(|e| format!("Failed to get existing database: {}", e))?
                .ok_or_else(|| format!("Database not found: {}", db_id))?;

            let master_password_manager = database_service.get_master_password_manager_arc();
            let encryptor = ExternalDbEncryptor::new(master_password_manager);

            encryptor
                .decrypt_connection_details(&config.connection_details_encrypted)
                .await
                .map_err(|e| format!("Failed to decrypt existing connection details: {}", e))?
        } else {
            request.connection_details
        };

        let connection_string = connection_details.to_connection_string(&request.db_type);

        match request.db_type {
            DatabaseType::MySQL => {
                let mut provider = MySQLProvider::new(connection_string);
                provider
                    .connect()
                    .await
                    .map_err(|e| format!("MySQL connection failed: {}", e))?;
                provider
                    .test_connection()
                    .await
                    .map_err(|e| format!("MySQL test failed: {}", e))?;
            }
            DatabaseType::PostgreSQL => {
                let mut provider = PostgreSQLProvider::new(connection_string);
                provider
                    .connect()
                    .await
                    .map_err(|e| format!("PostgreSQL connection failed: {}", e))?;
                provider
                    .test_connection()
                    .await
                    .map_err(|e| format!("PostgreSQL test failed: {}", e))?;
            }
            DatabaseType::MongoDB => {
                let database_name = connection_details.database_name.clone();
                let mut provider = MongoDBProvider::new(connection_string, database_name);
                provider
                    .connect()
                    .await
                    .map_err(|e| format!("MongoDB connection failed: {}", e))?;
                provider
                    .test_connection()
                    .await
                    .map_err(|e| format!("MongoDB test failed: {}", e))?;
            }
        }

        Ok(true)
    }
}
