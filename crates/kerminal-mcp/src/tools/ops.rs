// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::protocol::{McpContext, ToolCallResult, ToolDefinition};
use crate::tools::parse_args;
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::history::SearchHistoryRequest;
use kerminal_core::models::saved_command::{CreateSavedCommandRequest, UpdateSavedCommandRequest};
use kerminal_core::models::ssh::{CreateSSHTunnelRequest, TunnelType};
use kerminal_core::models::sync::log::SyncDirection;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IdArgs {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HistorySearchArgs {
    terminal_id: String,
    query: String,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TunnelCreateArgs {
    name: String,
    profile_id: String,
    tunnel_type: String,
    #[serde(default)]
    local_host: Option<String>,
    local_port: u16,
    #[serde(default)]
    remote_host: Option<String>,
    #[serde(default)]
    remote_port: Option<u16>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    auto_start: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedCommandUpsertArgs {
    #[serde(default)]
    id: Option<String>,
    name: String,
    command: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    group_id: Option<String>,
    #[serde(default)]
    tags: Option<String>,
    #[serde(default)]
    is_favorite: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SyncTriggerArgs {
    database_id: String,
    #[serde(default)]
    direction: Option<String>,
}

pub fn core_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "tunnel_list",
            description: "List all configured SSH tunnels and their current running status.",
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolDefinition {
            name: "tunnel_start",
            description: "Start an SSH tunnel by ID.",
            input_schema: json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "tunnel_stop",
            description: "Stop a running SSH tunnel by ID.",
            input_schema: json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "saved_command_list",
            description: "List saved commands and command groups.",
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolDefinition {
            name: "history_search",
            description: "Search shell command history for a terminal session.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "terminalId": { "type": "string" },
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 500 }
                },
                "required": ["terminalId", "query"],
                "additionalProperties": false
            }),
        },
    ]
}

pub fn management_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "tunnel_create",
            description: "Create a new SSH tunnel (local, remote, or dynamic SOCKS).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "profileId": { "type": "string" },
                    "tunnelType": { "type": "string", "enum": ["local", "remote", "dynamic"] },
                    "localHost": { "type": "string", "default": "127.0.0.1" },
                    "localPort": { "type": "integer", "minimum": 1, "maximum": 65535 },
                    "remoteHost": { "type": "string" },
                    "remotePort": { "type": "integer", "minimum": 1, "maximum": 65535 },
                    "description": { "type": "string" },
                    "autoStart": { "type": "boolean" }
                },
                "required": ["name", "profileId", "tunnelType", "localPort"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "tunnel_delete",
            description: "Delete an SSH tunnel by ID.",
            input_schema: json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "saved_command_upsert",
            description: "Create or update a saved command snippet.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "command": { "type": "string" },
                    "description": { "type": "string" },
                    "groupId": { "type": "string" },
                    "tags": { "type": "string" },
                    "isFavorite": { "type": "boolean" }
                },
                "required": ["name", "command"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "saved_command_delete",
            description: "Delete a saved command by ID.",
            input_schema: json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "terminal_profile_list",
            description: "List saved local terminal profiles.",
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolDefinition {
            name: "sync_status",
            description: "Get external database sync statistics and configured sync targets (without credentials).",
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolDefinition {
            name: "sync_trigger",
            description: "Trigger synchronization with a configured external database.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "databaseId": { "type": "string" },
                    "direction": { "type": "string", "enum": ["bidirectional", "push", "pull"] }
                },
                "required": ["databaseId"],
                "additionalProperties": false
            }),
        },
    ]
}

pub async fn tunnel_list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    match ctx
        .app_state
        .tunnel_service
        .get_all_tunnels_with_status()
        .await
    {
        Ok(list) => ToolCallResult::ok_json(json!({ "tunnels": list })),
        Err(e) => ToolCallResult::err(format!("Failed to list tunnels: {e}")),
    }
}

pub async fn tunnel_start(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: IdArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .tunnel_service
        .start_tunnel(args.id.clone(), get_default_known_hosts_path())
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({ "started": true, "id": args.id })),
        Err(e) => ToolCallResult::err(format!("Failed to start tunnel: {e}")),
    }
}

pub async fn tunnel_stop(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: IdArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .tunnel_service
        .stop_tunnel(args.id.clone())
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({ "stopped": true, "id": args.id })),
        Err(e) => ToolCallResult::err(format!("Failed to stop tunnel: {e}")),
    }
}

pub async fn saved_command_list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    let commands = match ctx.app_state.saved_command_service.get_commands().await {
        Ok(c) => c,
        Err(e) => return ToolCallResult::err(format!("Failed to list saved commands: {e}")),
    };
    let groups = ctx
        .app_state
        .saved_command_service
        .get_groups()
        .await
        .unwrap_or_default();
    ToolCallResult::ok_json(json!({ "commands": commands, "groups": groups }))
}

pub async fn history_search(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: HistorySearchArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .history_manager
        .search_history(
            SearchHistoryRequest {
                terminal_id: args.terminal_id,
                query: args.query,
                limit: args.limit.or(Some(50)),
            },
            get_default_known_hosts_path(),
        )
        .await
    {
        Ok(res) => ToolCallResult::ok_json(json!(res)),
        Err(e) => ToolCallResult::err(format!("Failed to search history: {e}")),
    }
}

pub async fn tunnel_create(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: TunnelCreateArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let tunnel_type = match args.tunnel_type.as_str() {
        "local" => TunnelType::Local,
        "remote" => TunnelType::Remote,
        "dynamic" => TunnelType::Dynamic,
        other => {
            return ToolCallResult::err(format!(
                "Invalid tunnelType '{other}'; expected 'local', 'remote', or 'dynamic'"
            ))
        }
    };
    match ctx
        .app_state
        .tunnel_service
        .create_tunnel(CreateSSHTunnelRequest {
            name: args.name,
            description: args.description,
            profile_id: args.profile_id,
            tunnel_type,
            local_host: args.local_host.unwrap_or_else(|| "127.0.0.1".to_string()),
            local_port: args.local_port,
            remote_host: args.remote_host,
            remote_port: args.remote_port,
            auto_start: args.auto_start,
        })
        .await
    {
        Ok(t) => ToolCallResult::ok_json(json!(t)),
        Err(e) => ToolCallResult::err(format!("Failed to create tunnel: {e}")),
    }
}

pub async fn tunnel_delete(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: IdArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    match ctx.app_state.tunnel_service.delete_tunnel(&args.id).await {
        Ok(()) => ToolCallResult::ok_json(json!({ "deleted": true, "id": args.id })),
        Err(e) => ToolCallResult::err(format!("Failed to delete tunnel: {e}")),
    }
}

pub async fn saved_command_upsert(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: SavedCommandUpsertArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let res = if let Some(id) = args.id {
        ctx.app_state
            .saved_command_service
            .update_command(
                &id,
                UpdateSavedCommandRequest {
                    name: Some(args.name),
                    description: args.description,
                    command: Some(args.command),
                    group_id: args.group_id,
                    tags: args.tags,
                    is_favorite: args.is_favorite,
                },
            )
            .await
    } else {
        ctx.app_state
            .saved_command_service
            .create_command(CreateSavedCommandRequest {
                name: args.name,
                description: args.description,
                command: args.command,
                group_id: args.group_id,
                tags: args.tags,
                is_favorite: args.is_favorite,
            })
            .await
    };
    match res {
        Ok(cmd) => ToolCallResult::ok_json(json!(cmd)),
        Err(e) => ToolCallResult::err(format!("Failed to save command: {e}")),
    }
}

pub async fn saved_command_delete(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: IdArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .saved_command_service
        .delete_command(&args.id)
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({ "deleted": true, "id": args.id })),
        Err(e) => ToolCallResult::err(format!("Failed to delete saved command: {e}")),
    }
}

pub async fn terminal_profile_list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    let db = ctx.app_state.database_service.lock().await;
    match db.list_terminal_profiles().await {
        Ok(profiles) => ToolCallResult::ok_json(json!({ "profiles": profiles })),
        Err(e) => ToolCallResult::err(format!("Failed to list terminal profiles: {e}")),
    }
}

pub async fn sync_status(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    let stats = ctx.app_state.sync_service.get_statistics().await;
    let databases = match ctx
        .app_state
        .external_db_service
        .get_external_databases()
        .await
    {
        Ok(list) => list
            .into_iter()
            .map(|d| {
                json!({
                    "id": d.base.id,
                    "name": d.name,
                    "dbType": format!("{:?}", d.db_type),
                    "isActive": d.is_active,
                })
            })
            .collect::<Vec<_>>(),
        Err(e) => return ToolCallResult::err(format!("Failed to load external databases: {e}")),
    };
    ToolCallResult::ok_json(json!({
        "statistics": stats,
        "databases": databases,
    }))
}

pub async fn sync_trigger(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: SyncTriggerArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let direction = match args.direction.as_deref() {
        Some("bidirectional") | None => SyncDirection::Bidirectional,
        Some("push") => SyncDirection::Push,
        Some("pull") => SyncDirection::Pull,
        Some(other) => {
            return ToolCallResult::err(format!(
                "Invalid direction '{other}'; expected 'bidirectional', 'push', or 'pull'"
            ))
        }
    };
    match ctx
        .app_state
        .sync_service
        .sync(&args.database_id, direction)
        .await
    {
        Ok(res) => ToolCallResult::ok_json(json!(res)),
        Err(e) => ToolCallResult::err(format!("Sync failed: {e}")),
    }
}
