// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::core::ssh_host_key::get_default_known_hosts_path;
use crate::services::sftp::SFTPService;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::AsyncReadExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
    pub created: String,
    pub compose_project: Option<String>,
    pub compose_service: Option<String>,
    pub engine: String,
    pub cpu_perc: Option<String>,
    pub mem_usage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerStatInfo {
    pub id: String,
    pub cpu: String,
    pub memory: String,
}

/// Executes a command locally on the host machine.
pub async fn run_local_command(cmd: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    let output = tokio::process::Command::new("cmd")
        .args(["/C", cmd])
        .output()
        .await
        .map_err(|e| format!("Failed to run local command: {}", e))?;

    #[cfg(not(target_os = "windows"))]
    let output = tokio::process::Command::new("sh")
        .args(["-c", cmd])
        .output()
        .await
        .map_err(|e| format!("Failed to run local command: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if output.status.success() {
        Ok(stdout.to_string())
    } else if !stderr.trim().is_empty() {
        Err(stderr.trim().to_string())
    } else if !stdout.trim().is_empty() {
        Err(stdout.trim().to_string())
    } else {
        Err(format!(
            "Command exited with status code {:?}",
            output.status.code()
        ))
    }
}

/// Executes a command remotely over an established SSH session.
pub async fn run_remote_ssh_command(
    sftp_service: &Arc<SFTPService>,
    profile_id: &str,
    cmd: &str,
    wrap_sh: bool,
) -> Result<String, String> {
    let known_hosts_path = get_default_known_hosts_path();
    let session_key = sftp_service
        .connect(profile_id.to_string(), known_hosts_path)
        .await
        .map_err(|e| format!("SSH connection failed: {:?}", e))?;

    let session_data = sftp_service
        .get_session(&session_key)
        .await
        .map_err(|e| format!("Session error: {:?}", e))?;

    let client = session_data.lock().await.client.clone();

    let mut channel = client
        .channel_open_session()
        .await
        .map_err(|e| format!("Channel error: {:?}", e))?;

    let exec_cmd = if wrap_sh {
        format!("sh -c '{}' 2>&1", cmd.replace('\'', "'\\''"))
    } else {
        cmd.to_string()
    };

    channel
        .exec(true, exec_cmd.as_str())
        .await
        .map_err(|e| format!("Exec error: {:?}", e))?;

    let mut stdout = channel.make_reader();
    let mut buffer = Vec::new();
    stdout
        .read_to_end(&mut buffer)
        .await
        .map_err(|e| format!("Read error: {:?}", e))?;

    Ok(String::from_utf8_lossy(&buffer).to_string())
}

/// Validates container IDs strictly against alphanumeric + `[_.-]`.
pub fn is_valid_container_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

/// Extracts `compose_project` and `compose_service` from Docker/Podman labels JSON or CSV string.
pub fn extract_compose_metadata(labels_val: &serde_json::Value) -> (Option<String>, Option<String>) {
    let mut project = None;
    let mut service = None;

    if let Some(map) = labels_val.as_object() {
        for (k, v) in map {
            let v_str = v.as_str().unwrap_or("").to_string();
            if k == "com.docker.compose.project" || k == "io.podman.compose.project" {
                project = Some(v_str);
            } else if k == "com.docker.compose.service" || k == "io.podman.compose.service" {
                service = Some(v_str);
            }
        }
    } else if let Some(raw_str) = labels_val.as_str() {
        for part in raw_str.split(',') {
            if let Some((k, v)) = part.split_once('=') {
                let k_trim = k.trim();
                let v_trim = v.trim().to_string();
                if k_trim == "com.docker.compose.project" || k_trim == "io.podman.compose.project"
                {
                    project = Some(v_trim);
                } else if k_trim == "com.docker.compose.service"
                    || k_trim == "io.podman.compose.service"
                {
                    service = Some(v_trim);
                }
            }
        }
    }

    (project, service)
}

/// Framework-agnostic Docker & Podman container management service.
pub struct DockerService {
    sftp_service: Arc<SFTPService>,
}

impl DockerService {
    pub fn new(sftp_service: Arc<SFTPService>) -> Self {
        Self { sftp_service }
    }

    async fn run_command(&self, profile_id: Option<&str>, cmd: &str) -> Result<String, String> {
        match profile_id {
            Some(pid) if !pid.is_empty() && pid != "local" => {
                run_remote_ssh_command(&self.sftp_service, pid, cmd, true).await
            }
            _ => run_local_command(cmd).await,
        }
    }

    async fn resolve_engine(
        &self,
        profile_id: Option<&str>,
        preferred: Option<&str>,
    ) -> Result<String, String> {
        if let Some(pref) = preferred {
            let p = pref.to_lowercase();
            if p == "docker" || p == "podman" {
                return Ok(p);
            }
        }

        if let Ok(out) = self.run_command(profile_id, "docker --version").await {
            if out.to_lowercase().contains("docker") || out.to_lowercase().contains("version") {
                return Ok("docker".to_string());
            }
        }

        if let Ok(out) = self.run_command(profile_id, "podman --version").await {
            if out.to_lowercase().contains("podman") || out.to_lowercase().contains("version") {
                return Ok("podman".to_string());
            }
        }

        Err("Neither Docker nor Podman is available on the target environment.".to_string())
    }

    pub async fn get_container_list(
        &self,
        profile_id: Option<&str>,
        engine: Option<&str>,
    ) -> Result<Vec<ContainerInfo>, String> {
        let bin = self.resolve_engine(profile_id, engine).await?;
        let cmd = format!("{} ps -a --format '{{{{json .}}}}'", bin);
        let output = self.run_command(profile_id, &cmd).await?;

        let mut containers = Vec::new();
        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
                let id = parsed
                    .get("ID")
                    .or_else(|| parsed.get("Id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let raw_name = parsed
                    .get("Names")
                    .or_else(|| parsed.get("Name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let name = raw_name.trim_start_matches('/').to_string();

                let image = parsed
                    .get("Image")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let state = parsed
                    .get("State")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let status = parsed
                    .get("Status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let ports = parsed
                    .get("Ports")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let created = parsed
                    .get("CreatedAt")
                    .or_else(|| parsed.get("Created"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let labels_val = parsed.get("Labels").unwrap_or(&serde_json::Value::Null);
                let (compose_project, compose_service) = extract_compose_metadata(labels_val);

                containers.push(ContainerInfo {
                    id,
                    name,
                    image,
                    state,
                    status,
                    ports,
                    created,
                    compose_project,
                    compose_service,
                    engine: bin.clone(),
                    cpu_perc: None,
                    mem_usage: None,
                });
            }
        }

        Ok(containers)
    }

    pub async fn execute_container_action(
        &self,
        profile_id: Option<&str>,
        action: &str,
        container_id: &str,
        engine: Option<&str>,
    ) -> Result<(), String> {
        let bin = self.resolve_engine(profile_id, engine).await?;
        if !is_valid_container_id(container_id) {
            return Err("Invalid container ID format.".to_string());
        }

        let cmd = match action {
            "start" => format!("{} start {}", bin, container_id),
            "stop" => format!("{} stop {}", bin, container_id),
            "restart" => format!("{} restart {}", bin, container_id),
            "pause" => format!("{} pause {}", bin, container_id),
            "unpause" => format!("{} unpause {}", bin, container_id),
            "rm" | "delete" => format!("{} rm -f {}", bin, container_id),
            _ => return Err(format!("Unsupported action '{}'", action)),
        };

        self.run_command(profile_id, &cmd).await?;
        Ok(())
    }

    pub async fn get_container_logs(
        &self,
        profile_id: Option<&str>,
        container_id: &str,
        tail: Option<u32>,
        engine: Option<&str>,
    ) -> Result<String, String> {
        let bin = self.resolve_engine(profile_id, engine).await?;
        if !is_valid_container_id(container_id) {
            return Err("Invalid container ID format.".to_string());
        }

        let tail_lines = tail.unwrap_or(200);
        let cmd = format!("{} logs --tail {} {}", bin, tail_lines, container_id);
        self.run_command(profile_id, &cmd).await
    }

    pub async fn get_container_stats(
        &self,
        profile_id: Option<&str>,
        engine: Option<&str>,
    ) -> Result<HashMap<String, ContainerStatInfo>, String> {
        let bin = self.resolve_engine(profile_id, engine).await?;
        let cmd = format!("{} stats --no-stream --format '{{{{json .}}}}'", bin);
        let output = self.run_command(profile_id, &cmd).await?;

        let mut map = HashMap::new();
        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
                let id = parsed
                    .get("ID")
                    .or_else(|| parsed.get("Container"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let cpu = parsed
                    .get("CPUPerc")
                    .and_then(|v| v.as_str())
                    .unwrap_or("0%")
                    .to_string();

                let memory = parsed
                    .get("MemUsage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("0B")
                    .to_string();

                if !id.is_empty() {
                    map.insert(id.clone(), ContainerStatInfo { id, cpu, memory });
                }
            }
        }

        Ok(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_container_ids() {
        assert!(is_valid_container_id("abc123_web-1.prod"));
        assert!(!is_valid_container_id(""));
        assert!(!is_valid_container_id("abc; rm -rf /"));
        assert!(!is_valid_container_id("abc/def"));
    }

    #[test]
    fn extracts_compose_metadata_from_string_and_object() {
        let csv = serde_json::Value::String(
            "com.docker.compose.project=my_stack,com.docker.compose.service=api".to_string(),
        );
        assert_eq!(
            extract_compose_metadata(&csv),
            (Some("my_stack".into()), Some("api".into()))
        );

        let obj = serde_json::json!({
            "io.podman.compose.project": "pod_stack",
            "io.podman.compose.service": "db"
        });
        assert_eq!(
            extract_compose_metadata(&obj),
            (Some("pod_stack".into()), Some("db".into()))
        );
    }
}
