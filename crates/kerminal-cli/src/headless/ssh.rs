// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::unix_impl::resolve_ssh_profile;
use kerminal_core::core::ssh_client::connect_ssh_profile;
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::state::AppState;
use russh::ChannelMsg;
use serde_json::json;
use std::io::{self, Read, Write};
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::mpsc;

pub async fn list(state: &AppState, json_out: bool) -> Result<(), String> {
    let profiles = state
        .ssh_service
        .get_ssh_profiles()
        .await
        .map_err(|e| format!("Failed to load SSH profiles: {e}"))?;

    if json_out {
        let items: Vec<_> = profiles
            .iter()
            .map(|p| {
                json!({
                    "id": p.base.id,
                    "name": p.name,
                    "username": p.username,
                    "host": p.host,
                    "port": p.port,
                    "groupId": p.group_id,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
        );
        return Ok(());
    }

    if profiles.is_empty() {
        println!("No SSH profiles found.");
        return Ok(());
    }

    for p in profiles {
        println!(
            "{:<24} {}@{}:{}  ({})",
            p.name, p.username, p.host, p.port, p.base.id
        );
    }
    Ok(())
}

pub async fn connect(
    state: &AppState,
    profile_query: &str,
    command: Option<&str>,
) -> Result<i32, String> {
    let profile = resolve_ssh_profile(state, profile_query).await?;

    let session = connect_ssh_profile(
        &profile,
        None,
        get_default_known_hosts_path(),
        Some(&state.database_service),
        Some(&state.ssh_key_service),
    )
    .await?;

    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|e| format!("Failed to open SSH channel: {e}"))?;

    if let Some(cmd) = command {
        channel
            .exec(true, cmd.as_bytes())
            .await
            .map_err(|e| format!("Failed to exec command: {e}"))?;

        let mut exit_code: i32 = 0;
        let mut stdout = io::stdout();
        let mut stderr = io::stderr();

        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { data } => {
                    let _ = stdout.write_all(&data);
                    let _ = stdout.flush();
                }
                ChannelMsg::ExtendedData { data, ext } if ext == 1 => {
                    let _ = stderr.write_all(&data);
                    let _ = stderr.flush();
                }
                ChannelMsg::ExitStatus { exit_status } => {
                    exit_code = exit_status as i32;
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }
        return Ok(exit_code);
    }

    // Interactive PTY session attached to current TTY.
    let (cols, rows) = query_tty_size();
    let term = std::env::var("TERM").unwrap_or_else(|_| "xterm-256color".to_string());
    let _raw_guard = RawModeGuard::enable()?;

    channel
        .request_pty(false, &term, cols as u32, rows as u32, 0, 0, &[])
        .await
        .map_err(|e| format!("Failed to request PTY: {e}"))?;
    channel
        .request_shell(false)
        .await
        .map_err(|e| format!("Failed to request shell: {e}"))?;

    let (stdin_tx, mut stdin_rx) = mpsc::channel::<Vec<u8>>(64);
    std::thread::spawn(move || {
        let mut stdin = io::stdin();
        let mut buf = [0u8; 4096];
        loop {
            match stdin.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if stdin_tx.blocking_send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut sigwinch = signal(SignalKind::window_change())
        .map_err(|e| format!("Failed to watch SIGWINCH: {e}"))?;

    let mut stdout = io::stdout();
    let mut exit_code: i32 = 0;

    loop {
        tokio::select! {
            maybe_msg = channel.wait() => {
                match maybe_msg {
                    Some(ChannelMsg::Data { data }) => {
                        let _ = stdout.write_all(&data);
                        let _ = stdout.flush();
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        let _ = stdout.write_all(&data);
                        let _ = stdout.flush();
                    }
                    Some(ChannelMsg::ExitStatus { exit_status }) => {
                        exit_code = exit_status as i32;
                    }
                    Some(ChannelMsg::Eof | ChannelMsg::Close) | None => break,
                    _ => {}
                }
            }
            maybe_input = stdin_rx.recv() => {
                match maybe_input {
                    Some(bytes) => {
                        if channel.data(&bytes[..]).await.is_err() {
                            break;
                        }
                    }
                    None => {
                        let _ = channel.eof().await;
                        break;
                    }
                }
            }
            _ = sigwinch.recv() => {
                let (c, r) = query_tty_size();
                let _ = channel.window_change(c as u32, r as u32, 0, 0).await;
            }
        }
    }

    Ok(exit_code)
}

fn query_tty_size() -> (u16, u16) {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
    if ok == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
        (ws.ws_col, ws.ws_row)
    } else {
        (80, 24)
    }
}

struct RawModeGuard {
    fd: libc::c_int,
    orig: libc::termios,
}

impl RawModeGuard {
    fn enable() -> Result<Self, String> {
        let fd = libc::STDIN_FILENO;
        if unsafe { libc::isatty(fd) } != 1 {
            return Err("Interactive SSH requires a TTY".to_string());
        }
        let mut orig: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut orig) } != 0 {
            return Err("Failed to read terminal attributes".to_string());
        }
        let mut raw = orig;
        unsafe { libc::cfmakeraw(&mut raw) };
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
            return Err("Failed to enable raw terminal mode".to_string());
        }
        Ok(Self { fd, orig })
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(self.fd, libc::TCSANOW, &self.orig);
        }
    }
}
