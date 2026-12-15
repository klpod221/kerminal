// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::unix_impl::resolve_ssh_profile;
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::state::AppState;
use std::path::Path;

pub async fn ls(
    state: &AppState,
    profile_query: &str,
    path: Option<&str>,
    json_out: bool,
) -> Result<(), String> {
    let profile = resolve_ssh_profile(state, profile_query).await?;
    let session_id = state
        .sftp_service
        .connect(profile.base.id.clone(), get_default_known_hosts_path())
        .await
        .map_err(|e| format!("Failed to connect SFTP: {e}"))?;

    let target_dir = match path {
        Some(p) if !p.is_empty() => p.to_string(),
        _ => state
            .sftp_service
            .get_home_directory(session_id.clone())
            .await
            .map_err(|e| format!("Failed to resolve home directory: {e}"))?,
    };

    let res = state
        .sftp_service
        .list_directory(session_id.clone(), target_dir)
        .await;
    let _ = state.sftp_service.disconnect(session_id).await;

    let entries = res.map_err(|e| format!("SFTP ls failed: {e}"))?;
    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&entries).unwrap_or_else(|_| "[]".to_string())
        );
        return Ok(());
    }

    for e in entries {
        println!("{:>10}  {:?}  {}", e.size.unwrap_or(0), e.file_type, e.name);
    }
    Ok(())
}

pub async fn cat(state: &AppState, profile_query: &str, path: &str) -> Result<(), String> {
    let profile = resolve_ssh_profile(state, profile_query).await?;
    let session_id = state
        .sftp_service
        .connect(profile.base.id.clone(), get_default_known_hosts_path())
        .await
        .map_err(|e| format!("Failed to connect SFTP: {e}"))?;

    let res = state
        .sftp_service
        .read_file(session_id.clone(), path.to_string())
        .await;
    let _ = state.sftp_service.disconnect(session_id).await;

    let content = res.map_err(|e| format!("SFTP cat failed: {e}"))?;
    print!("{content}");
    Ok(())
}

pub async fn get(
    state: &AppState,
    profile_query: &str,
    remote: &str,
    local: Option<&str>,
) -> Result<(), String> {
    let profile = resolve_ssh_profile(state, profile_query).await?;
    let session_id = state
        .sftp_service
        .connect(profile.base.id.clone(), get_default_known_hosts_path())
        .await
        .map_err(|e| format!("Failed to connect SFTP: {e}"))?;

    let local_path = local
        .map(ToString::to_string)
        .or_else(|| {
            Path::new(remote)
                .file_name()
                .and_then(|n| n.to_str())
                .map(ToString::to_string)
        })
        .ok_or_else(|| "Could not infer local filename; pass [local] explicitly".to_string())?;

    let res = state
        .sftp_service
        .download_file_bytes(session_id.clone(), remote.to_string(), local_path.clone())
        .await;
    let _ = state.sftp_service.disconnect(session_id).await;

    res.map_err(|e| format!("SFTP get failed: {e}"))?;
    println!("Downloaded {} -> {}", remote, local_path);
    Ok(())
}

pub async fn put(
    state: &AppState,
    profile_query: &str,
    local: &str,
    remote: &str,
) -> Result<(), String> {
    if !Path::new(local).is_file() {
        return Err(format!("Local file '{local}' not found"));
    }
    let profile = resolve_ssh_profile(state, profile_query).await?;
    let session_id = state
        .sftp_service
        .connect(profile.base.id.clone(), get_default_known_hosts_path())
        .await
        .map_err(|e| format!("Failed to connect SFTP: {e}"))?;

    let res = state
        .sftp_service
        .upload_file_bytes(session_id.clone(), local.to_string(), remote.to_string())
        .await;
    let _ = state.sftp_service.disconnect(session_id).await;

    res.map_err(|e| format!("SFTP put failed: {e}"))?;
    println!("Uploaded {} -> {}", local, remote);
    Ok(())
}
