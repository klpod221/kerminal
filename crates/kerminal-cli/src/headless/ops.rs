// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::unix_impl::{resolve_saved_command, resolve_tunnel};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::sync::log::SyncDirection;
use kerminal_core::state::AppState;
use serde_json::json;
use std::process::Command;

pub async fn tunnel_list(state: &AppState, json_out: bool) -> Result<(), String> {
    let tunnels = state
        .tunnel_service
        .get_all_tunnels_with_status()
        .await
        .map_err(|e| format!("Failed to list tunnels: {e}"))?;

    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&tunnels).unwrap_or_else(|_| "[]".to_string())
        );
        return Ok(());
    }

    if tunnels.is_empty() {
        println!("No SSH tunnels configured.");
        return Ok(());
    }

    for item in tunnels {
        let t = &item.tunnel;
        let remote = match (&t.remote_host, t.remote_port) {
            (Some(h), Some(p)) => format!("{h}:{p}"),
            _ => "dynamic".to_string(),
        };
        println!(
            "{:<24} {}:{} -> {:<22} [{:?}]  ({})",
            t.name, t.local_host, t.local_port, remote, item.status, t.base.id
        );
    }
    Ok(())
}

pub async fn tunnel_start(state: &AppState, target: &str) -> Result<(), String> {
    let item = resolve_tunnel(state, target).await?;
    let id = item.tunnel.base.id.clone();

    state
        .tunnel_service
        .start_tunnel(id.clone(), get_default_known_hosts_path())
        .await
        .map_err(|e| format!("Failed to start tunnel '{}': {e}", item.tunnel.name))?;

    println!(
        "Tunnel '{}' running on {}:{} (press Ctrl+C to stop)...",
        item.tunnel.name, item.tunnel.local_host, item.tunnel.local_port
    );

    let _ = tokio::signal::ctrl_c().await;
    println!("\nStopping tunnel '{}'...", item.tunnel.name);
    let _ = state.tunnel_service.stop_tunnel(id).await;
    Ok(())
}

pub async fn cmd_list(state: &AppState, json_out: bool) -> Result<(), String> {
    let cmds = state
        .saved_command_service
        .get_commands()
        .await
        .map_err(|e| format!("Failed to list saved commands: {e}"))?;

    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&cmds).unwrap_or_else(|_| "[]".to_string())
        );
        return Ok(());
    }

    if cmds.is_empty() {
        println!("No saved commands found.");
        return Ok(());
    }

    for c in cmds {
        println!("{:<24} {}  ({})", c.name, c.command, c.base.id);
    }
    Ok(())
}

pub async fn cmd_run(state: &AppState, target: &str) -> Result<i32, String> {
    let cmd = resolve_saved_command(state, target).await?;
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    let status = Command::new(&shell)
        .arg("-c")
        .arg(&cmd.command)
        .status()
        .map_err(|e| format!("Failed to execute '{}': {e}", cmd.name))?;
    Ok(status.code().unwrap_or(1))
}

pub async fn sync_status(state: &AppState, json_out: bool) -> Result<(), String> {
    let stats = state.sync_service.get_statistics().await;
    let databases = state
        .external_db_service
        .get_external_databases()
        .await
        .map_err(|e| format!("Failed to load external databases: {e}"))?;

    if json_out {
        let out = json!({
            "statistics": stats,
            "databases": databases.iter().map(|d| json!({
                "id": d.base.id,
                "name": d.name,
                "dbType": format!("{:?}", d.db_type),
                "isActive": d.is_active,
            })).collect::<Vec<_>>(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".to_string())
        );
        return Ok(());
    }

    if databases.is_empty() {
        println!("No external sync databases configured.");
        return Ok(());
    }

    for d in databases {
        println!(
            "{:<24} {:?}  active={}  ({})",
            d.name, d.db_type, d.is_active, d.base.id
        );
    }
    Ok(())
}

pub async fn sync_run(
    state: &AppState,
    database_id: Option<&str>,
    direction: Option<&str>,
) -> Result<(), String> {
    let db_id = match database_id {
        Some(id) => id.to_string(),
        None => {
            let dbs = state
                .external_db_service
                .get_external_databases()
                .await
                .map_err(|e| format!("Failed to load external databases: {e}"))?;
            let active: Vec<_> = dbs.into_iter().filter(|d| d.is_active).collect();
            if active.len() == 1 {
                active[0].base.id.clone()
            } else if active.is_empty() {
                return Err("No active external sync databases found.".to_string());
            } else {
                return Err(
                    "Multiple active sync databases found; pass [db_id] explicitly.".to_string(),
                );
            }
        }
    };

    let dir = match direction {
        Some("both") | Some("bidirectional") | None => SyncDirection::Bidirectional,
        Some("push") => SyncDirection::Push,
        Some("pull") => SyncDirection::Pull,
        Some(other) => {
            return Err(format!(
                "Invalid sync direction '{other}'; expected push, pull, or both."
            ))
        }
    };

    let res = state
        .sync_service
        .sync(&db_id, dir)
        .await
        .map_err(|e| format!("Sync failed: {e}"))?;
    println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
    Ok(())
}
