// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use anyhow::Result;
use log::{error, info};
use russh::client::{Config, Handle};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;

use crate::database::{error::DatabaseResult, service::DatabaseService};
use crate::models::ssh::{
    AuthData, CreateSSHTunnelRequest, SSHProfile, SSHTunnel, TunnelStatus, TunnelType,
    TunnelWithStatus, UpdateSSHTunnelRequest,
};

/// SSH Tunnel service for managing port forwarding and SOCKS proxy
#[derive(Clone)]
pub struct TunnelService {
    database_service: Arc<Mutex<DatabaseService>>,
    active_tunnels: Arc<RwLock<HashMap<String, TunnelHandle>>>,
    ssh_sessions: Arc<RwLock<HashMap<String, Arc<RwLock<Handle<SSHClientHandler>>>>>>,
    forward_targets: Arc<RwLock<HashMap<String, Arc<RwLock<HashMap<u32, (String, u16)>>>>>>,
}

/// Handle for an active tunnel
#[derive(Debug)]
struct TunnelHandle {
    run_id: uuid::Uuid,
    cancel_token: CancellationToken,
    status: Arc<RwLock<TunnelStatus>>,
    error_message: Arc<RwLock<Option<String>>>,
}

/// SSH Client Handler for russh
#[derive(Clone)]
pub struct SSHClientHandler {
    host: String,
    port: u16,
    known_hosts_path: std::path::PathBuf,
    forward_targets: Arc<RwLock<HashMap<u32, (String, u16)>>>,
}

impl russh::client::Handler for SSHClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let server_public_key = server_public_key.public_key();
        Ok(crate::core::ssh_auth::is_known_host_key(
            &self.host,
            self.port,
            &server_public_key,
            &self.known_hosts_path,
        ))
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: russh::Channel<russh::client::Msg>,
        _connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: russh::client::ChannelOpenHandle,
        _session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        let targets = self.forward_targets.read().await;
        if let Some((target_host, target_port)) = targets.get(&connected_port).cloned() {
            reply.accept().await;
            crate::utils::spawn(async move {
                if let Ok(mut local_stream) =
                    tokio::net::TcpStream::connect((target_host.as_str(), target_port)).await
                {
                    let mut channel_stream = channel.into_stream();
                    let _ = tokio::io::copy_bidirectional(&mut local_stream, &mut channel_stream)
                        .await;
                }
            });
        }
        Ok(())
    }
}

impl TunnelService {
    /// Create new TunnelService instance
    pub fn new(database_service: Arc<Mutex<DatabaseService>>) -> Self {
        Self {
            database_service,
            active_tunnels: Arc::new(RwLock::new(HashMap::new())),
            ssh_sessions: Arc::new(RwLock::new(HashMap::new())),
            forward_targets: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Create new TunnelService instance and start auto-start tunnels
    pub async fn new_with_auto_start(database_service: Arc<Mutex<DatabaseService>>) -> Self {
        let service = Self::new(database_service);

        let service_clone = service.clone();
        crate::utils::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

            if let Err(e) = service_clone.start_auto_start_tunnels().await {
                error!("Failed to start auto-start tunnels: {}", e);
            }
        });

        service
    }

    /// Start tunnels that have auto_start enabled
    pub async fn create_tunnel(
        &self,
        request: CreateSSHTunnelRequest,
    ) -> DatabaseResult<SSHTunnel> {
        let db_service = self.database_service.lock().await;
        db_service.create_ssh_tunnel(request).await
    }

    /// Get SSH tunnel by ID
    pub async fn get_tunnel(&self, id: &str) -> DatabaseResult<SSHTunnel> {
        let db_service = self.database_service.lock().await;
        db_service.get_ssh_tunnel(id).await
    }

    /// Get all SSH tunnels
    pub async fn get_all_tunnels(&self) -> DatabaseResult<Vec<SSHTunnel>> {
        let db_service = self.database_service.lock().await;
        db_service.get_ssh_tunnels().await
    }

    /// Get all SSH tunnels with their current status (single DB query, no N+1)
    pub async fn get_all_tunnels_with_status(&self) -> DatabaseResult<Vec<TunnelWithStatus>> {
        let tunnels = self.get_all_tunnels().await?;
        let active_tunnels = self.active_tunnels.read().await;
        let mut tunnels_with_status = Vec::with_capacity(tunnels.len());

        for tunnel in tunnels {
            let (status, error_message) = if let Some(handle) = active_tunnels.get(&tunnel.base.id)
            {
                (
                    handle.status.read().await.clone(),
                    handle.error_message.read().await.clone(),
                )
            } else {
                (TunnelStatus::Stopped, None)
            };
            tunnels_with_status.push(TunnelWithStatus {
                tunnel,
                status,
                error_message,
            });
        }

        Ok(tunnels_with_status)
    }

    /// Get tunnel with current status
    pub async fn get_tunnel_with_status(&self, id: &str) -> DatabaseResult<TunnelWithStatus> {
        let tunnel = self.get_tunnel(id).await?;

        let status = {
            let active_tunnels = self.active_tunnels.read().await;
            if let Some(handle) = active_tunnels.get(id) {
                let status = handle.status.read().await;
                status.clone()
            } else {
                TunnelStatus::Stopped
            }
        };

        let error_message = {
            let active_tunnels = self.active_tunnels.read().await;
            if let Some(handle) = active_tunnels.get(id) {
                let error = handle.error_message.read().await;
                error.clone()
            } else {
                None
            }
        };

        Ok(TunnelWithStatus {
            tunnel,
            status,
            error_message,
        })
    }

    /// Update SSH tunnel
    pub async fn update_tunnel(
        &self,
        id: &str,
        request: UpdateSSHTunnelRequest,
    ) -> DatabaseResult<SSHTunnel> {
        let db_service = self.database_service.lock().await;
        db_service.update_ssh_tunnel(id, request).await
    }

    /// Delete SSH tunnel
    pub async fn delete_tunnel(&self, id: &str) -> DatabaseResult<()> {
        if let Err(e) = self.stop_tunnel(id.to_string()).await {
            error!("Failed to stop tunnel before deletion: {}", e);
        }

        let db_service = self.database_service.lock().await;
        db_service.delete_ssh_tunnel(id).await
    }

    /// Start SSH tunnel (checks and reserves handle atomically to prevent duplicate starts)
    pub async fn start_tunnel(&self, tunnel_id: String, known_hosts_path: std::path::PathBuf) -> Result<(), String> {
        let run_id = uuid::Uuid::new_v4();
        let cancel_token = CancellationToken::new();
        let status = Arc::new(RwLock::new(TunnelStatus::Starting));
        let error_message = Arc::new(RwLock::new(None));

        {
            let mut active_tunnels = self.active_tunnels.write().await;
            if let Some(handle) = active_tunnels.get(&tunnel_id) {
                let cur_status = handle.status.read().await;
                if matches!(*cur_status, TunnelStatus::Running | TunnelStatus::Starting) {
                    return Err("Tunnel is already running".to_string());
                }
            }
            active_tunnels.insert(
                tunnel_id.clone(),
                TunnelHandle {
                    run_id,
                    cancel_token: cancel_token.clone(),
                    status: status.clone(),
                    error_message: error_message.clone(),
                },
            );
        }

        let tunnel_res = {
            let db_service = self.database_service.lock().await;
            db_service.get_ssh_tunnel(&tunnel_id).await
        };
        let tunnel = match tunnel_res {
            Ok(t) => t,
            Err(e) => {
                self.remove_if_run_id(&tunnel_id, run_id).await;
                return Err(format!("Failed to get tunnel: {}", e));
            }
        };

        let profile_res = {
            let db_service = self.database_service.lock().await;
            db_service.get_ssh_profile(&tunnel.profile_id).await
        };
        let profile = match profile_res {
            Ok(p) => p,
            Err(e) => {
                self.remove_if_run_id(&tunnel_id, run_id).await;
                return Err(format!("Failed to get SSH profile: {}", e));
            }
        };

        let tunnel_clone = tunnel.clone();
        let profile_clone = profile.clone();
        let sessions_arc = self.ssh_sessions.clone();
        let forward_targets_arc = self.forward_targets.clone();
        let database_service_arc = self.database_service.clone();
        let tunnel_id_clone = tunnel_id.clone();
        let active_tunnels_arc = self.active_tunnels.clone();

        crate::utils::spawn(async move {
            match Self::run_tunnel(
                tunnel_clone,
                profile_clone,
                cancel_token,
                status.clone(),
                error_message.clone(),
                sessions_arc,
                forward_targets_arc,
                known_hosts_path,
                database_service_arc,
            )
            .await
            {
                Err(e) => {
                    error!("Tunnel {} failed: {}", tunnel_id_clone, e);

                    {
                        let mut error_msg = error_message.write().await;
                        if error_msg.is_none() {
                            *error_msg = Some(e.to_string());
                        }
                    }

                    {
                        let mut status_guard = status.write().await;
                        *status_guard = TunnelStatus::Error;
                    }
                }
                Ok(_) => {
                    // Only remove if this exact run_id is still the registered handle (prevents
                    // removing a newly restarted tunnel's handle).
                    let mut active_tunnels = active_tunnels_arc.write().await;
                    if active_tunnels
                        .get(&tunnel_id_clone)
                        .is_some_and(|h| h.run_id == run_id)
                    {
                        active_tunnels.remove(&tunnel_id_clone);
                    }
                }
            }
        });

        Ok(())
    }

    async fn remove_if_run_id(&self, tunnel_id: &str, run_id: uuid::Uuid) {
        let mut active_tunnels = self.active_tunnels.write().await;
        if active_tunnels
            .get(tunnel_id)
            .is_some_and(|h| h.run_id == run_id)
        {
            active_tunnels.remove(tunnel_id);
        }
    }

    /// Gracefully stop all active tunnels and disconnect cached SSH sessions (used on app exit).
    pub async fn shutdown_all(&self) {
        let handles: Vec<TunnelHandle> = {
            let mut active = self.active_tunnels.write().await;
            active.drain().map(|(_, h)| h).collect()
        };
        for handle in handles {
            handle.cancel_token.cancel();
            *handle.status.write().await = TunnelStatus::Stopped;
        }
        let sessions: Vec<Arc<RwLock<Handle<SSHClientHandler>>>> = {
            let mut sess = self.ssh_sessions.write().await;
            sess.drain().map(|(_, s)| s).collect()
        };
        self.forward_targets.write().await.clear();
        for s in sessions {
            let guard = s.read().await;
            let _ = tokio::time::timeout(
                tokio::time::Duration::from_secs(3),
                guard.disconnect(russh::Disconnect::ByApplication, "", "en"),
            )
            .await;
        }
    }

    /// Stop SSH tunnel
    pub async fn stop_tunnel(&self, tunnel_id: String) -> Result<(), String> {
        let mut active_tunnels = self.active_tunnels.write().await;

        if let Some(handle) = active_tunnels.remove(&tunnel_id) {
            handle.cancel_token.cancel();

            {
                let mut status = handle.status.write().await;
                *status = TunnelStatus::Stopped;
            }

            Ok(())
        } else {
            Err("Tunnel is not running".to_string())
        }
    }

    /// Get tunnel status
    pub async fn get_tunnel_status(&self, tunnel_id: String) -> Result<TunnelStatus, String> {
        let active_tunnels = self.active_tunnels.read().await;

        if let Some(handle) = active_tunnels.get(&tunnel_id) {
            let status = handle.status.read().await;
            Ok(status.clone())
        } else {
            Ok(TunnelStatus::Stopped)
        }
    }

    /// Start auto-start tunnels on application launch
    pub async fn start_auto_start_tunnels(&self) -> Result<(), String> {
        let tunnels = {
            let db_service = self.database_service.lock().await;
            db_service
                .get_auto_start_ssh_tunnels()
                .await
                .map_err(|e| format!("Failed to get auto-start tunnels: {}", e))?
        };

        // Create a fallback path for auto-start tunnels
        let fallback_known_hosts = crate::core::ssh_host_key::get_default_known_hosts_path();

        for tunnel in tunnels {
            if let Err(e) = self.start_tunnel(tunnel.base.id.clone(), fallback_known_hosts.clone()).await {
                error!("Failed to auto-start tunnel {}: {}", tunnel.name, e);
            }
        }

        Ok(())
    }

    /// Run tunnel implementation
    async fn run_tunnel(
        tunnel: SSHTunnel,
        profile: SSHProfile,
        cancel_token: CancellationToken,
        status: Arc<RwLock<TunnelStatus>>,
        error_message: Arc<RwLock<Option<String>>>,
        sessions: Arc<RwLock<HashMap<String, Arc<RwLock<Handle<SSHClientHandler>>>>>>,
        forward_targets_map: Arc<RwLock<HashMap<String, Arc<RwLock<HashMap<u32, (String, u16)>>>>>>,
        known_hosts_path: std::path::PathBuf,
        database_service: Arc<Mutex<DatabaseService>>,
    ) -> Result<()> {
        let (session, targets) = match Self::get_or_create_ssh_session(
            &profile,
            sessions,
            forward_targets_map,
            known_hosts_path,
            database_service,
        )
        .await
        {
            Ok(s) => s,
            Err(e) => {
                let mut error_msg = error_message.write().await;
                *error_msg = Some(format!("Failed to create SSH session: {}", e));
                let mut status_guard = status.write().await;
                *status_guard = TunnelStatus::Error;
                return Err(e);
            }
        };

        {
            let mut status_guard = status.write().await;
            *status_guard = TunnelStatus::Running;
        }

        let result = match &tunnel.tunnel_type {
            TunnelType::Local => {
                Self::start_local_forward(
                    tunnel.local_host.clone(),
                    tunnel.local_port,
                    tunnel.remote_host.clone().unwrap_or_default(),
                    tunnel.remote_port.unwrap_or(22),
                    session,
                    cancel_token,
                )
                .await
            }
            TunnelType::Remote => {
                Self::start_remote_forward(
                    tunnel.local_host.clone(),
                    tunnel.local_port,
                    tunnel.remote_host.clone().unwrap_or_default(),
                    tunnel.remote_port.unwrap_or(22),
                    session,
                    targets,
                    cancel_token,
                )
                .await
            }
            TunnelType::Dynamic => {
                Self::start_dynamic_forward(
                    tunnel.local_host.clone(),
                    tunnel.local_port,
                    session,
                    cancel_token,
                )
                .await
            }
        };

        if let Err(e) = result {
            let mut error_msg = error_message.write().await;
            *error_msg = Some(format!("Tunnel error: {}", e));
            let mut status_guard = status.write().await;
            *status_guard = TunnelStatus::Error;
            return Err(e);
        }

        {
            let mut status_guard = status.write().await;
            *status_guard = TunnelStatus::Stopped;
        }

        Ok(())
    }

    /// Get or create SSH session for a profile
    async fn get_or_create_ssh_session(
        profile: &SSHProfile,
        sessions: Arc<RwLock<HashMap<String, Arc<RwLock<Handle<SSHClientHandler>>>>>>,
        forward_targets_map: Arc<RwLock<HashMap<String, Arc<RwLock<HashMap<u32, (String, u16)>>>>>>,
        known_hosts_path: std::path::PathBuf,
        database_service: Arc<Mutex<DatabaseService>>,
    ) -> Result<(Arc<RwLock<Handle<SSHClientHandler>>>, Arc<RwLock<HashMap<u32, (String, u16)>>>)> {
        let session_key = format!("{}:{}@{}", profile.username, profile.port, profile.host);

        let existing_session = {
            let sessions_guard = sessions.read().await;
            sessions_guard.get(&session_key).cloned()
        };
        if let Some(session) = existing_session {
            let guard = session.read().await;
            if !guard.is_closed() {
                drop(guard);
                let targets = {
                    let ft_guard = forward_targets_map.read().await;
                    ft_guard
                        .get(&session_key)
                        .cloned()
                        .unwrap_or_else(|| Arc::new(RwLock::new(HashMap::new())))
                };
                return Ok((session, targets));
            }
        }

        let targets = {
            let mut ft_guard = forward_targets_map.write().await;
            ft_guard
                .entry(session_key.clone())
                .or_insert_with(|| Arc::new(RwLock::new(HashMap::new())))
                .clone()
        };

        let resolved_key = if let AuthData::KeyReference { key_id } = &profile.auth_data {
            let key = {
                let db = database_service.lock().await;
                db.get_ssh_key(key_id)
                    .await
                    .map_err(|e| anyhow::anyhow!("Failed to get SSH key: {}", e))?
            };
            Some(crate::models::ssh::key::ResolvedSSHKey {
                private_key: key.private_key,
                passphrase: key.passphrase,
            })
        } else {
            None
        };

        let config = Arc::new(Config::default());
        let handler = SSHClientHandler {
            host: profile.host.clone(),
            port: profile.port,
            known_hosts_path,
            forward_targets: targets.clone(),
        };
        let mut session =
            russh::client::connect(config, (&profile.host as &str, profile.port), handler).await?;

        let authenticated = crate::core::ssh_auth::authenticate_with_auth_data(
            &mut session,
            &profile.username,
            &profile.auth_data,
            resolved_key.as_ref(),
        )
        .await
        .map_err(anyhow::Error::msg)?;

        if !authenticated {
            return Err(anyhow::anyhow!(
                "Authentication failed: Invalid credentials"
            ));
        }

        let session_arc = Arc::new(RwLock::new(session));
        {
            let mut sessions_guard = sessions.write().await;
            sessions_guard.insert(session_key, session_arc.clone());
        }

        Ok((session_arc, targets))
    }

    /// Start local port forwarding
    async fn start_local_forward(
        local_host: String,
        local_port: u16,
        remote_host: String,
        remote_port: u16,
        session: Arc<RwLock<Handle<SSHClientHandler>>>,
        cancel_token: CancellationToken,
    ) -> Result<()> {
        let listener = TcpListener::bind(format!("{}:{}", local_host, local_port)).await?;

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    break;
                }
                result = listener.accept() => {
                    match result {
                        Ok((stream, _)) => {
                            let session = session.clone();
                            let remote_host = remote_host.clone();
                            let local_host = local_host.clone();
                            let cancel = cancel_token.clone();
                            // Spawn per-connection task before opening SSH channel so a single
                            // refused/slow target connection never stalls or kills the listener.
                            crate::utils::spawn(async move {
                                let channel = {
                                    let session_guard = session.read().await;
                                    tokio::time::timeout(
                                        tokio::time::Duration::from_secs(15),
                                        session_guard.channel_open_direct_tcpip(
                                            &remote_host,
                                            remote_port as u32,
                                            &local_host,
                                            local_port as u32,
                                        ),
                                    )
                                    .await
                                };
                                match channel {
                                    Ok(Ok(ch)) => {
                                        let _ = Self::proxy_stream_to_channel(stream, ch, cancel).await;
                                    }
                                    Ok(Err(e)) => {
                                        error!(
                                            "Local forward failed to open channel to {}:{}: {}",
                                            remote_host, remote_port, e
                                        );
                                    }
                                    Err(_) => {
                                        error!(
                                            "Local forward timed out opening channel to {}:{}",
                                            remote_host, remote_port
                                        );
                                    }
                                }
                            });
                        }
                        Err(e) => {
                            error!("Failed to accept connection: {}", e);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Start remote port forwarding
    async fn start_remote_forward(
        local_host: String,
        local_port: u16,
        remote_host: String,
        remote_port: u16,
        session: Arc<RwLock<Handle<SSHClientHandler>>>,
        targets: Arc<RwLock<HashMap<u32, (String, u16)>>>,
        cancel_token: CancellationToken,
    ) -> Result<()> {
        let bind_address = if remote_host == "localhost" {
            "127.0.0.1"
        } else {
            remote_host.as_str()
        };

        let forwarded_port = {
            let session_guard = session.write().await;
            match tokio::time::timeout(
                tokio::time::Duration::from_secs(15),
                session_guard.tcpip_forward(bind_address, remote_port as u32),
            )
            .await
            {
                Ok(Ok(port)) => port,
                Ok(Err(e)) => {
                    return Err(anyhow::anyhow!(
                        "Failed to request remote port forwarding: {}",
                        e
                    ));
                }
                Err(_) => {
                    return Err(anyhow::anyhow!(
                        "Timed out requesting remote port forwarding"
                    ));
                }
            }
        };

        let actual_port = if remote_port == 0 {
            forwarded_port as u16
        } else {
            remote_port
        };

        targets
            .write()
            .await
            .insert(actual_port as u32, (local_host.clone(), local_port));

        info!(
            "✅ Remote port forwarding established: {}:{} -> {}:{}",
            bind_address, actual_port, local_host, local_port
        );

        let bind_address_clone = bind_address.to_string();

        let mut heartbeat_counter = 0u32;
        let heartbeat_interval = 120; // 60 seconds (500ms * 120)

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    targets.write().await.remove(&(actual_port as u32));
                    let cancel_result = {
                        let session_guard = session.read().await;
                        tokio::time::timeout(
                            tokio::time::Duration::from_secs(5),
                            session_guard.cancel_tcpip_forward(&bind_address_clone, actual_port as u32),
                        )
                        .await
                    };

                    match cancel_result {
                        Ok(Ok(_)) => {
                            info!("✅ Remote port forwarding cancelled: {}:{}", bind_address_clone, actual_port);
                        },
                        Ok(Err(e)) => {
                            error!("❌ Failed to cancel remote port forwarding: {}", e);
                        }
                        Err(_) => {
                            error!("❌ Timed out cancelling remote port forwarding: {}:{}", bind_address_clone, actual_port);
                        }
                    }
                    break;
                }
                _ = tokio::time::sleep(tokio::time::Duration::from_millis(500)) => {
                    heartbeat_counter += 1;

                    // Health check every 5 minutes
                    if heartbeat_counter.is_multiple_of(heartbeat_interval * 5) {
                        let health_check_result = {
                            let session_guard = session.read().await;
                            tokio::time::timeout(
                                tokio::time::Duration::from_secs(5),
                                session_guard.channel_open_session()
                            ).await
                        };

                        match health_check_result {
                            Ok(Ok(test_channel)) => {
                                let _ = test_channel.close().await;
                            }
                            Ok(Err(e)) => {
                                error!("❌ SSH session health check failed: {}", e);
                                targets.write().await.remove(&(actual_port as u32));
                                return Err(anyhow::anyhow!("SSH session unhealthy: {}", e));
                            }
                            Err(_) => {
                                error!("❌ SSH session health check timed out");
                                targets.write().await.remove(&(actual_port as u32));
                                return Err(anyhow::anyhow!("SSH session timeout"));
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Start dynamic port forwarding (SOCKS proxy)
    async fn start_dynamic_forward(
        local_host: String,
        local_port: u16,
        session: Arc<RwLock<Handle<SSHClientHandler>>>,
        cancel_token: CancellationToken,
    ) -> Result<()> {
        let listener = TcpListener::bind(format!("{}:{}", local_host, local_port)).await?;

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    break;
                }
                result = listener.accept() => {
                    match result {
                        Ok((stream, _)) => {
                            crate::utils::spawn(Self::handle_socks_connection(stream, session.clone(), cancel_token.clone()));
                        }
                        Err(e) => {
                            error!("Failed to accept SOCKS connection: {}", e);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Bidirectional proxy between a local TCP stream and an SSH channel (supports TCP half-close).
    async fn proxy_stream_to_channel(
        mut local_stream: tokio::net::TcpStream,
        channel: russh::Channel<russh::client::Msg>,
        cancel_token: CancellationToken,
    ) -> Result<()> {
        let mut channel_stream = channel.into_stream();
        tokio::select! {
            _ = cancel_token.cancelled() => {}
            res = tokio::io::copy_bidirectional(&mut local_stream, &mut channel_stream) => {
                if let Err(e) = res {
                    error!("Tunnel proxy stream ended with error: {}", e);
                }
            }
        }
        Ok(())
    }

    /// Handle SOCKS5 proxy connection with bounded handshake reads and timeout.
    async fn handle_socks_connection(
        mut local_stream: tokio::net::TcpStream,
        session: Arc<RwLock<Handle<SSHClientHandler>>>,
        cancel_token: CancellationToken,
    ) -> Result<()> {
        use std::net::{Ipv4Addr, Ipv6Addr};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let handshake_timeout = tokio::time::Duration::from_secs(10);

        let (target_host, target_port) = tokio::select! {
            _ = cancel_token.cancelled() => return Ok(()),
            res = tokio::time::timeout(handshake_timeout, async {
                let mut hdr = [0u8; 2];
                local_stream.read_exact(&mut hdr).await?;
                if hdr[0] != 0x05 || hdr[1] == 0 {
                    return Err(anyhow::anyhow!("Invalid SOCKS5 greeting"));
                }
                let mut methods = vec![0u8; hdr[1] as usize];
                local_stream.read_exact(&mut methods).await?;
                if !methods.contains(&0x00) {
                    let _ = local_stream.write_all(&[0x05, 0xFF]).await;
                    return Err(anyhow::anyhow!("Client does not support NO_AUTH"));
                }
                local_stream.write_all(&[0x05, 0x00]).await?;

                let mut req_hdr = [0u8; 4];
                local_stream.read_exact(&mut req_hdr).await?;
                if req_hdr[0] != 0x05 || req_hdr[1] != 0x01 {
                    return Err(anyhow::anyhow!("Invalid SOCKS5 request"));
                }

                match req_hdr[3] {
                    0x01 => {
                        let mut addr = [0u8; 6];
                        local_stream.read_exact(&mut addr).await?;
                        let ip = Ipv4Addr::new(addr[0], addr[1], addr[2], addr[3]);
                        let port = u16::from_be_bytes([addr[4], addr[5]]);
                        Ok((ip.to_string(), port))
                    }
                    0x03 => {
                        let mut len_buf = [0u8; 1];
                        local_stream.read_exact(&mut len_buf).await?;
                        let domain_len = len_buf[0] as usize;
                        let mut buf = vec![0u8; domain_len + 2];
                        local_stream.read_exact(&mut buf).await?;
                        let domain = String::from_utf8_lossy(&buf[..domain_len]).to_string();
                        let port = u16::from_be_bytes([buf[domain_len], buf[domain_len + 1]]);
                        Ok((domain, port))
                    }
                    0x04 => {
                        let mut addr = [0u8; 18];
                        local_stream.read_exact(&mut addr).await?;
                        let mut ipv6_bytes = [0u8; 16];
                        ipv6_bytes.copy_from_slice(&addr[..16]);
                        let ip = Ipv6Addr::from(ipv6_bytes);
                        let port = u16::from_be_bytes([addr[16], addr[17]]);
                        Ok((ip.to_string(), port))
                    }
                    _ => Err(anyhow::anyhow!("Unsupported address type")),
                }
            }) => res.map_err(|_| anyhow::anyhow!("SOCKS5 handshake timed out"))??,
        };

        let channel_result = {
            let session_guard = session.read().await;
            tokio::time::timeout(
                tokio::time::Duration::from_secs(15),
                session_guard.channel_open_direct_tcpip(&target_host, target_port as u32, "127.0.0.1", 0),
            )
            .await
        };

        match channel_result {
            Ok(Ok(channel)) => {
                let response = [0x05, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
                local_stream.write_all(&response).await?;
                Self::proxy_stream_to_channel(local_stream, channel, cancel_token).await?;
            }
            Ok(Err(e)) => {
                error!("Failed to establish SSH channel: {}", e);
                let response = [0x05, 0x05, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
                let _ = local_stream.write_all(&response).await;
            }
            Err(_) => {
                error!("Timed out establishing SSH channel to {}:{}", target_host, target_port);
                let response = [0x05, 0x05, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
                let _ = local_stream.write_all(&response).await;
            }
        }

        Ok(())
    }
}
