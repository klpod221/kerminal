// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::core::auth_session_manager::AuthSessionManager;
use crate::database::{DatabaseService, DatabaseServiceConfig};
use crate::events::CoreEventEmitter;
use crate::services::{
    auth::AuthService,
    docker::DockerService,
    external_db::ExternalDbService,
    history::HistoryManager,
    recording::RecordingService,
    saved_command::SavedCommandService,
    settings::SettingsStore,
    sftp::{sync::SyncService as SFTPSyncService, transfer::TransferManager, SFTPService},
    ssh::{SSHConnectionPool, SSHKeyService, SSHService},
    sync::SyncService,
    terminal::TerminalManager,
    tunnel::TunnelService,
};
use crate::utils::system::get_app_data_dir;

use std::sync::Arc;
use tokio::sync::Mutex;

pub struct AppState {
    pub database_service: Arc<Mutex<DatabaseService>>,
    pub auth_service: AuthService,
    pub ssh_service: Arc<SSHService>,
    pub ssh_key_service: Arc<Mutex<SSHKeyService>>,
    pub ssh_connection_pool: Arc<SSHConnectionPool>,
    pub tunnel_service: TunnelService,
    pub saved_command_service: SavedCommandService,
    pub sync_service: Arc<SyncService>,
    pub terminal_manager: Arc<TerminalManager>,
    pub auth_session_manager: Arc<Mutex<AuthSessionManager>>,
    pub sftp_service: Arc<SFTPService>,
    pub sftp_transfer_manager: Arc<TransferManager>,
    pub sftp_sync_service: Arc<SFTPSyncService>,
    pub history_manager: HistoryManager,
    pub recording_service: Arc<RecordingService>,
    pub docker_service: Arc<DockerService>,
    pub external_db_service: Arc<ExternalDbService>,
    pub settings_store: Arc<SettingsStore>,
}

impl AppState {
    /// Create new app state with initialized database service
    pub async fn new() -> Result<Self, String> {
        Self::new_with_config(DatabaseServiceConfig::default()).await
    }

    /// Create new app state with specific database config
    pub async fn new_with_config(config: DatabaseServiceConfig) -> Result<Self, String> {
        let database_service = DatabaseService::new(config)
            .await
            .map_err(|e| format!("Failed to initialize database service: {}", e))?;

        let database_service_arc = Arc::new(Mutex::new(database_service));

        let auth_service = AuthService::new(database_service_arc.clone());
        let ssh_key_service =
            Arc::new(Mutex::new(SSHKeyService::new(database_service_arc.clone())));
        let ssh_service = SSHService::new(database_service_arc.clone());
        let ssh_service_arc = Arc::new(ssh_service);
        let tunnel_service = TunnelService::new_with_auto_start(database_service_arc.clone()).await;
        let saved_command_service = SavedCommandService::new(database_service_arc.clone());

        let sync_service = Arc::new(SyncService::new(database_service_arc.clone()));
        sync_service
            .initialize()
            .await
            .map_err(|e| format!("Failed to initialize sync service: {}", e))?;

        let terminal_manager = TerminalManager::new_with_ssh_key_service(
            database_service_arc.clone(),
            ssh_key_service.clone(),
        );

        let auth_session_manager = Arc::new(Mutex::new(AuthSessionManager::new(
            database_service_arc.clone(),
        )));

        let ssh_connection_pool = Arc::new(SSHConnectionPool::default());
        let sftp_service = Arc::new(SFTPService::new(
            ssh_service_arc.clone(),
            ssh_key_service.clone(),
        ));
        let sftp_transfer_manager = Arc::new(TransferManager::new(sftp_service.clone()));
        let sftp_sync_service = Arc::new(SFTPSyncService::new(sftp_service.clone()));
        let terminal_manager_arc = Arc::new(terminal_manager);
        let history_manager =
            HistoryManager::new(terminal_manager_arc.clone(), ssh_service_arc.clone());
        let recording_service = Arc::new(RecordingService::new(
            database_service_arc.clone(),
            terminal_manager_arc.clone(),
            get_app_data_dir().join("recordings"),
        ));
        let docker_service = Arc::new(DockerService::new(sftp_service.clone()));
        let external_db_service = Arc::new(ExternalDbService::new(database_service_arc.clone()));
        let settings_store = Arc::new(SettingsStore::default_settings());

        Ok(Self {
            database_service: database_service_arc,
            auth_service,
            ssh_service: ssh_service_arc,
            ssh_key_service,
            ssh_connection_pool,
            tunnel_service,
            saved_command_service,
            sync_service,
            terminal_manager: terminal_manager_arc,
            auth_session_manager,
            sftp_service,
            sftp_transfer_manager,
            sftp_sync_service,
            history_manager,
            recording_service,
            docker_service,
            external_db_service,
            settings_store,
        })
    }

    /// Attaches an event emitter to all core background managers and starts their async loops.
    pub async fn start_background_services(&self, emitter: Arc<dyn CoreEventEmitter>) {
        self.auth_session_manager
            .lock()
            .await
            .set_emitter(emitter.clone());
        self.sftp_transfer_manager
            .set_emitter(emitter.clone())
            .await;
        self.sftp_sync_service.set_emitter(emitter.clone()).await;

        let auth_manager = self.auth_session_manager.clone();
        crate::utils::spawn(async move {
            let mut manager = auth_manager.lock().await;
            let _ = manager.initialize().await;
        });

        self.sftp_transfer_manager
            .start_queue_processor(Some(emitter));
    }
}
