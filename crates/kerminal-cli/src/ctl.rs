// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synchronous `kerminal ctl` CLI client for controlling a running Kerminal instance.

use crate::ipc::{resolve_socket_path, send_request, BOUND_TERMINAL_ENV};
use serde_json::{json, Map, Value};
use std::path::Path;

const HELP_TEXT: &str = "\
Kerminal Direct Control (`kerminal ctl`)
Uses $KERMINAL_IPC_SOCKET and defaults --id to $KERMINAL_BOUND_TERMINAL_ID.

TERMINALS
  kerminal ctl tabs [--json]
  kerminal ctl snapshot [--id <tid>] [--bytes <n>] [--raw]
  kerminal ctl send [--id <tid>] [--enter] [--wait-ms <ms>] <text...>
  kerminal ctl create [--title <t>] [--cwd <dir>] [--cmd <cmd>] [--ssh <profile_id>]
  kerminal ctl resize [--id <tid>] <cols> <rows>
  kerminal ctl close [--id <tid>]
  kerminal ctl profiles [--json]

SSH & MANAGEMENT
  kerminal ctl ssh-list [--json]
  kerminal ctl ssh-groups [--json]
  kerminal ctl ssh-keys [--json]
  kerminal ctl ssh-exec <profile_id> <command...>
  kerminal ctl ssh-upsert --name <n> --host <h> --user <u> [--id <id>] [--port <p>] [--auth <method>] [--key-id <kid>] [--password <pw>] [--group-id <gid>] [--color <hex>] [--desc <d>] [--cwd <dir>]
  kerminal ctl ssh-delete <profile_id>
  kerminal ctl ssh-group-upsert --name <n> [--id <id>] [--desc <d>] [--color <hex>]

TUNNELS, SAVED COMMANDS & SYNC
  kerminal ctl tunnel list [--json]
  kerminal ctl tunnel <start|stop|delete> <tunnel_id>
  kerminal ctl tunnel create --name <n> --profile <pid> --type <local|remote|dynamic> --local-port <p> [--local-host <h>] [--remote-host <h>] [--remote-port <p>] [--desc <d>] [--auto-start]
  kerminal ctl saved-cmd list [--json]
  kerminal ctl saved-cmd upsert --name <n> --cmd <c> [--id <id>] [--group-id <gid>] [--desc <d>] [--tags <t>] [--favorite]
  kerminal ctl saved-cmd delete <id>
  kerminal ctl history [--id <tid>] <query...>
  kerminal ctl sync status [--json]
  kerminal ctl sync trigger <database_id> [--direction <push|pull|both>]

SFTP
  kerminal ctl sftp ls <profile_id> [path]
  kerminal ctl sftp stat <profile_id> <path>
  kerminal ctl sftp read <profile_id> <path> [--bytes <n>]
  kerminal ctl sftp write <profile_id> <path> <content>
  kerminal ctl sftp mkdir <profile_id> <path>
  kerminal ctl sftp mv <profile_id> <old_path> <new_path>
  kerminal ctl sftp rm <profile_id> <path> [--recursive]
  kerminal ctl sftp transfer <upload|download|status|cancel> ...

RAW TOOL CALL
  kerminal ctl call <tool_name> [json_args]
";

/// Entry point for `kerminal ctl <args...>`. Returns a process exit code.
pub fn run(args: &[String]) -> i32 {
    let socket = resolve_socket_path();
    run_with_socket(&socket, args)
}

pub fn run_with_socket(socket_path: &Path, args: &[String]) -> i32 {
    match execute(socket_path, args) {
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
            0
        }
        Err(err) => {
            eprintln!("kerminal ctl: {err}");
            1
        }
    }
}

fn execute(socket_path: &Path, args: &[String]) -> Result<String, String> {
    if args.is_empty() || matches!(args[0].as_str(), "help" | "--help" | "-h") {
        return Ok(HELP_TEXT.trim_end().to_string());
    }

    let sub = args[0].as_str();
    let rest = &args[1..];

    let (tool, payload, json_out) = build_tool_call(sub, rest)?;
    if sub == "help" {
        return Ok(HELP_TEXT.trim_end().to_string());
    }

    let resp = send_request(socket_path, &tool, payload)?;
    if !resp.ok {
        return Err(resp.error.unwrap_or_else(|| "Unknown IPC error".to_string()));
    }

    let raw_text = resp.text.unwrap_or_default();
    if json_out {
        return Ok(raw_text);
    }

    Ok(format_output(sub, &raw_text))
}

fn build_tool_call(sub: &str, args: &[String]) -> Result<(String, Value, bool), String> {
    match sub {
        "tabs" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("terminal_list".to_string(), json!({}), json_out))
        }
        "snapshot" => {
            let mut tid: Option<String> = None;
            let mut max_bytes: Option<usize> = None;
            let mut raw = false;
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--id" => {
                        i += 1;
                        tid = Some(require_arg(args, i, "--id")?);
                    }
                    "--bytes" => {
                        i += 1;
                        let val = require_arg(args, i, "--bytes")?;
                        max_bytes = Some(
                            val.parse::<usize>()
                                .map_err(|_| format!("Invalid --bytes value: {val}"))?,
                        );
                    }
                    "--raw" => raw = true,
                    other => return Err(format!("Unknown flag for snapshot: {other}")),
                }
                i += 1;
            }
            let terminal_id = resolve_terminal_id(tid)?;
            let mut map = Map::new();
            map.insert("terminalId".to_string(), json!(terminal_id));
            if let Some(b) = max_bytes {
                map.insert("maxBytes".to_string(), json!(b));
            }
            if raw {
                map.insert("raw".to_string(), json!(true));
            }
            Ok(("terminal_snapshot".to_string(), Value::Object(map), false))
        }
        "send" => {
            let mut tid: Option<String> = None;
            let mut enter = false;
            let mut wait_ms: Option<u64> = None;
            let mut text_parts: Vec<String> = Vec::new();
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--id" => {
                        i += 1;
                        tid = Some(require_arg(args, i, "--id")?);
                    }
                    "--enter" => enter = true,
                    "--wait-ms" => {
                        i += 1;
                        let val = require_arg(args, i, "--wait-ms")?;
                        wait_ms = Some(
                            val.parse::<u64>()
                                .map_err(|_| format!("Invalid --wait-ms value: {val}"))?,
                        );
                    }
                    other => text_parts.push(other.to_string()),
                }
                i += 1;
            }
            if text_parts.is_empty() && !enter {
                return Err("Usage: kerminal ctl send [--id <tid>] [--enter] <text>".to_string());
            }
            let terminal_id = resolve_terminal_id(tid)?;
            let mut data = text_parts.join(" ");
            if enter {
                data.push('\r');
            }
            let mut map = Map::new();
            map.insert("terminalId".to_string(), json!(terminal_id));
            map.insert("data".to_string(), json!(data));
            if let Some(w) = wait_ms {
                map.insert("waitMs".to_string(), json!(w));
            }
            Ok(("terminal_write".to_string(), Value::Object(map), false))
        }
        "create" => {
            let mut map = Map::new();
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--title" => {
                        i += 1;
                        map.insert("title".to_string(), json!(require_arg(args, i, "--title")?));
                    }
                    "--cwd" => {
                        i += 1;
                        map.insert(
                            "workingDir".to_string(),
                            json!(require_arg(args, i, "--cwd")?),
                        );
                    }
                    "--cmd" => {
                        i += 1;
                        map.insert("command".to_string(), json!(require_arg(args, i, "--cmd")?));
                    }
                    "--ssh" => {
                        i += 1;
                        map.insert("target".to_string(), json!("ssh"));
                        map.insert(
                            "sshProfileId".to_string(),
                            json!(require_arg(args, i, "--ssh")?),
                        );
                    }
                    other => return Err(format!("Unknown flag for create: {other}")),
                }
                i += 1;
            }
            Ok(("terminal_create".to_string(), Value::Object(map), true))
        }
        "close" => {
            let mut tid: Option<String> = None;
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--id" => {
                        i += 1;
                        tid = Some(require_arg(args, i, "--id")?);
                    }
                    other => tid = Some(other.to_string()),
                }
                i += 1;
            }
            let terminal_id = resolve_terminal_id(tid)?;
            Ok((
                "terminal_close".to_string(),
                json!({ "terminalId": terminal_id }),
                false,
            ))
        }
        "resize" => {
            let mut tid: Option<String> = None;
            let mut nums: Vec<u16> = Vec::new();
            let mut i = 0;
            while i < args.len() {
                if args[i] == "--id" {
                    i += 1;
                    tid = Some(require_arg(args, i, "--id")?);
                } else {
                    let val = args[i]
                        .parse::<u16>()
                        .map_err(|_| format!("Invalid dimension '{}'", args[i]))?;
                    nums.push(val);
                }
                i += 1;
            }
            if nums.len() != 2 {
                return Err("Usage: kerminal ctl resize [--id <tid>] <cols> <rows>".to_string());
            }
            let terminal_id = resolve_terminal_id(tid)?;
            Ok((
                "terminal_resize".to_string(),
                json!({ "terminalId": terminal_id, "cols": nums[0], "rows": nums[1] }),
                false,
            ))
        }
        "profiles" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("terminal_profile_list".to_string(), json!({}), json_out))
        }
        "ssh-list" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("ssh_profile_list".to_string(), json!({}), json_out))
        }
        "ssh-groups" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("ssh_group_list".to_string(), json!({}), json_out))
        }
        "ssh-keys" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("ssh_key_list".to_string(), json!({}), json_out))
        }
        "ssh-upsert" => parse_ssh_upsert(args),
        "ssh-delete" => {
            let id = args
                .first()
                .ok_or_else(|| "Usage: kerminal ctl ssh-delete <profile_id>".to_string())?;
            Ok(("ssh_profile_delete".to_string(), json!({ "id": id }), false))
        }
        "ssh-group-upsert" => parse_ssh_group_upsert(args),
        "ssh-exec" => {
            if args.len() < 2 {
                return Err("Usage: kerminal ctl ssh-exec <profile_id> <command...>".to_string());
            }
            let profile_id = &args[0];
            let command = args[1..].join(" ");
            Ok((
                "ssh_exec".to_string(),
                json!({ "profileId": profile_id, "command": command }),
                false,
            ))
        }
        "tunnel" => parse_tunnel(args),
        "saved-cmd" => parse_saved_cmd(args),
        "sync" => parse_sync(args),
        "history" => {
            let mut tid: Option<String> = None;
            let mut query_parts: Vec<String> = Vec::new();
            let mut i = 0;
            while i < args.len() {
                if args[i] == "--id" {
                    i += 1;
                    tid = Some(require_arg(args, i, "--id")?);
                } else {
                    query_parts.push(args[i].clone());
                }
                i += 1;
            }
            if query_parts.is_empty() {
                return Err("Usage: kerminal ctl history [--id <tid>] <query>".to_string());
            }
            let terminal_id = resolve_terminal_id(tid)?;
            Ok((
                "history_search".to_string(),
                json!({ "terminalId": terminal_id, "query": query_parts.join(" ") }),
                false,
            ))
        }
        "sftp" => parse_sftp(args),
        "call" => {
            if args.is_empty() {
                return Err("Usage: kerminal ctl call <tool_name> [json_args]".to_string());
            }
            let tool = args[0].clone();
            let payload = if args.len() > 1 {
                let raw = args[1..].join(" ");
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("Invalid JSON args: {e}"))?
            } else {
                json!({})
            };
            Ok((tool, payload, true))
        }
        other => Err(format!(
            "Unknown subcommand '{other}'. Run `kerminal ctl help` for usage."
        )),
    }
}

fn parse_tunnel(args: &[String]) -> Result<(String, Value, bool), String> {
    if args.is_empty() {
        return Err("Usage: kerminal ctl tunnel <list|start|stop|create|delete> ...".to_string());
    }
    match args[0].as_str() {
        "list" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("tunnel_list".to_string(), json!({}), json_out))
        }
        "start" => {
            let id = args
                .get(1)
                .ok_or_else(|| "Usage: kerminal ctl tunnel start <tunnel_id>".to_string())?;
            Ok(("tunnel_start".to_string(), json!({ "id": id }), false))
        }
        "stop" => {
            let id = args
                .get(1)
                .ok_or_else(|| "Usage: kerminal ctl tunnel stop <tunnel_id>".to_string())?;
            Ok(("tunnel_stop".to_string(), json!({ "id": id }), false))
        }
        "delete" => {
            let id = args
                .get(1)
                .ok_or_else(|| "Usage: kerminal ctl tunnel delete <tunnel_id>".to_string())?;
            Ok(("tunnel_delete".to_string(), json!({ "id": id }), false))
        }
        "create" => {
            let mut map = Map::new();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--name" => {
                        i += 1;
                        map.insert("name".to_string(), json!(require_arg(args, i, "--name")?));
                    }
                    "--profile" => {
                        i += 1;
                        map.insert(
                            "profileId".to_string(),
                            json!(require_arg(args, i, "--profile")?),
                        );
                    }
                    "--type" => {
                        i += 1;
                        map.insert(
                            "tunnelType".to_string(),
                            json!(require_arg(args, i, "--type")?),
                        );
                    }
                    "--local-host" => {
                        i += 1;
                        map.insert(
                            "localHost".to_string(),
                            json!(require_arg(args, i, "--local-host")?),
                        );
                    }
                    "--local-port" => {
                        i += 1;
                        let p = require_arg(args, i, "--local-port")?
                            .parse::<u16>()
                            .map_err(|_| "Invalid --local-port".to_string())?;
                        map.insert("localPort".to_string(), json!(p));
                    }
                    "--remote-host" => {
                        i += 1;
                        map.insert(
                            "remoteHost".to_string(),
                            json!(require_arg(args, i, "--remote-host")?),
                        );
                    }
                    "--remote-port" => {
                        i += 1;
                        let p = require_arg(args, i, "--remote-port")?
                            .parse::<u16>()
                            .map_err(|_| "Invalid --remote-port".to_string())?;
                        map.insert("remotePort".to_string(), json!(p));
                    }
                    "--desc" => {
                        i += 1;
                        map.insert(
                            "description".to_string(),
                            json!(require_arg(args, i, "--desc")?),
                        );
                    }
                    "--auto-start" => {
                        map.insert("autoStart".to_string(), json!(true));
                    }
                    other => return Err(format!("Unknown flag for tunnel create: {other}")),
                }
                i += 1;
            }
            if !map.contains_key("name")
                || !map.contains_key("profileId")
                || !map.contains_key("tunnelType")
                || !map.contains_key("localPort")
            {
                return Err(
                    "Usage: kerminal ctl tunnel create --name <n> --profile <pid> --type <local|remote|dynamic> --local-port <p>".to_string(),
                );
            }
            Ok(("tunnel_create".to_string(), Value::Object(map), true))
        }
        other => Err(format!("Unknown tunnel action '{other}'")),
    }
}

fn parse_ssh_upsert(args: &[String]) -> Result<(String, Value, bool), String> {
    let mut map = Map::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--id" => {
                i += 1;
                map.insert("id".to_string(), json!(require_arg(args, i, "--id")?));
            }
            "--name" => {
                i += 1;
                map.insert("name".to_string(), json!(require_arg(args, i, "--name")?));
            }
            "--host" => {
                i += 1;
                map.insert("host".to_string(), json!(require_arg(args, i, "--host")?));
            }
            "--user" => {
                i += 1;
                map.insert(
                    "username".to_string(),
                    json!(require_arg(args, i, "--user")?),
                );
            }
            "--port" => {
                i += 1;
                let p = require_arg(args, i, "--port")?
                    .parse::<u16>()
                    .map_err(|_| "Invalid --port".to_string())?;
                map.insert("port".to_string(), json!(p));
            }
            "--auth" => {
                i += 1;
                map.insert(
                    "authMethod".to_string(),
                    json!(require_arg(args, i, "--auth")?),
                );
            }
            "--key-id" => {
                i += 1;
                map.insert(
                    "keyId".to_string(),
                    json!(require_arg(args, i, "--key-id")?),
                );
            }
            "--password" => {
                i += 1;
                map.insert(
                    "password".to_string(),
                    json!(require_arg(args, i, "--password")?),
                );
            }
            "--group-id" => {
                i += 1;
                map.insert(
                    "groupId".to_string(),
                    json!(require_arg(args, i, "--group-id")?),
                );
            }
            "--color" => {
                i += 1;
                map.insert(
                    "color".to_string(),
                    json!(require_arg(args, i, "--color")?),
                );
            }
            "--desc" => {
                i += 1;
                map.insert(
                    "description".to_string(),
                    json!(require_arg(args, i, "--desc")?),
                );
            }
            "--cwd" => {
                i += 1;
                map.insert(
                    "workingDir".to_string(),
                    json!(require_arg(args, i, "--cwd")?),
                );
            }
            other => return Err(format!("Unknown flag for ssh-upsert: {other}")),
        }
        i += 1;
    }
    if !map.contains_key("name") || !map.contains_key("host") || !map.contains_key("username") {
        return Err(
            "Usage: kerminal ctl ssh-upsert --name <n> --host <h> --user <u> [...]".to_string(),
        );
    }
    Ok(("ssh_profile_upsert".to_string(), Value::Object(map), true))
}

fn parse_ssh_group_upsert(args: &[String]) -> Result<(String, Value, bool), String> {
    let mut map = Map::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--id" => {
                i += 1;
                map.insert("id".to_string(), json!(require_arg(args, i, "--id")?));
            }
            "--name" => {
                i += 1;
                map.insert("name".to_string(), json!(require_arg(args, i, "--name")?));
            }
            "--desc" => {
                i += 1;
                map.insert(
                    "description".to_string(),
                    json!(require_arg(args, i, "--desc")?),
                );
            }
            "--color" => {
                i += 1;
                map.insert(
                    "color".to_string(),
                    json!(require_arg(args, i, "--color")?),
                );
            }
            other => return Err(format!("Unknown flag for ssh-group-upsert: {other}")),
        }
        i += 1;
    }
    if !map.contains_key("name") {
        return Err(
            "Usage: kerminal ctl ssh-group-upsert --name <n> [--id <id>] [--desc <d>] [--color <hex>]"
                .to_string(),
        );
    }
    Ok(("ssh_group_upsert".to_string(), Value::Object(map), true))
}

fn parse_saved_cmd(args: &[String]) -> Result<(String, Value, bool), String> {
    if args.is_empty() {
        return Err("Usage: kerminal ctl saved-cmd <list|upsert|delete> ...".to_string());
    }
    match args[0].as_str() {
        "list" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("saved_command_list".to_string(), json!({}), json_out))
        }
        "delete" => {
            let id = args
                .get(1)
                .ok_or_else(|| "Usage: kerminal ctl saved-cmd delete <id>".to_string())?;
            Ok(("saved_command_delete".to_string(), json!({ "id": id }), false))
        }
        "upsert" => {
            let mut map = Map::new();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--id" => {
                        i += 1;
                        map.insert("id".to_string(), json!(require_arg(args, i, "--id")?));
                    }
                    "--name" => {
                        i += 1;
                        map.insert("name".to_string(), json!(require_arg(args, i, "--name")?));
                    }
                    "--cmd" => {
                        i += 1;
                        map.insert(
                            "command".to_string(),
                            json!(require_arg(args, i, "--cmd")?),
                        );
                    }
                    "--group-id" => {
                        i += 1;
                        map.insert(
                            "groupId".to_string(),
                            json!(require_arg(args, i, "--group-id")?),
                        );
                    }
                    "--desc" => {
                        i += 1;
                        map.insert(
                            "description".to_string(),
                            json!(require_arg(args, i, "--desc")?),
                        );
                    }
                    "--tags" => {
                        i += 1;
                        map.insert("tags".to_string(), json!(require_arg(args, i, "--tags")?));
                    }
                    "--favorite" => {
                        map.insert("isFavorite".to_string(), json!(true));
                    }
                    other => return Err(format!("Unknown flag for saved-cmd upsert: {other}")),
                }
                i += 1;
            }
            if !map.contains_key("name") || !map.contains_key("command") {
                return Err(
                    "Usage: kerminal ctl saved-cmd upsert --name <n> --cmd <c> [...]".to_string(),
                );
            }
            Ok(("saved_command_upsert".to_string(), Value::Object(map), true))
        }
        other => Err(format!("Unknown saved-cmd action '{other}'")),
    }
}

fn parse_sync(args: &[String]) -> Result<(String, Value, bool), String> {
    if args.is_empty() {
        return Err("Usage: kerminal ctl sync <status|trigger> ...".to_string());
    }
    match args[0].as_str() {
        "status" => {
            let json_out = args.iter().any(|a| a == "--json");
            Ok(("sync_status".to_string(), json!({}), json_out))
        }
        "trigger" => {
            let db_id = args.get(1).ok_or_else(|| {
                "Usage: kerminal ctl sync trigger <database_id> [--direction <push|pull|both>]"
                    .to_string()
            })?;
            let mut map = Map::new();
            map.insert("databaseId".to_string(), json!(db_id));
            if args.get(2).map(String::as_str) == Some("--direction") {
                let dir = require_arg(args, 3, "--direction")?;
                map.insert("direction".to_string(), json!(dir));
            }
            Ok(("sync_trigger".to_string(), Value::Object(map), true))
        }
        other => Err(format!("Unknown sync action '{other}'")),
    }
}

fn parse_sftp(args: &[String]) -> Result<(String, Value, bool), String> {
    if args.is_empty() {
        return Err("Usage: kerminal ctl sftp <ls|stat|read|write|mkdir|rm> ...".to_string());
    }
    match args[0].as_str() {
        "ls" => {
            let profile_id = args
                .get(1)
                .ok_or_else(|| "Usage: kerminal ctl sftp ls <profile_id> [path]".to_string())?;
            let mut map = Map::new();
            map.insert("profileId".to_string(), json!(profile_id));
            if let Some(p) = args.get(2) {
                map.insert("path".to_string(), json!(p));
            }
            Ok(("sftp_list".to_string(), Value::Object(map), false))
        }
        "stat" => {
            let (pid, path) = require_pair(args, "stat")?;
            Ok((
                "sftp_stat".to_string(),
                json!({ "profileId": pid, "path": path }),
                false,
            ))
        }
        "read" => {
            let (pid, path) = require_pair(args, "read")?;
            let mut map = Map::new();
            map.insert("profileId".to_string(), json!(pid));
            map.insert("path".to_string(), json!(path));
            if args.get(3).map(String::as_str) == Some("--bytes") {
                if let Some(val) = args.get(4) {
                    let b = val
                        .parse::<usize>()
                        .map_err(|_| format!("Invalid --bytes value: {val}"))?;
                    map.insert("maxBytes".to_string(), json!(b));
                }
            }
            Ok(("sftp_read_file".to_string(), Value::Object(map), false))
        }
        "write" => {
            if args.len() < 4 {
                return Err(
                    "Usage: kerminal ctl sftp write <profile_id> <path> <content>".to_string(),
                );
            }
            Ok((
                "sftp_write_file".to_string(),
                json!({
                    "profileId": args[1],
                    "path": args[2],
                    "content": args[3..].join(" "),
                }),
                false,
            ))
        }
        "mkdir" => {
            let (pid, path) = require_pair(args, "mkdir")?;
            Ok((
                "sftp_mkdir".to_string(),
                json!({ "profileId": pid, "path": path }),
                false,
            ))
        }
        "mv" => {
            if args.len() < 4 {
                return Err(
                    "Usage: kerminal ctl sftp mv <profile_id> <old_path> <new_path>".to_string(),
                );
            }
            Ok((
                "sftp_rename".to_string(),
                json!({ "profileId": args[1], "oldPath": args[2], "newPath": args[3] }),
                false,
            ))
        }
        "rm" => {
            let (pid, path) = require_pair(args, "rm")?;
            let recursive = args.iter().any(|a| a == "--recursive");
            Ok((
                "sftp_delete".to_string(),
                json!({ "profileId": pid, "path": path, "recursive": recursive }),
                false,
            ))
        }
        "transfer" => {
            let action = args.get(1).ok_or_else(|| {
                "Usage: kerminal ctl sftp transfer <upload|download|status|cancel> ...".to_string()
            })?;
            let mut map = Map::new();
            map.insert("action".to_string(), json!(action));
            match action.as_str() {
                "upload" | "download" => {
                    if args.len() < 5 {
                        return Err(format!(
                            "Usage: kerminal ctl sftp transfer {action} <profile_id> <local_path> <remote_path>"
                        ));
                    }
                    map.insert("profileId".to_string(), json!(args[2]));
                    map.insert("localPath".to_string(), json!(args[3]));
                    map.insert("remotePath".to_string(), json!(args[4]));
                }
                "status" | "cancel" => {
                    if let Some(tid) = args.get(2) {
                        map.insert("transferId".to_string(), json!(tid));
                    }
                }
                other => return Err(format!("Unknown transfer action '{other}'")),
            }
            Ok(("sftp_transfer".to_string(), Value::Object(map), true))
        }
        other => Err(format!("Unknown sftp action '{other}'")),
    }
}

fn require_pair<'a>(args: &'a [String], sub: &str) -> Result<(&'a str, &'a str), String> {
    if args.len() < 3 {
        return Err(format!(
            "Usage: kerminal ctl sftp {sub} <profile_id> <path>"
        ));
    }
    Ok((args[1].as_str(), args[2].as_str()))
}

fn require_arg(args: &[String], index: usize, flag: &str) -> Result<String, String> {
    args.get(index)
        .cloned()
        .ok_or_else(|| format!("Missing value for {flag}"))
}

fn resolve_terminal_id(explicit: Option<String>) -> Result<String, String> {
    if let Some(id) = explicit {
        if !id.trim().is_empty() {
            return Ok(id);
        }
    }
    if let Ok(env_id) = std::env::var(BOUND_TERMINAL_ENV) {
        if !env_id.trim().is_empty() {
            return Ok(env_id);
        }
    }
    Err("Missing terminal id. Pass --id <tid> or set KERMINAL_BOUND_TERMINAL_ID.".to_string())
}

fn format_output(sub: &str, raw_text: &str) -> String {
    let Ok(val) = serde_json::from_str::<Value>(raw_text) else {
        return raw_text.to_string();
    };

    match sub {
        "tabs" => {
            let Some(arr) = val.get("terminals").and_then(Value::as_array) else {
                return raw_text.to_string();
            };
            if arr.is_empty() {
                return "No active terminals.".to_string();
            }
            arr.iter()
                .map(|t| {
                    let id = t.get("terminalId").and_then(Value::as_str).unwrap_or("-");
                    let kind = t.get("type").and_then(Value::as_str).unwrap_or("-");
                    let title = t.get("title").and_then(Value::as_str).unwrap_or("");
                    let state = t.get("state").and_then(Value::as_str).unwrap_or("-");
                    format!("{id}\t{kind}\t{state}\t{title}")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        "snapshot" => val
            .get("output")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| raw_text.to_string()),
        "ssh-list" => {
            let Some(arr) = val.get("profiles").and_then(Value::as_array) else {
                return raw_text.to_string();
            };
            if arr.is_empty() {
                return "No SSH profiles.".to_string();
            }
            arr.iter()
                .map(|p| {
                    let id = p.get("id").and_then(Value::as_str).unwrap_or("-");
                    let name = p.get("name").and_then(Value::as_str).unwrap_or("-");
                    let user = p.get("username").and_then(Value::as_str).unwrap_or("-");
                    let host = p.get("host").and_then(Value::as_str).unwrap_or("-");
                    let port = p.get("port").and_then(Value::as_u64).unwrap_or(22);
                    format!("{id}\t{name}\t{user}@{host}:{port}")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        "ssh-exec" => {
            let code = val.get("exitCode").and_then(Value::as_i64).unwrap_or(0);
            let stdout = val.get("stdout").and_then(Value::as_str).unwrap_or("");
            let stderr = val.get("stderr").and_then(Value::as_str).unwrap_or("");
            let mut out = String::new();
            if !stdout.is_empty() {
                out.push_str(stdout);
            }
            if !stderr.is_empty() {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str("[stderr]\n");
                out.push_str(stderr);
            }
            if code != 0 {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&format!("[exit {code}]"));
            }
            out
        }
        _ => raw_text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tabs_snapshot_and_send_commands() {
        let (tool, args, json_out) = build_tool_call("tabs", &[]).unwrap();
        assert_eq!(tool, "terminal_list");
        assert_eq!(args, json!({}));
        assert!(!json_out);

        let (tool, args, _) = build_tool_call(
            "snapshot",
            &[
                "--id".into(),
                "t-1".into(),
                "--bytes".into(),
                "2048".into(),
                "--raw".into(),
            ],
        )
        .unwrap();
        assert_eq!(tool, "terminal_snapshot");
        assert_eq!(
            args,
            json!({ "terminalId": "t-1", "maxBytes": 2048, "raw": true })
        );

        let (tool, args, _) = build_tool_call(
            "send",
            &["--id".into(), "t-2".into(), "--enter".into(), "ls -la".into()],
        )
        .unwrap();
        assert_eq!(tool, "terminal_write");
        assert_eq!(args, json!({ "terminalId": "t-2", "data": "ls -la\r" }));
    }

    #[test]
    fn formats_tabs_and_snapshot_as_plain_text() {
        let tabs_json = json!({
            "terminals": [
                { "terminalId": "t1", "type": "SSH", "state": "Connected", "title": "prod" }
            ]
        })
        .to_string();
        assert_eq!(format_output("tabs", &tabs_json), "t1\tSSH\tConnected\tprod");

        let snap_json = json!({ "output": "hello\nworld" }).to_string();
        assert_eq!(format_output("snapshot", &snap_json), "hello\nworld");
    }

    #[test]
    fn parses_management_and_extra_commands() {
        let (tool, args, _) = build_tool_call(
            "ssh-upsert",
            &[
                "--name".into(),
                "prod".into(),
                "--host".into(),
                "10.0.0.1".into(),
                "--user".into(),
                "root".into(),
                "--port".into(),
                "2222".into(),
            ],
        )
        .unwrap();
        assert_eq!(tool, "ssh_profile_upsert");
        assert_eq!(args["port"], 2222);

        let (tool, args, _) = build_tool_call(
            "tunnel",
            &[
                "create".into(),
                "--name".into(),
                "db".into(),
                "--profile".into(),
                "p1".into(),
                "--type".into(),
                "local".into(),
                "--local-port".into(),
                "5432".into(),
            ],
        )
        .unwrap();
        assert_eq!(tool, "tunnel_create");
        assert_eq!(args["localPort"], 5432);

        let (tool, args, _) =
            build_tool_call("sync", &["trigger".into(), "db-1".into()]).unwrap();
        assert_eq!(tool, "sync_trigger");
        assert_eq!(args["databaseId"], "db-1");
    }
}
