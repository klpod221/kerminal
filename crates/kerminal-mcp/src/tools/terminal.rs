// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::protocol::{McpContext, ToolCallResult, ToolDefinition};
use crate::tools::parse_args;
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, ResizeTerminalRequest, TerminalConfig, TerminalInfo,
    TerminalType, WriteTerminalRequest,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

const DEFAULT_SNAPSHOT_BYTES: usize = 24 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 256 * 1024;
const DEFAULT_WAIT_SNAPSHOT_BYTES: usize = 8 * 1024;
const MAX_WAIT_MS: u64 = 5_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateArgs {
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    ssh_profile_id: Option<String>,
    #[serde(default)]
    ssh_config_host: Option<String>,
    #[serde(default)]
    shell: Option<String>,
    #[serde(default)]
    working_dir: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    env: Option<HashMap<String, String>>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    terminal_profile_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WriteArgs {
    terminal_id: String,
    data: String,
    #[serde(default)]
    wait_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SnapshotArgs {
    terminal_id: String,
    #[serde(default)]
    max_bytes: Option<usize>,
    #[serde(default)]
    raw: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResizeArgs {
    terminal_id: String,
    cols: u16,
    rows: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CloseArgs {
    terminal_id: String,
}

pub fn definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "terminal_list",
            description: "List all active local and SSH terminal sessions with their IDs, types, titles, and states.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "terminal_create",
            description: "Create a new local PTY, saved SSH profile, or ~/.ssh/config terminal session.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string", "enum": ["local", "ssh", "ssh_config"], "default": "local" },
                    "sshProfileId": { "type": "string", "description": "Required when target='ssh'" },
                    "sshConfigHost": { "type": "string", "description": "Host alias from ~/.ssh/config when target='ssh_config'" },
                    "shell": { "type": "string", "description": "Optional shell path for local terminals" },
                    "workingDir": { "type": "string", "description": "Optional initial working directory for local terminals" },
                    "command": { "type": "string", "description": "Optional startup command for local terminals" },
                    "env": { "type": "object", "additionalProperties": { "type": "string" } },
                    "title": { "type": "string" },
                    "terminalProfileId": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "terminal_write",
            description: "Write input bytes/commands to a terminal session (include '\\n' to submit). Optionally wait up to 5000ms and return the recent output snapshot.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "terminalId": { "type": "string" },
                    "data": { "type": "string" },
                    "waitMs": { "type": "integer", "minimum": 0, "maximum": 5000 }
                },
                "required": ["terminalId", "data"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "terminal_snapshot",
            description: "Read recent buffered output from a terminal session (ANSI-stripped and secret-redacted by default).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "terminalId": { "type": "string" },
                    "maxBytes": { "type": "integer", "minimum": 256, "maximum": 262144 },
                    "raw": { "type": "boolean", "default": false }
                },
                "required": ["terminalId"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "terminal_resize",
            description: "Resize a terminal's PTY columns and rows.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "terminalId": { "type": "string" },
                    "cols": { "type": "integer", "minimum": 2, "maximum": 1000 },
                    "rows": { "type": "integer", "minimum": 1, "maximum": 500 }
                },
                "required": ["terminalId", "cols", "rows"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "terminal_close",
            description: "Close and disconnect a terminal session.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "terminalId": { "type": "string" }
                },
                "required": ["terminalId"],
                "additionalProperties": false
            }),
        },
    ]
}

fn is_internal_agent_terminal(info: &TerminalInfo) -> bool {
    info.config
        .local_config
        .as_ref()
        .is_some_and(|cfg| cfg.internal_agent)
}

async fn ensure_mcp_accessible(
    ctx: &McpContext,
    terminal_id: &str,
) -> Result<(), ToolCallResult> {
    match ctx
        .app_state
        .terminal_manager
        .get_terminal_info(terminal_id.to_string())
        .await
    {
        Ok(info) if is_internal_agent_terminal(&info) => Err(ToolCallResult::err(format!(
            "Terminal not found: {terminal_id}"
        ))),
        Ok(_) => Ok(()),
        Err(e) => Err(ToolCallResult::err(format!("Terminal not found: {e}"))),
    }
}

pub async fn list(ctx: &McpContext, args: Value) -> ToolCallResult {
    if let Err(e) = parse_args::<EmptyArgs>(args) {
        return e;
    }
    match ctx.app_state.terminal_manager.list_terminals().await {
        Ok(list) => {
            let items: Vec<Value> = list
                .into_iter()
                .filter(|t| !is_internal_agent_terminal(t))
                .map(|t| {
                    json!({
                        "terminalId": t.id,
                        "type": format!("{:?}", t.config.terminal_type),
                        "state": format!("{:?}", t.state),
                        "title": t.title,
                        "sshProfileId": t.config.ssh_profile_id,
                        "createdAt": t.created_at.to_rfc3339(),
                    })
                })
                .collect();
            ToolCallResult::ok_json(json!({ "terminals": items }))
        }
        Err(e) => ToolCallResult::err(format!("Failed to list terminals: {e}")),
    }
}

pub async fn create(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: CreateArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    let target = args.target.as_deref().unwrap_or("local");
    let em = Some(ctx.emitter.clone());

    let res = match target {
        "local" => {
            let req = CreateTerminalRequest {
                config: TerminalConfig {
                    terminal_type: TerminalType::Local,
                    local_config: Some(LocalConfig {
                        shell: args.shell,
                        working_dir: args.working_dir,
                        env_vars: args.env,
                        command: args.command,
                        exit_on_command_end: false,
                        internal_agent: false,
                    }),
                    ssh_profile_id: None,
                    ssh_config_host: None,
                    ssh_config_password: None,
                    terminal_profile_id: args.terminal_profile_id,
                },
                title: args.title,
            };
            ctx.app_state.terminal_manager.create_terminal(req, em).await
        }
        "ssh" => {
            let Some(profile_id) = args.ssh_profile_id else {
                return ToolCallResult::err("sshProfileId is required when target='ssh'");
            };
            ctx.app_state
                .terminal_manager
                .create_ssh_terminal(&ctx.app_state.ssh_service, profile_id, em)
                .await
        }
        "ssh_config" => {
            let Some(host_name) = args.ssh_config_host else {
                return ToolCallResult::err("sshConfigHost is required when target='ssh_config'");
            };
            ctx.app_state
                .terminal_manager
                .create_ssh_config_terminal(host_name, None, args.title, em)
                .await
        }
        other => {
            return ToolCallResult::err(format!(
                "Invalid target '{other}'; expected 'local', 'ssh', or 'ssh_config'"
            ))
        }
    };

    match res {
        Ok(created) => ToolCallResult::ok_json(json!({
            "terminalId": created.terminal_id,
            "state": format!("{:?}", created.info.state),
            "title": created.info.title,
        })),
        Err(e) => ToolCallResult::err(format!("Failed to create terminal: {e}")),
    }
}

pub async fn write(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: WriteArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    if let Err(e) = ensure_mcp_accessible(ctx, &args.terminal_id).await {
        return e;
    }

    if let Err(e) = ctx
        .app_state
        .terminal_manager
        .write_to_terminal(WriteTerminalRequest {
            terminal_id: args.terminal_id.clone(),
            data: args.data,
        })
        .await
    {
        return ToolCallResult::err(format!("Failed to write to terminal: {e}"));
    }

    let wait_ms = args.wait_ms.unwrap_or(0).min(MAX_WAIT_MS);
    if wait_ms > 0 {
        tokio::time::sleep(Duration::from_millis(wait_ms)).await;
        let output = ctx
            .output_buffer
            .snapshot(&args.terminal_id, DEFAULT_WAIT_SNAPSHOT_BYTES, true);
        return ToolCallResult::ok_json(json!({
            "written": true,
            "terminalId": args.terminal_id,
            "output": output,
        }));
    }

    ToolCallResult::ok_json(json!({
        "written": true,
        "terminalId": args.terminal_id,
    }))
}

pub async fn snapshot(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: SnapshotArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    if let Err(e) = ensure_mcp_accessible(ctx, &args.terminal_id).await {
        return e;
    }

    let max_bytes = args
        .max_bytes
        .unwrap_or(DEFAULT_SNAPSHOT_BYTES)
        .clamp(256, MAX_SNAPSHOT_BYTES);
    let strip_ansi = !args.raw.unwrap_or(false);
    let output = ctx
        .output_buffer
        .snapshot(&args.terminal_id, max_bytes, strip_ansi);

    ToolCallResult::ok_json(json!({
        "terminalId": args.terminal_id,
        "output": output,
    }))
}

pub async fn resize(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: ResizeArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };
    if args.cols < 2 || args.rows < 1 {
        return ToolCallResult::err("cols must be >= 2 and rows must be >= 1");
    }

    if let Err(e) = ensure_mcp_accessible(ctx, &args.terminal_id).await {
        return e;
    }

    match ctx
        .app_state
        .terminal_manager
        .resize_terminal(ResizeTerminalRequest {
            terminal_id: args.terminal_id.clone(),
            cols: args.cols,
            rows: args.rows,
        })
        .await
    {
        Ok(()) => ToolCallResult::ok_json(json!({
            "resized": true,
            "terminalId": args.terminal_id,
            "cols": args.cols,
            "rows": args.rows,
        })),
        Err(e) => ToolCallResult::err(format!("Failed to resize terminal: {e}")),
    }
}

pub async fn close(ctx: &McpContext, args: Value) -> ToolCallResult {
    let args: CloseArgs = match parse_args(args) {
        Ok(a) => a,
        Err(e) => return e,
    };

    if let Err(e) = ensure_mcp_accessible(ctx, &args.terminal_id).await {
        return e;
    }

    match ctx
        .app_state
        .terminal_manager
        .close_terminal(args.terminal_id.clone())
        .await
    {
        Ok(()) => {
            ctx.output_buffer.remove(&args.terminal_id);
            ToolCallResult::ok_json(json!({
                "closed": true,
                "terminalId": args.terminal_id,
            }))
        }
        Err(e) => ToolCallResult::err(format!("Failed to close terminal: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::is_internal_agent_terminal;
    use chrono::Utc;
    use kerminal_core::models::terminal::{
        LocalConfig, TerminalConfig, TerminalInfo, TerminalState, TerminalType,
    };

    fn make_terminal_info(
        terminal_type: TerminalType,
        local_config: Option<LocalConfig>,
        title: Option<&str>,
    ) -> TerminalInfo {
        TerminalInfo {
            id: "term-1".to_string(),
            config: TerminalConfig {
                terminal_type,
                local_config,
                ssh_profile_id: None,
                terminal_profile_id: None,
                ssh_config_host: None,
                ssh_config_password: None,
            },
            state: TerminalState::Connected,
            created_at: Utc::now(),
            title: title.map(str::to_string),
        }
    }

    #[test]
    fn internal_agent_flag_identifies_sidecar_only() {
        let sidecar = make_terminal_info(
            TerminalType::Local,
            Some(LocalConfig {
                command: Some("agy".to_string()),
                exit_on_command_end: true,
                internal_agent: true,
                ..Default::default()
            }),
            Some("AI: Antigravity CLI"),
        );
        assert!(is_internal_agent_terminal(&sidecar));

        let user_running_agy = make_terminal_info(
            TerminalType::Local,
            Some(LocalConfig {
                command: Some("agy".to_string()),
                internal_agent: false,
                ..Default::default()
            }),
            Some("AI: Antigravity CLI"),
        );
        assert!(!is_internal_agent_terminal(&user_running_agy));

        let ssh_terminal = make_terminal_info(TerminalType::SSH, None, Some("prod-server"));
        assert!(!is_internal_agent_terminal(&ssh_terminal));
    }
}
