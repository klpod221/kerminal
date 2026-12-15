// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::core::terminal::{TerminalFactory, TerminalWrapper};
use crate::database::service::DatabaseService;
use crate::error::AppError;
use crate::events::{CoreEvent, CoreEventEmitter};
use crate::models::terminal::{
    CreateTerminalRequest, CreateTerminalResponse, ResizeTerminalRequest, TerminalConfig,
    TerminalExited, TerminalInfo, TerminalLatency, TerminalType, WriteTerminalRequest,
};
use crate::services::ssh::{SSHKeyService, SSHService};
use crate::services::ssh_config_parser::parse_ssh_config;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex, RwLock};
use uuid::Uuid;

pub struct TerminalManager {
    terminals: Arc<RwLock<HashMap<String, Arc<Mutex<TerminalWrapper>>>>>,
    database_service: Arc<Mutex<DatabaseService>>,
    ssh_key_service: Option<Arc<Mutex<SSHKeyService>>>,
    titles: Arc<RwLock<HashMap<String, String>>>,
    created_at: Arc<RwLock<HashMap<String, chrono::DateTime<chrono::Utc>>>>,
}

impl TerminalManager {
    pub fn new_with_ssh_key_service(
        database_service: Arc<Mutex<DatabaseService>>,
        ssh_key_service: Arc<Mutex<SSHKeyService>>,
    ) -> Self {
        Self {
            terminals: Arc::new(RwLock::new(HashMap::new())),
            database_service,
            ssh_key_service: Some(ssh_key_service),
            titles: Arc::new(RwLock::new(HashMap::new())),
            created_at: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn create_terminal(
        &self,
        request: CreateTerminalRequest,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<CreateTerminalResponse, AppError> {
        let terminal_id = Uuid::new_v4().to_string();

        let mut config = request.config.clone();

        // Apply terminal profile if specified
        if let Some(profile_id) = &config.terminal_profile_id {
            let db_service = self.database_service.lock().await;
            if let Ok(profile) = db_service.get_terminal_profile(profile_id).await {
                if matches!(
                    config.terminal_type,
                    crate::models::terminal::TerminalType::Local
                ) {
                    let mut local_config = config.local_config.unwrap_or_default();

                    if local_config.shell.is_none() {
                        local_config.shell = Some(profile.shell);
                    }

                    if local_config.working_dir.is_none() && profile.working_dir.is_some() {
                        local_config.working_dir = profile.working_dir;
                    }

                    if let Some(profile_env) = profile.env {
                        let mut env = local_config.env_vars.unwrap_or_default();
                        for (k, v) in profile_env {
                            env.entry(k).or_insert(v);
                        }
                        local_config.env_vars = Some(env);
                    }

                    if local_config.command.is_none() && profile.command.is_some() {
                        local_config.command = profile.command;
                    }

                    config.local_config = Some(local_config);
                }
            }
        }

        let mut terminal = TerminalFactory::create_terminal(
            terminal_id.clone(),
            config.clone(),
            Some(self.database_service.clone()),
            None,
        )
        .await?;

        let resolved_key = if matches!(
            request.config.terminal_type,
            crate::models::terminal::TerminalType::SSH
        ) {
            if let Some(ssh_key_service) = &self.ssh_key_service {
                if let Some(ssh_profile_id) = &request.config.ssh_profile_id {
                    let ssh_profile = {
                        let db_service = self.database_service.lock().await;
                        db_service
                            .get_ssh_profile(ssh_profile_id)
                            .await
                            .map_err(|e| AppError::Database(e.to_string()))?
                    };

                    if let crate::models::ssh::profile::AuthData::KeyReference { key_id } =
                        &ssh_profile.auth_data
                    {
                        let key_service = ssh_key_service.lock().await;
                        Some(
                            key_service
                                .resolve_key_for_auth(key_id)
                                .await
                                .map_err(|e| AppError::Database(e.to_string()))?,
                        )
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let connect_result = if let Some(resolved_key) = resolved_key {
            terminal
                .connect_with_resolved_data(Some(resolved_key))
                .await
        } else {
            terminal.connect().await
        };

        if let Err(e) = connect_result {
            if let Some(emitter) = &emitter {
                emitter.emit_event(CoreEvent::TerminalExited {
                    terminal_id: terminal_id.clone(),
                    exit_code: Some(1),
                    reason: Some("error".to_string()),
                });
            }

            return Err(e);
        } else if matches!(
            request.config.terminal_type,
            crate::models::terminal::TerminalType::SSH
                | crate::models::terminal::TerminalType::SSHConfig
        ) {
            if let Some(emitter) = &emitter {
                emitter.emit_event(CoreEvent::SshConnected {
                    terminal_id: terminal_id.clone(),
                });
            }
        }

        let (title_tx, mut title_rx) = mpsc::unbounded_channel::<String>();
        let (exit_tx, mut exit_rx) = mpsc::unbounded_channel::<TerminalExited>();
        let (latency_tx, mut latency_rx) = mpsc::unbounded_channel::<TerminalLatency>();

        terminal
            .start_read_loop(
                emitter.clone(),
                Some(title_tx),
                Some(exit_tx),
                Some(latency_tx),
            )
            .await?;

        let terminal_id_clone = terminal_id.clone();
        let emitter_clone = emitter.clone();
        let titles_clone = self.titles.clone();
        let should_lock_title = request.config.terminal_profile_id.is_some();

        crate::utils::spawn(async move {
            while let Some(new_title) = title_rx.recv().await {
                if should_lock_title {
                    continue;
                }

                {
                    let mut titles = titles_clone.write().await;
                    titles.insert(terminal_id_clone.clone(), new_title.clone());
                }

                if let Some(emitter) = &emitter_clone {
                    emitter.emit_event(CoreEvent::TerminalTitleChanged {
                        terminal_id: terminal_id_clone.clone(),
                        title: new_title,
                    });
                }
            }
        });

        let emitter_clone = emitter.clone();
        let terminals_exit = self.terminals.clone();
        let titles_exit = self.titles.clone();
        let created_exit = self.created_at.clone();
        crate::utils::spawn(async move {
            while let Some(exit_event) = exit_rx.recv().await {
                let tid = exit_event.terminal_id.clone();
                terminals_exit.write().await.remove(&tid);
                titles_exit.write().await.remove(&tid);
                created_exit.write().await.remove(&tid);

                if let Some(emitter) = &emitter_clone {
                    emitter.emit_event(CoreEvent::TerminalExited {
                        terminal_id: exit_event.terminal_id,
                        exit_code: exit_event.exit_code,
                        reason: exit_event.reason,
                    });
                }
            }
        });

        let emitter_clone = emitter.clone();
        crate::utils::spawn(async move {
            while let Some(latency_event) = latency_rx.recv().await {
                if let Some(emitter) = &emitter_clone {
                    emitter.emit_event(CoreEvent::TerminalLatency {
                        terminal_id: latency_event.terminal_id,
                        latency_ms: latency_event.latency_ms,
                    });
                }
            }
        });

        let now = chrono::Utc::now();
        let terminal_info = TerminalInfo {
            id: terminal_id.clone(),
            config: request.config,
            state: terminal.get_state(),
            created_at: now,
            title: request.title,
        };

        {
            let mut terminals = self.terminals.write().await;
            terminals.insert(terminal_id.clone(), Arc::new(Mutex::new(terminal)));
        }
        {
            let mut created = self.created_at.write().await;
            created.insert(terminal_id.clone(), now);
        }

        if let Some(title) = &terminal_info.title {
            let mut titles = self.titles.write().await;
            titles.insert(terminal_id.clone(), title.clone());
        }

        Ok(CreateTerminalResponse {
            terminal_id,
            info: terminal_info,
        })
    }

    pub async fn write_to_terminal(&self, request: WriteTerminalRequest) -> Result<(), AppError> {
        let terminal = {
            let terminals = self.terminals.read().await;
            terminals.get(&request.terminal_id).cloned()
        };

        if let Some(terminal) = terminal {
            let mut terminal_guard = terminal.lock().await;
            terminal_guard.write(request.data.as_bytes()).await?;
            Ok(())
        } else {
            Err(AppError::TerminalNotFound(request.terminal_id))
        }
    }

    pub async fn create_ssh_terminal(
        &self,
        ssh_service: &SSHService,
        profile_id: String,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<CreateTerminalResponse, AppError> {
        let ssh_profile = ssh_service
            .get_ssh_profile(&profile_id)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let config = TerminalConfig {
            terminal_type: TerminalType::SSH,
            local_config: None,
            ssh_profile_id: Some(profile_id),
            ssh_config_host: None,
            ssh_config_password: None,
            terminal_profile_id: None,
        };

        self.create_terminal(
            CreateTerminalRequest {
                config,
                title: Some(ssh_profile.display_name()),
            },
            emitter,
        )
        .await
    }

    pub async fn create_ssh_config_terminal(
        &self,
        host_name: String,
        password: Option<String>,
        title: Option<String>,
        emitter: Option<Arc<dyn CoreEventEmitter>>,
    ) -> Result<CreateTerminalResponse, AppError> {
        let hosts = parse_ssh_config(None)
            .await
            .map_err(|e| AppError::Config(format!("Failed to parse SSH config: {}", e)))?;

        let host = hosts
            .iter()
            .find(|h| h.name == host_name)
            .ok_or_else(|| {
                AppError::Config(format!("Host '{}' not found in SSH config", host_name))
            })?;

        if host.requires_password() && password.is_none() {
            return Err(AppError::authentication_failed(
                "Password is required for this host",
            ));
        }

        let resolved_title = title.unwrap_or_else(|| {
            format!(
                "{}@{}",
                host.user.as_deref().unwrap_or("user"),
                host.hostname
            )
        });

        let config = TerminalConfig {
            terminal_type: TerminalType::SSHConfig,
            local_config: None,
            ssh_profile_id: None,
            ssh_config_host: Some(host.clone()),
            ssh_config_password: password,
            terminal_profile_id: None,
        };

        self.create_terminal(
            CreateTerminalRequest {
                config,
                title: Some(resolved_title),
            },
            emitter,
        )
        .await
    }

    pub async fn write_batch_to_terminal(
        &self,
        requests: Vec<WriteTerminalRequest>,
    ) -> Result<(), AppError> {
        for write_request in requests {
            self.write_to_terminal(write_request).await?;
        }
        Ok(())
    }

    pub async fn resize_terminal(&self, request: ResizeTerminalRequest) -> Result<(), AppError> {
        let terminal = {
            let terminals = self.terminals.read().await;
            terminals.get(&request.terminal_id).cloned()
        };

        if let Some(terminal) = terminal {
            let mut terminal_guard = terminal.lock().await;
            terminal_guard.resize(request.cols, request.rows).await?;
            Ok(())
        } else {
            Err(AppError::TerminalNotFound(request.terminal_id))
        }
    }

    pub async fn close_terminal(&self, terminal_id: String) -> Result<(), AppError> {
        let terminal = {
            let mut terminals = self.terminals.write().await;
            terminals.remove(&terminal_id)
        };

        {
            let mut titles = self.titles.write().await;
            titles.remove(&terminal_id);
        }
        {
            let mut created = self.created_at.write().await;
            created.remove(&terminal_id);
        }

        if let Some(terminal) = terminal {
            let mut terminal_guard = terminal.lock().await;
            terminal_guard.disconnect().await?;
        }

        Ok(())
    }

    /// Gracefully disconnects all remaining terminals (e.g. AI Agent or MCP sessions) on exit.
    pub async fn close_all(&self) {
        let entries: Vec<Arc<Mutex<TerminalWrapper>>> = {
            let mut terminals = self.terminals.write().await;
            terminals.drain().map(|(_, t)| t).collect()
        };
        self.titles.write().await.clear();
        self.created_at.write().await.clear();

        if entries.is_empty() {
            return;
        }

        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async move {
            let mut set = tokio::task::JoinSet::new();
            for term in entries {
                set.spawn(async move {
                    let mut guard = term.lock().await;
                    let _ = guard.disconnect().await;
                });
            }
            while set.join_next().await.is_some() {}
        })
        .await;
    }

    pub async fn get_terminal_info(&self, terminal_id: String) -> Result<TerminalInfo, AppError> {
        let terminal = {
            let terminals = self.terminals.read().await;
            terminals.get(&terminal_id).cloned()
        };

        if let Some(terminal) = terminal {
            let terminal_guard = terminal.lock().await;
            let title = self.titles.read().await.get(&terminal_id).cloned();
            let created_at = self
                .created_at
                .read()
                .await
                .get(&terminal_id)
                .copied()
                .unwrap_or_else(chrono::Utc::now);

            Ok(TerminalInfo {
                id: terminal_id,
                config: terminal_guard.get_config().clone(),
                state: terminal_guard.get_state(),
                created_at,
                title,
            })
        } else {
            Err(AppError::TerminalNotFound(terminal_id))
        }
    }

    pub async fn list_terminals(&self) -> Result<Vec<TerminalInfo>, AppError> {
        let entries: Vec<(String, Arc<Mutex<TerminalWrapper>>)> = {
            let terminals = self.terminals.read().await;
            terminals.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
        };
        let titles = self.titles.read().await.clone();
        let created_map = self.created_at.read().await.clone();
        let mut terminal_infos = Vec::with_capacity(entries.len());

        for (terminal_id, terminal) in entries {
            let terminal_guard = terminal.lock().await;
            let title = titles.get(&terminal_id).cloned();
            let created_at = created_map
                .get(&terminal_id)
                .copied()
                .unwrap_or_else(chrono::Utc::now);

            terminal_infos.push(TerminalInfo {
                id: terminal_id,
                config: terminal_guard.get_config().clone(),
                state: terminal_guard.get_state(),
                created_at,
                title,
            });
        }

        Ok(terminal_infos)
    }
}
