// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::protocol::{McpContext, ToolCallResult, ToolDefinition};
use crate::tools::parse_args;
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::utils::redaction::redact_secrets;
use serde::Deserialize;
use serde_json::{json, Value};

const DEFAULT_LIST_LIMIT: usize = 100;
const MAX_LIST_LIMIT: usize = 500;
const DEFAULT_READ_BYTES: usize = 64 * 1024;
const MAX_READ_BYTES: usize = 512 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListArgs {
    profile_id: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PathArgs {
    profile_id: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReadFileArgs {
    profile_id: String,
    path: String,
    #[serde(default)]
    max_bytes: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WriteFileArgs {
    profile_id: String,
    path: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RenameArgs {
    profile_id: String,
    old_path: String,
    new_path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeleteArgs {
    profile_id: String,
    path: String,
    #[serde(default)]
    recursive: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TransferArgs {
    action: String,
    #[serde(default)]
    profile_id: Option<String>,
    #[serde(default)]
    local_path: Option<String>,
    #[serde(default)]
    remote_path: Option<String>,
    #[serde(default)]
    transfer_id: Option<String>,
}

pub fn definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "sftp_list",
            description: "List directory entries on a remote SSH host via SFTP (defaults to remote home directory).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "path": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 500 }
                },
                "required": ["profileId"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_stat",
            description: "Get file or directory metadata on a remote SSH host.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "path": { "type": "string" }
                },
                "required": ["profileId", "path"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_read_file",
            description: "Read a remote text file via SFTP (bounded by maxBytes and secret-redacted).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "path": { "type": "string" },
                    "maxBytes": { "type": "integer", "minimum": 256, "maximum": 524288 }
                },
                "required": ["profileId", "path"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_write_file",
            description: "Write text content to a remote file via SFTP.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "path": { "type": "string" },
                    "content": { "type": "string" }
                },
                "required": ["profileId", "path", "content"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_mkdir",
            description: "Create a directory on a remote SSH host via SFTP.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "path": { "type": "string" }
                },
                "required": ["profileId", "path"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_rename",
            description: "Rename or move a file/directory on a remote SSH host via SFTP.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "oldPath": { "type": "string" },
                    "newPath": { "type": "string" }
                },
                "required": ["profileId", "oldPath", "newPath"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_delete",
            description: "Delete a file or directory on a remote SSH host via SFTP.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profileId": { "type": "string" },
                    "path": { "type": "string" },
                    "recursive": { "type": "boolean", "default": false }
                },
                "required": ["profileId", "path"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "sftp_transfer",
            description: "Queue, list, or cancel SFTP file transfers (upload/download/list/cancel).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["upload", "download", "list", "cancel"] },
                    "profileId": { "type": "string" },
                    "localPath": { "type": "string" },
                    "remotePath": { "type": "string" },
                    "transferId": { "type": "string" }
                },
                "required": ["action"],
                "additionalProperties": false
            }),
        },
    ]
}

async fn connect_sftp(ctx: &McpContext, profile_id: &str) -> Result<String, ToolCallResult> {
    ctx.app_state
        .sftp_service
        .connect(profile_id.to_string(), get_default_known_hosts_path())
        .await
        .map_err(|e| ToolCallResult::err(format!("Failed to connect SFTP: {e}")))
}

pub async fn list(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: ListArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    let path = match args.path {
        Some(p) if !p.is_empty() => p,
        _ => match ctx
            .app_state
            .sftp_service
            .get_home_directory(session_id.clone())
            .await
        {
            Ok(h) => h,
            Err(e) => return ToolCallResult::err(format!("Failed to resolve home dir: {e}")),
        },
    };
    let limit = args.limit.unwrap_or(DEFAULT_LIST_LIMIT).clamp(1, MAX_LIST_LIMIT);

    match ctx
        .app_state
        .sftp_service
        .list_directory(session_id, path.clone())
        .await
    {
        Ok(mut entries) => {
            let total = entries.len();
            entries.truncate(limit);
            ToolCallResult::ok_json(json!({
                "path": path,
                "total": total,
                "truncated": total > entries.len(),
                "entries": entries,
            }))
        }
        Err(e) => ToolCallResult::err(format!("SFTP list failed: {e}")),
    }
}

pub async fn stat(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: PathArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    match ctx.app_state.sftp_service.stat(session_id, args.path).await {
        Ok(entry) => ToolCallResult::ok_json(json!(entry)),
        Err(e) => ToolCallResult::err(format!("SFTP stat failed: {e}")),
    }
}

pub async fn read_file(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: ReadFileArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    let max_bytes = args
        .max_bytes
        .unwrap_or(DEFAULT_READ_BYTES)
        .clamp(256, MAX_READ_BYTES);

    match ctx
        .app_state
        .sftp_service
        .read_file(session_id, args.path.clone())
        .await
    {
        Ok(content) => {
            let truncated = content.len() > max_bytes;
            let sliced = if truncated {
                let mut end = max_bytes;
                while !content.is_char_boundary(end) && end > 0 {
                    end -= 1;
                }
                &content[..end]
            } else {
                content.as_str()
            };
            ToolCallResult::ok_json(json!({
                "path": args.path,
                "truncated": truncated,
                "content": redact_secrets(sliced),
            }))
        }
        Err(e) => ToolCallResult::err(format!("SFTP read_file failed: {e}")),
    }
}

pub async fn write_file(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: WriteFileArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .sftp_service
        .write_file(session_id, args.path.clone(), args.content)
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({ "written": true, "path": args.path })),
        Err(e) => ToolCallResult::err(format!("SFTP write_file failed: {e}")),
    }
}

pub async fn mkdir(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: PathArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .sftp_service
        .create_directory(session_id, args.path.clone())
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({ "created": true, "path": args.path })),
        Err(e) => ToolCallResult::err(format!("SFTP mkdir failed: {e}")),
    }
}

pub async fn rename(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: RenameArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    match ctx
        .app_state
        .sftp_service
        .rename(session_id, args.old_path.clone(), args.new_path.clone())
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({
            "renamed": true,
            "oldPath": args.old_path,
            "newPath": args.new_path,
        })),
        Err(e) => ToolCallResult::err(format!("SFTP rename failed: {e}")),
    }
}

pub async fn delete(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: DeleteArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    let session_id = match connect_sftp(ctx, &args.profile_id).await {
        Ok(id) => id,
        Err(e) => return e,
    };
    let recursive = args.recursive.unwrap_or(false);
    match ctx
        .app_state
        .sftp_service
        .delete(session_id, args.path.clone(), recursive)
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({ "deleted": true, "path": args.path })),
        Err(e) => ToolCallResult::err(format!("SFTP delete failed: {e}")),
    }
}

pub async fn transfer(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: TransferArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    match args.action.as_str() {
        "list" => {
            let list = ctx
                .app_state
                .sftp_transfer_manager
                .get_all_transfers(None)
                .await;
            ToolCallResult::ok_json(json!({ "transfers": list }))
        }
        "cancel" => {
            let Some(tid) = args.transfer_id else {
                return ToolCallResult::err("transferId is required for action='cancel'");
            };
            match ctx
                .app_state
                .sftp_transfer_manager
                .cancel_transfer(tid.clone())
                .await
            {
                Ok(()) => ToolCallResult::ok_json(json!({ "cancelled": true, "transferId": tid })),
                Err(e) => ToolCallResult::err(format!("Failed to cancel transfer: {e}")),
            }
        }
        "upload" | "download" => {
            let Some(profile_id) = args.profile_id else {
                return ToolCallResult::err("profileId is required for upload/download");
            };
            let Some(local_path) = args.local_path else {
                return ToolCallResult::err("localPath is required for upload/download");
            };
            let Some(remote_path) = args.remote_path else {
                return ToolCallResult::err("remotePath is required for upload/download");
            };
            let session_id = match connect_sftp(ctx, &profile_id).await {
                Ok(id) => id,
                Err(e) => return e,
            };
            let res = if args.action == "upload" {
                ctx.app_state
                    .sftp_transfer_manager
                    .upload_file(session_id, local_path, remote_path, Some(ctx.emitter.clone()))
                    .await
            } else {
                ctx.app_state
                    .sftp_transfer_manager
                    .download_file(session_id, remote_path, local_path, Some(ctx.emitter.clone()))
                    .await
            };
            match res {
                Ok(transfer_id) => ToolCallResult::ok_json(json!({
                    "queued": true,
                    "transferId": transfer_id,
                })),
                Err(e) => ToolCallResult::err(format!("Failed to queue transfer: {e}")),
            }
        }
        other => ToolCallResult::err(format!(
            "Invalid action '{other}'; expected 'upload', 'download', 'list', or 'cancel'"
        )),
    }
}
