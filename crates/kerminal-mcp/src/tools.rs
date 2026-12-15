// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod ops;
pub mod sftp;
pub mod ssh;
pub mod terminal;

use crate::protocol::{McpContext, ToolCallResult, ToolDefinition};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub fn parse_args<T: DeserializeOwned>(args: Value) -> Result<T, ToolCallResult> {
    serde_json::from_value::<T>(args)
        .map_err(|e| ToolCallResult::err(format!("Invalid tool arguments: {e}")))
}

const MANAGEMENT_TOOL_NAMES: &[&str] = &[
    "ssh_profile_upsert",
    "ssh_profile_delete",
    "ssh_group_upsert",
    "ssh_key_list",
    "tunnel_create",
    "tunnel_delete",
    "saved_command_upsert",
    "saved_command_delete",
    "terminal_profile_list",
    "sync_status",
    "sync_trigger",
];

pub fn is_management_tool(name: &str) -> bool {
    MANAGEMENT_TOOL_NAMES.contains(&name)
}

pub fn tool_definitions(include_management: bool) -> Vec<ToolDefinition> {
    let mut defs = Vec::new();
    defs.extend(terminal::definitions());
    defs.extend(ssh::core_definitions());
    defs.extend(sftp::definitions());
    defs.extend(ops::core_definitions());
    if include_management {
        defs.extend(ssh::management_definitions());
        defs.extend(ops::management_definitions());
    }
    defs
}

pub async fn dispatch(ctx: &McpContext, name: &str, args: Value) -> ToolCallResult {
    match name {
        // Terminal (Core)
        "terminal_list" => terminal::list(ctx, args).await,
        "terminal_create" => terminal::create(ctx, args).await,
        "terminal_write" => terminal::write(ctx, args).await,
        "terminal_snapshot" => terminal::snapshot(ctx, args).await,
        "terminal_resize" => terminal::resize(ctx, args).await,
        "terminal_close" => terminal::close(ctx, args).await,

        // SSH (Core)
        "ssh_profile_list" => ssh::profile_list(ctx, args).await,
        "ssh_group_list" => ssh::group_list(ctx, args).await,
        "ssh_exec" => ssh::exec(ctx, args).await,

        // SFTP (Core)
        "sftp_list" => sftp::list(ctx, args).await,
        "sftp_stat" => sftp::stat(ctx, args).await,
        "sftp_read_file" => sftp::read_file(ctx, args).await,
        "sftp_write_file" => sftp::write_file(ctx, args).await,
        "sftp_mkdir" => sftp::mkdir(ctx, args).await,
        "sftp_rename" => sftp::rename(ctx, args).await,
        "sftp_delete" => sftp::delete(ctx, args).await,
        "sftp_transfer" => sftp::transfer(ctx, args).await,

        // Ops (Core)
        "tunnel_list" => ops::tunnel_list(ctx, args).await,
        "tunnel_start" => ops::tunnel_start(ctx, args).await,
        "tunnel_stop" => ops::tunnel_stop(ctx, args).await,
        "saved_command_list" => ops::saved_command_list(ctx, args).await,
        "history_search" => ops::history_search(ctx, args).await,

        // Management (Gated)
        "ssh_profile_upsert" => ssh::profile_upsert(ctx, args).await,
        "ssh_profile_delete" => ssh::profile_delete(ctx, args).await,
        "ssh_group_upsert" => ssh::group_upsert(ctx, args).await,
        "ssh_key_list" => ssh::key_list(ctx, args).await,
        "tunnel_create" => ops::tunnel_create(ctx, args).await,
        "tunnel_delete" => ops::tunnel_delete(ctx, args).await,
        "saved_command_upsert" => ops::saved_command_upsert(ctx, args).await,
        "saved_command_delete" => ops::saved_command_delete(ctx, args).await,
        "terminal_profile_list" => ops::terminal_profile_list(ctx, args).await,
        "sync_status" => ops::sync_status(ctx, args).await,
        "sync_trigger" => ops::sync_trigger(ctx, args).await,

        other => ToolCallResult::err(format!("Unknown tool: {other}")),
    }
}
