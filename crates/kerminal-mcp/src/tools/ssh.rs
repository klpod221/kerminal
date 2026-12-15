// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::protocol::{McpContext, ToolCallResult, ToolDefinition};
use crate::tools::parse_args;
use kerminal_core::core::proxy::create_proxy_stream;
use kerminal_core::core::ssh_auth::{authenticate_with_auth_data, is_known_host_key};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::ssh::key::ResolvedSSHKey;
use kerminal_core::models::ssh::profile::{
    AuthData, AuthMethod, CreateSSHProfileRequest, UpdateSSHProfileRequest,
};
use kerminal_core::models::ssh::{CreateSSHGroupRequest, SSHProfile, UpdateSSHGroupRequest};
use kerminal_core::services::ssh_config_parser::parse_ssh_config;
use kerminal_core::utils::redaction::redact_secrets;
use russh::client::Handler;
use russh::keys::PublicKey;
use russh::ChannelMsg;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_EXEC_TIMEOUT_SECS: u64 = 30;
const MAX_EXEC_TIMEOUT_SECS: u64 = 120;
const DEFAULT_EXEC_MAX_BYTES: usize = 64 * 1024;
const MAX_EXEC_MAX_BYTES: usize = 256 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExecArgs {
    profile_id: String,
    command: String,
    #[serde(default)]
    timeout_secs: Option<u64>,
    #[serde(default)]
    max_bytes: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProfileUpsertArgs {
    #[serde(default)]
    id: Option<String>,
    name: String,
    host: String,
    #[serde(default)]
    port: Option<u16>,
    username: String,
    #[serde(default)]
    group_id: Option<String>,
    #[serde(default)]
    auth_method: Option<String>,
    #[serde(default)]
    key_id: Option<String>,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    working_dir: Option<String>,
    #[serde(default)]
    keep_alive: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProfileDeleteArgs {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GroupUpsertArgs {
    #[serde(default)]
    id: Option<String>,
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    color: Option<String>,
}

struct ExecHandler {
    host: String,
    port: u16,
    known_hosts_path: PathBuf,
}

impl Handler for ExecHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(is_known_host_key(
            &self.host,
            self.port,
            server_public_key,
            &self.known_hosts_path,
        ))
    }
}

fn redact_profile(p: &SSHProfile) -> Value {
    json!({
        "id": p.base.id,
        "name": p.name,
        "host": p.host,
        "port": p.port,
        "username": p.username,
        "groupId": p.group_id,
        "authMethod": format!("{:?}", p.auth_method),
        "color": p.color,
        "description": p.description,
        "workingDir": p.working_dir,
        "keepAlive": p.keep_alive,
        "hasJumpHosts": p.jump_hosts.as_ref().is_some_and(|j| !j.is_empty()),
        "hasProxy": p.proxy.is_some(),
    })
}

pub fn core_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "ssh_profile_list",
            description: "List saved SSH profiles (secrets redacted) and hosts parsed from ~/.ssh/config.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "ssh_group_list",
            description: "List SSH profile groups.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "ssh_exec",
            description: "Execute a one-shot command on a saved SSH profile and return exit code, stdout, and stderr (secrets redacted).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "command": { "type": "string" },
                    "timeoutSecs": { "type": "integer", "minimum": 1, "maximum": 120 },
                    "maxBytes": { "type": "integer", "minimum": 256, "maximum": 262144 }
                },
                "required": ["profileId", "command"],
                "additionalProperties": false
            }),
        },
    ]
}

pub fn management_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "ssh_profile_upsert",
            description: "Create or update an SSH profile. Provide 'id' to update an existing profile.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "host": { "type": "string" },
                    "port": { "type": "integer", "minimum": 1, "maximum": 65535 },
                    "username": { "type": "string" },
                    "groupId": { "type": "string" },
                    "authMethod": { "type": "string", "enum": ["key_reference", "password"] },
                    "keyId": { "type": "string" },
                    "password": { "type": "string" },
                    "color": { "type": "string" },
                    "description": { "type": "string" },
                    "workingDir": { "type": "string" },
                    "keepAlive": { "type": "boolean" }
                },
                "required": ["name", "host", "username"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "ssh_profile_delete",
            description: "Delete a saved SSH profile by ID.",
            input_schema: json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "ssh_group_upsert",
            description: "Create or update an SSH profile group.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "color": { "type": "string" }
                },
                "required": ["name"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "ssh_key_list",
            description: "List stored SSH keys (metadata only; private keys and passphrases are never exposed).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
    ]
}

pub async fn profile_list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    let db_profiles = match ctx.app_state.ssh_service.get_ssh_profiles().await {
        Ok(list) => list.iter().map(redact_profile).collect::<Vec<_>>(),
        Err(e) => return ToolCallResult::err(format!("Failed to load SSH profiles: {e}")),
    };

    let config_hosts = parse_ssh_config(None)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|h| {
            json!({
                "name": h.name,
                "hostname": h.hostname,
                "port": h.port,
                "user": h.user,
            })
        })
        .collect::<Vec<_>>();

    ToolCallResult::ok_json(json!({
        "profiles": db_profiles,
        "sshConfigHosts": config_hosts,
    }))
}

pub async fn group_list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    match ctx.app_state.ssh_service.get_ssh_groups().await {
        Ok(groups) => {
            let items: Vec<Value> = groups
                .into_iter()
                .map(|g| {
                    json!({
                        "id": g.base.id,
                        "name": g.name,
                        "description": g.description,
                        "color": g.color,
                    })
                })
                .collect();
            ToolCallResult::ok_json(json!({ "groups": items }))
        }
        Err(e) => ToolCallResult::err(format!("Failed to load SSH groups: {e}")),
    }
}

pub async fn exec(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: ExecArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    let profile = match ctx
        .app_state
        .ssh_service
        .get_ssh_profile(&args.profile_id)
        .await
    {
        Ok(p) => p,
        Err(e) => return ToolCallResult::err(format!("SSH profile not found: {e}")),
    };

    let resolved_key: Option<ResolvedSSHKey> =
        if let AuthData::KeyReference { key_id } = &profile.auth_data {
            let key_service = ctx.app_state.ssh_key_service.lock().await;
            match key_service.resolve_key_for_auth(key_id).await {
                Ok(k) => Some(k),
                Err(e) => return ToolCallResult::err(format!("Failed to resolve SSH key: {e}")),
            }
        } else {
            None
        };

    let timeout_secs = args
        .timeout_secs
        .unwrap_or(DEFAULT_EXEC_TIMEOUT_SECS)
        .clamp(1, MAX_EXEC_TIMEOUT_SECS);
    let max_bytes = args
        .max_bytes
        .unwrap_or(DEFAULT_EXEC_MAX_BYTES)
        .clamp(256, MAX_EXEC_MAX_BYTES);

    let fut = async {
        let config = Arc::new(russh::client::Config::default());
        let handler = ExecHandler {
            host: profile.host.clone(),
            port: profile.port,
            known_hosts_path: get_default_known_hosts_path(),
        };

        let mut session = if let Some(proxy_cfg) = &profile.proxy {
            let stream = create_proxy_stream(proxy_cfg, &profile.host, profile.port)
                .await
                .map_err(|e| format!("Proxy error: {e}"))?;
            russh::client::connect_stream(config, stream, handler)
                .await
                .map_err(|e| format!("SSH connect error: {e}"))?
        } else {
            russh::client::connect(config, (profile.host.as_str(), profile.port), handler)
                .await
                .map_err(|e| format!("SSH connect error: {e}"))?
        };

        let ok = authenticate_with_auth_data(
            &mut session,
            &profile.username,
            &profile.auth_data,
            resolved_key.as_ref(),
        )
        .await
        .map_err(|e| format!("Authentication failed: {e}"))?;
        if !ok {
            return Err("Authentication rejected by server".to_string());
        }

        let mut channel = session
            .channel_open_session()
            .await
            .map_err(|e| format!("Failed to open channel: {e}"))?;
        channel
            .exec(true, args.command.as_bytes())
            .await
            .map_err(|e| format!("Failed to execute command: {e}"))?;

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut truncated = false;
        let mut exit_code: Option<u32> = None;

        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { data } => {
                    let rem = max_bytes.saturating_sub(stdout.len());
                    if rem > 0 {
                        let take = rem.min(data.len());
                        stdout.extend_from_slice(&data[..take]);
                        if take < data.len() {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
                ChannelMsg::ExtendedData { data, ext } if ext == 1 => {
                    let rem = max_bytes.saturating_sub(stderr.len());
                    if rem > 0 {
                        let take = rem.min(data.len());
                        stderr.extend_from_slice(&data[..take]);
                        if take < data.len() {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
                ChannelMsg::ExitStatus { exit_status } => {
                    exit_code = Some(exit_status);
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }

        let _ = session
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await;

        Ok::<Value, String>(json!({
            "exitCode": exit_code,
            "stdout": redact_secrets(&String::from_utf8_lossy(&stdout)),
            "stderr": redact_secrets(&String::from_utf8_lossy(&stderr)),
            "truncated": truncated,
        }))
    };

    match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
        Ok(Ok(val)) => ToolCallResult::ok_json(val),
        Ok(Err(e)) => ToolCallResult::err(e),
        Err(_) => ToolCallResult::err(format!("ssh_exec timed out after {timeout_secs}s")),
    }
}

pub async fn profile_upsert(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: ProfileUpsertArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    let (auth_method, auth_data) = match args.auth_method.as_deref() {
        Some("password") => {
            let Some(password) = args.password else {
                return ToolCallResult::err("password is required when authMethod='password'");
            };
            (AuthMethod::Password, AuthData::Password { password })
        }
        Some("key_reference") | None => {
            if let Some(key_id) = args.key_id {
                (AuthMethod::KeyReference, AuthData::KeyReference { key_id })
            } else if let Some(password) = args.password {
                (AuthMethod::Password, AuthData::Password { password })
            } else {
                return ToolCallResult::err(
                    "Either keyId (for key_reference) or password must be provided",
                );
            }
        }
        Some(other) => {
            return ToolCallResult::err(format!(
                "Unsupported authMethod '{other}'; expected 'key_reference' or 'password'"
            ))
        }
    };

    let res = if let Some(id) = args.id {
        ctx.app_state
            .ssh_service
            .update_ssh_profile(
                &id,
                UpdateSSHProfileRequest {
                    name: Some(args.name),
                    host: Some(args.host),
                    port: args.port,
                    username: Some(args.username),
                    group_id: args.group_id.map(Some),
                    auth_method: Some(auth_method),
                    auth_data: Some(auth_data),
                    timeout: None,
                    keep_alive: args.keep_alive,
                    compression: None,
                    proxy: None,
                    jump_hosts: None,
                    color: args.color.map(Some),
                    description: args.description.map(Some),
                    command: None,
                    working_dir: args.working_dir.map(Some),
                    env: None,
                },
            )
            .await
    } else {
        ctx.app_state
            .ssh_service
            .create_ssh_profile(CreateSSHProfileRequest {
                name: args.name,
                host: args.host,
                port: args.port,
                username: args.username,
                group_id: args.group_id,
                auth_method,
                auth_data,
                timeout: None,
                keep_alive: args.keep_alive,
                compression: None,
                proxy: None,
                jump_hosts: None,
                color: args.color,
                description: args.description,
                command: None,
                working_dir: args.working_dir,
                env: None,
            })
            .await
    };

    match res {
        Ok(p) => ToolCallResult::ok_json(redact_profile(&p)),
        Err(e) => ToolCallResult::err(format!("Failed to save SSH profile: {e}")),
    }
}

pub async fn profile_delete(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: ProfileDeleteArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    match ctx.app_state.ssh_service.delete_ssh_profile(&args.id).await {
        Ok(()) => ToolCallResult::ok_json(json!({ "deleted": true, "id": args.id })),
        Err(e) => ToolCallResult::err(format!("Failed to delete SSH profile: {e}")),
    }
}

pub async fn group_upsert(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: GroupUpsertArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    let res = if let Some(id) = args.id {
        ctx.app_state
            .ssh_service
            .update_ssh_group(
                &id,
                UpdateSSHGroupRequest {
                    name: Some(args.name),
                    description: args.description.map(Some),
                    color: args.color.map(Some),
                    icon: None,
                },
            )
            .await
    } else {
        ctx.app_state
            .ssh_service
            .create_ssh_group(CreateSSHGroupRequest {
                name: args.name,
                description: args.description,
                color: args.color,
                icon: None,
            })
            .await
    };

    match res {
        Ok(g) => ToolCallResult::ok_json(json!({
            "id": g.base.id,
            "name": g.name,
            "description": g.description,
            "color": g.color,
        })),
        Err(e) => ToolCallResult::err(format!("Failed to save SSH group: {e}")),
    }
}

pub async fn key_list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    let key_service = ctx.app_state.ssh_key_service.lock().await;
    match key_service.get_ssh_keys().await {
        Ok(keys) => {
            let items: Vec<Value> = keys
                .into_iter()
                .map(|k| {
                    json!({
                        "id": k.base.id,
                        "name": k.name,
                        "keyType": format!("{:?}", k.key_type),
                        "description": k.description,
                        "createdAt": k.base.created_at.to_rfc3339(),
                    })
                })
                .collect();
            ToolCallResult::ok_json(json!({ "keys": items }))
        }
        Err(e) => ToolCallResult::err(format!("Failed to list SSH keys: {e}")),
    }
}
