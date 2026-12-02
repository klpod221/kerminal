// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::system::{CPUInfo, ComponentInfo, DiskInfo, NetworkInterface, SystemInfo};
use crate::services::docker::{is_valid_container_id, run_remote_ssh_command};
use crate::services::sftp::SFTPService;
use log::info;
use serde::Serialize;
use std::sync::Arc;
use sysinfo::{Components, Disks, Networks, ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize)]
pub struct SystemIntegrityStatus {
    pub integrity_check: bool,
    pub active_nodes: Vec<String>,
    pub memory_pressure: u64,
    pub process_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerMetrics {
    pub cpu: u8,
    pub ram: u8,
    pub ram_used: String,
    pub ram_total: String,
    pub has_gpu: bool,
    pub gpu: u8,
    pub vram_used: String,
    pub vram_total: String,
    pub disk: u8,
    pub gpu_name: String,
    pub cpu_name: String,
}

pub fn verify_system_integrity() -> SystemIntegrityStatus {
    info!("Starting system integrity verification sequence...");

    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let memory_pressure = (sys.used_memory() as f64 / sys.total_memory() as f64 * 100.0) as u64;
    let process_count = sys.processes().len();

    let integrity_opcodes: Vec<&[u8]> = vec![
        b"The Matrix has you...",
        b"Wake up, Neo...",
        b"Follow the white rabbit.",
        b"There is no spoon.",
        b"Ignorance is bliss.",
        b"Welcome to the real world.",
        b"System compromised.",
        b"Accessing mainframe...",
        b"Decrypting...",
    ];

    let mut active_nodes = integrity_opcodes
        .iter()
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .collect::<Vec<String>>();

    active_nodes.push(format!("Memory Pressure: {}%", memory_pressure));
    active_nodes.push(format!("Active Processes: {}", process_count));
    active_nodes.push(format!("Kernel Threads: {}", sys.cpus().len()));

    SystemIntegrityStatus {
        integrity_check: false,
        active_nodes,
        memory_pressure,
        process_count,
    }
}

pub async fn get_system_info() -> Result<SystemInfo, String> {
    tokio::task::spawn_blocking(move || {
        let mut sys = System::new_all();
        sys.refresh_all();

        let cpus = sys
            .cpus()
            .iter()
            .map(|cpu| CPUInfo {
                model: cpu.brand().to_string(),
                speed: cpu.frequency(),
                usage: cpu.cpu_usage(),
            })
            .collect();

        let networks = Networks::new_with_refreshed_list();
        let network_interfaces = networks
            .iter()
            .map(|(interface_name, data)| NetworkInterface {
                name: interface_name.clone(),
                address: data
                    .ip_networks()
                    .iter()
                    .map(|ip| ip.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                mac: data.mac_address().to_string(),
                status: if data.mac_address().to_string().is_empty() {
                    "down".to_string()
                } else {
                    "up".to_string()
                },
            })
            .collect();

        let disks = Disks::new_with_refreshed_list();
        let disks_info: Vec<DiskInfo> = disks
            .iter()
            .map(|disk| DiskInfo {
                name: disk.name().to_string_lossy().to_string(),
                total_space: disk.total_space(),
                available_space: disk.available_space(),
                file_system: disk.file_system().to_string_lossy().to_string(),
                mount_point: disk.mount_point().to_string_lossy().to_string(),
            })
            .collect();

        let components = Components::new_with_refreshed_list();
        let components_info: Vec<ComponentInfo> = components
            .iter()
            .map(|component| ComponentInfo {
                label: component.label().to_string(),
                temperature: component.temperature().unwrap_or(0.0),
                max: component.max().unwrap_or(0.0),
            })
            .collect();

        let load_avg = System::load_average();

        SystemInfo {
            platform: System::name().unwrap_or_else(|| "N/A".to_string()),
            release: System::os_version().unwrap_or_else(|| "N/A".to_string()),
            cpu_arch: System::cpu_arch().to_string(),
            hostname: System::host_name().unwrap_or_else(|| "N/A".to_string()),
            uptime: System::uptime(),
            total_memory: sys.total_memory(),
            used_memory: sys.used_memory(),
            free_memory: sys.free_memory(),
            available_memory: sys.available_memory(),
            load_average: (load_avg.one, load_avg.five, load_avg.fifteen),
            cpus,
            os_version: Some(System::long_os_version().unwrap_or_else(|| "N/A".to_string())),
            cpu_info: Some(format!(
                "{} Cores / {} Threads",
                System::physical_core_count().unwrap_or(0),
                sys.cpus().len()
            )),
            memory_info: Some(format!(
                "Used: {} MB / Total: {} MB",
                (sys.used_memory() / 1024 / 1024),
                (sys.total_memory() / 1024 / 1024)
            )),
            gpu_info: None,
            resolution: None,
            network_interfaces: Some(network_interfaces),
            disks_info: Some(disks_info),
            components_info: Some(components_info),
        }
    })
    .await
    .map_err(|e| format!("Failed to collect system info: {}", e))
}

pub async fn execute_remote_docker_command(
    sftp_service: &Arc<SFTPService>,
    profile_id: &str,
    action: &str,
    container_id: Option<&str>,
) -> Result<Vec<DockerContainer>, String> {
    info!(
        "Executing docker action '{}' on profile {}",
        action, profile_id
    );

    if action == "ps" {
        let output = run_remote_ssh_command(
            sftp_service,
            profile_id,
            "docker ps -a --format '{{json .}}'",
            false,
        )
        .await?;
        let mut containers = Vec::new();
        for line in output.lines() {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(line) {
                containers.push(DockerContainer {
                    id: parsed["ID"].as_str().unwrap_or("").to_string(),
                    name: parsed["Names"].as_str().unwrap_or("").to_string(),
                    image: parsed["Image"].as_str().unwrap_or("").to_string(),
                    state: parsed["State"].as_str().unwrap_or("").to_string(),
                    status: parsed["Status"].as_str().unwrap_or("").to_string(),
                    ports: parsed["Ports"].as_str().unwrap_or("").to_string(),
                });
            }
        }
        return Ok(containers);
    } else if action == "start" || action == "stop" {
        if let Some(id) = container_id {
            if is_valid_container_id(id) {
                let cmd = format!("docker {} {}", action, id);
                run_remote_ssh_command(sftp_service, profile_id, &cmd, false).await?;
            } else {
                return Err("Invalid container ID format".into());
            }
        }
        return Ok(vec![]);
    }

    Err("Unknown action".into())
}

pub async fn get_remote_server_metrics(
    sftp_service: &Arc<SFTPService>,
    profile_id: &str,
) -> Result<ServerMetrics, String> {
    info!("Fetching remote metrics for profile {}", profile_id);

    let batch_cmd = "printf '___CPU___\\n'; top -bn1 2>/dev/null | grep 'Cpu(s)' | awk '{print $2 + $4}'; \
                     printf '___CPUNAME___\\n'; cat /proc/cpuinfo 2>/dev/null | grep 'model name' | head -n 1 | awk -F: '{print $2}'; \
                     printf '___RAM___\\n'; free -m 2>/dev/null | grep Mem | awk '{print $3\",\"$2}'; \
                     printf '___DISK___\\n'; df -h / 2>/dev/null | tail -n 1 | awk '{print $5}' | sed 's/%//'";

    let batch_out = run_remote_ssh_command(sftp_service, profile_id, batch_cmd, false)
        .await
        .unwrap_or_default();

    let mut cpu: u8 = 0;
    let mut cpu_name = "CPU".to_string();
    let mut ram_used_mb = 0.0f32;
    let mut ram_total_mb = 0.0f32;
    let mut disk: u8 = 0;

    let mut current_section = "";
    for line in batch_out.lines() {
        let trimmed = line.trim();
        if trimmed == "___CPU___" {
            current_section = "cpu";
        } else if trimmed == "___CPUNAME___" {
            current_section = "cpuname";
        } else if trimmed == "___RAM___" {
            current_section = "ram";
        } else if trimmed == "___DISK___" {
            current_section = "disk";
        } else if !trimmed.is_empty() {
            match current_section {
                "cpu" => {
                    cpu = trimmed.parse::<f32>().unwrap_or(0.0) as u8;
                }
                "cpuname" => {
                    cpu_name = trimmed.to_string();
                }
                "ram" => {
                    if let Some((u, t)) = trimmed.split_once(',') {
                        ram_used_mb = u.parse::<f32>().unwrap_or(0.0);
                        ram_total_mb = t.parse::<f32>().unwrap_or(0.0);
                    }
                }
                "disk" => {
                    disk = trimmed.parse().unwrap_or(0);
                }
                _ => {}
            }
        }
    }

    let ram: u8 = if ram_total_mb > 0.0 {
        ((ram_used_mb / ram_total_mb) * 100.0) as u8
    } else {
        0
    };
    let ram_used = format!("{:.1}", ram_used_mb / 1024.0);
    let ram_total = format!("{:.1}", ram_total_mb / 1024.0);

    let mut has_gpu = false;
    let mut gpu = 0;
    let mut vram_used = "0.0".to_string();
    let mut vram_total = "0.0".to_string();
    let mut gpu_name = "GPU Compute".to_string();

    if let Ok(gpu_out) = run_remote_ssh_command(
        sftp_service,
        profile_id,
        "nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits",
        false,
    )
    .await
    {
        if !gpu_out.trim().is_empty()
            && !gpu_out.contains("command not found")
            && !gpu_out.contains("not found")
        {
            has_gpu = true;
            if let Some(first_line) = gpu_out.lines().next() {
                let parts: Vec<&str> = first_line.split(',').map(|s| s.trim()).collect();
                if parts.len() >= 4 {
                    gpu_name = parts[0].to_string();
                    gpu = parts[1].parse().unwrap_or(0);
                    let vu = parts[2].parse::<f32>().unwrap_or(0.0) / 1024.0;
                    let vt = parts[3].parse::<f32>().unwrap_or(0.0) / 1024.0;
                    vram_used = format!("{:.1}", vu);
                    vram_total = format!("{:.1}", vt);
                }
            }
        }
    }

    if !has_gpu {
        if let Ok(amd_out) = run_remote_ssh_command(
            sftp_service,
            profile_id,
            "rocm-smi --showuse --showmeminfo vram --csv",
            false,
        )
        .await
        {
            if !amd_out.trim().is_empty()
                && !amd_out.contains("command not found")
                && !amd_out.contains("not found")
            {
                has_gpu = true;
                let mut found_data = false;
                for line in amd_out.lines().skip(1) {
                    let parts: Vec<&str> = line.split(',').collect();
                    if parts.len() >= 4 {
                        gpu = parts[1].trim().parse().unwrap_or(0);
                        let vt_bytes: f32 = parts[2].trim().parse().unwrap_or(0.0);
                        let vu_bytes: f32 = parts[3].trim().parse().unwrap_or(0.0);
                        vram_total = format!("{:.1}", vt_bytes / 1024.0 / 1024.0 / 1024.0);
                        vram_used = format!("{:.1}", vu_bytes / 1024.0 / 1024.0 / 1024.0);
                        found_data = true;
                        break;
                    }
                }
                if !found_data {
                    has_gpu = false;
                }
            }
        }
    }

    Ok(ServerMetrics {
        cpu,
        ram,
        ram_used,
        ram_total,
        has_gpu,
        gpu,
        vram_used,
        vram_total,
        disk,
        gpu_name,
        cpu_name,
    })
}
