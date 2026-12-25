// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared SSH connection helper supporting direct, proxy, and jump-host chains.

use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use russh::client::{Config, Handle, Handler};
use tokio::sync::Mutex;

use crate::core::proxy::create_proxy_stream;
use crate::core::ssh_auth::{authenticate_with_auth_data, is_known_host_key};
use crate::database::service::DatabaseService;
use crate::models::ssh::key::ResolvedSSHKey;
use crate::models::ssh::profile::{AuthData, JumpHostConfig};
use crate::models::ssh::SSHProfile;
use crate::services::ssh::SSHKeyService;

/// Minimal `russh::client::Handler` enforcing strict `known_hosts` verification.
pub struct KnownHostsHandler {
    pub host: String,
    pub port: u16,
    pub known_hosts_path: PathBuf,
}

impl Handler for KnownHostsHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let server_public_key = server_public_key.public_key();
        Ok(is_known_host_key(
            &self.host,
            self.port,
            &server_public_key,
            &self.known_hosts_path,
        ))
    }
}

/// An authenticated `russh` session together with any intermediate jump-host handles
/// that must remain open for the lifetime of the forwarded channel.
pub struct ConnectedSshSession {
    pub session: Handle<KnownHostsHandler>,
    _jump_sessions: Vec<Handle<KnownHostsHandler>>,
}

impl Deref for ConnectedSshSession {
    type Target = Handle<KnownHostsHandler>;

    fn deref(&self) -> &Self::Target {
        &self.session
    }
}

impl DerefMut for ConnectedSshSession {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.session
    }
}

/// Connects and authenticates an `SSHProfile` (supporting direct, proxy, and jump-host chains).
pub async fn connect_ssh_profile(
    profile: &SSHProfile,
    resolved_key: Option<&ResolvedSSHKey>,
    known_hosts_path: PathBuf,
    database_service: Option<&Arc<Mutex<DatabaseService>>>,
    ssh_key_service: Option<&Arc<Mutex<SSHKeyService>>>,
) -> Result<ConnectedSshSession, String> {
    let owned_key = if resolved_key.is_none() {
        resolve_profile_key(profile, ssh_key_service, database_service).await?
    } else {
        None
    };
    let effective_key = resolved_key.or(owned_key.as_ref());

    let config = Arc::new(Config::default());

    if let Some(jump_hosts) = profile.jump_hosts.as_ref().filter(|jh| !jh.is_empty()) {
        return connect_via_jump_hosts(
            profile,
            jump_hosts,
            effective_key,
            config,
            known_hosts_path,
            database_service,
            ssh_key_service,
        )
        .await;
    }

    let handler = KnownHostsHandler {
        host: profile.host.clone(),
        port: profile.port,
        known_hosts_path,
    };

    let mut session = connect_single(profile, config, handler).await?;
    let ok = authenticate_with_auth_data(
        &mut session,
        &profile.username,
        &profile.auth_data,
        effective_key,
    )
    .await?;
    if !ok {
        return Err("Authentication rejected by server".to_string());
    }

    Ok(ConnectedSshSession {
        session,
        _jump_sessions: Vec::new(),
    })
}

async fn connect_single(
    profile: &SSHProfile,
    config: Arc<Config>,
    handler: KnownHostsHandler,
) -> Result<Handle<KnownHostsHandler>, String> {
    if let Some(proxy_cfg) = &profile.proxy {
        let stream = create_proxy_stream(proxy_cfg, &profile.host, profile.port)
            .await
            .map_err(|e| format!("Proxy error: {e}"))?;
        russh::client::connect_stream(config, stream, handler)
            .await
            .map_err(|e| format!("SSH connect error: {e}"))
    } else {
        russh::client::connect(config, (profile.host.as_str(), profile.port), handler)
            .await
            .map_err(|e| format!("SSH connect error: {e}"))
    }
}

async fn connect_via_jump_hosts(
    target: &SSHProfile,
    jump_hosts: &[JumpHostConfig],
    target_key: Option<&ResolvedSSHKey>,
    config: Arc<Config>,
    known_hosts_path: PathBuf,
    database_service: Option<&Arc<Mutex<DatabaseService>>>,
    ssh_key_service: Option<&Arc<Mutex<SSHKeyService>>>,
) -> Result<ConnectedSshSession, String> {
    let mut jump_profiles = Vec::with_capacity(jump_hosts.len());
    for jh in jump_hosts {
        if let Some(profile_id) = &jh.profile_id {
            let db_svc = database_service.ok_or_else(|| {
                "Database service required for jump host profile resolution".to_string()
            })?;
            let db = db_svc.lock().await;
            let profile = db
                .get_ssh_profile(profile_id)
                .await
                .map_err(|e| format!("Failed to load jump host profile '{profile_id}': {e}"))?;
            jump_profiles.push(profile);
        } else if let (Some(host), Some(port), Some(username)) =
            (&jh.host, jh.port, &jh.username)
        {
            let mut temp = SSHProfile::new(
                "temp".to_string(),
                format!("jump-{host}"),
                host.clone(),
                port,
                username.clone(),
            );
            if let Some(auth_method) = &jh.auth_method {
                temp.auth_method = auth_method.clone();
            }
            if let Some(auth_data) = &jh.auth_data {
                temp.auth_data = auth_data.clone();
            }
            jump_profiles.push(temp);
        } else {
            return Err(
                "Invalid jump host config: need either profile_id or inline host/port/username"
                    .to_string(),
            );
        }
    }

    let first = &jump_profiles[0];
    let first_handler = KnownHostsHandler {
        host: first.host.clone(),
        port: first.port,
        known_hosts_path: known_hosts_path.clone(),
    };
    let mut current = connect_single(first, config.clone(), first_handler).await?;
    authenticate_jump(first, &mut current, ssh_key_service, database_service).await?;

    let mut jump_sessions = Vec::new();
    for next in jump_profiles.iter().skip(1) {
        let ch = current
            .channel_open_direct_tcpip(&next.host, next.port as u32, "127.0.0.1", 0)
            .await
            .map_err(|e| format!("Failed to forward to jump host {}:{}: {e}", next.host, next.port))?;
        let next_handler = KnownHostsHandler {
            host: next.host.clone(),
            port: next.port,
            known_hosts_path: known_hosts_path.clone(),
        };
        let next_session =
            russh::client::connect_stream(config.clone(), ch.into_stream(), next_handler)
                .await
                .map_err(|e| format!("Failed to connect to jump host {}:{}: {e}", next.host, next.port))?;
        jump_sessions.push(current);
        current = next_session;
        authenticate_jump(next, &mut current, ssh_key_service, database_service).await?;
    }

    let final_ch = current
        .channel_open_direct_tcpip(&target.host, target.port as u32, "127.0.0.1", 0)
        .await
        .map_err(|e| format!("Failed to forward to {}:{}: {e}", target.host, target.port))?;
    jump_sessions.push(current);

    let final_handler = KnownHostsHandler {
        host: target.host.clone(),
        port: target.port,
        known_hosts_path,
    };
    let mut final_session =
        russh::client::connect_stream(config, final_ch.into_stream(), final_handler)
            .await
            .map_err(|e| format!("SSH connect error: {e}"))?;

    let ok = authenticate_with_auth_data(
        &mut final_session,
        &target.username,
        &target.auth_data,
        target_key,
    )
    .await?;
    if !ok {
        return Err("Authentication rejected by server".to_string());
    }

    Ok(ConnectedSshSession {
        session: final_session,
        _jump_sessions: jump_sessions,
    })
}

async fn authenticate_jump(
    profile: &SSHProfile,
    session: &mut Handle<KnownHostsHandler>,
    ssh_key_service: Option<&Arc<Mutex<SSHKeyService>>>,
    database_service: Option<&Arc<Mutex<DatabaseService>>>,
) -> Result<(), String> {
    let key = resolve_profile_key(profile, ssh_key_service, database_service).await?;
    let ok = authenticate_with_auth_data(
        session,
        &profile.username,
        &profile.auth_data,
        key.as_ref(),
    )
    .await?;
    if !ok {
        return Err(format!(
            "Jump host authentication rejected for {}@{}:{}",
            profile.username, profile.host, profile.port
        ));
    }
    Ok(())
}

async fn resolve_profile_key(
    profile: &SSHProfile,
    ssh_key_service: Option<&Arc<Mutex<SSHKeyService>>>,
    database_service: Option<&Arc<Mutex<DatabaseService>>>,
) -> Result<Option<ResolvedSSHKey>, String> {
    let AuthData::KeyReference { key_id } = &profile.auth_data else {
        return Ok(None);
    };
    if let Some(svc) = ssh_key_service {
        let guard = svc.lock().await;
        let resolved = guard
            .resolve_key_for_auth(key_id)
            .await
            .map_err(|e| format!("Failed to resolve SSH key: {e}"))?;
        return Ok(Some(resolved));
    }
    if let Some(db_svc) = database_service {
        let db = db_svc.lock().await;
        let key = db
            .get_ssh_key(key_id)
            .await
            .map_err(|e| format!("Failed to get SSH key: {e}"))?;
        return Ok(Some(ResolvedSSHKey {
            private_key: key.private_key,
            passphrase: key.passphrase,
        }));
    }
    Err("SSH key service or database service required to resolve key reference".to_string())
}

/// Convenience helper returning `get_default_known_hosts_path()` if `path` is `None`.
pub fn resolve_known_hosts_path(path: Option<&Path>) -> PathBuf {
    path.map(Path::to_path_buf)
        .unwrap_or_else(crate::core::ssh_host_key::get_default_known_hosts_path)
}
