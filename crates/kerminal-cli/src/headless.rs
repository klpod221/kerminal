// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless CLI execution using `kerminal-core` without launching the GPUI desktop window.

#[cfg(not(unix))]
use crate::cli::HeadlessCommand;

#[cfg(not(unix))]
pub fn run_headless(_cmd: HeadlessCommand) -> i32 {
    eprintln!(
        "kerminal: headless CLI subcommands (ssh, sftp, tunnel, cmd, sync) are supported on Linux and macOS.\n\
         On Windows, use the GUI launcher (`kerminal [path]`, `-e <cmd>`) or `kerminal ctl`."
    );
    2
}

#[cfg(unix)]
mod ops;
#[cfg(unix)]
mod sftp;
#[cfg(unix)]
mod ssh;

#[cfg(unix)]
pub use unix_impl::run_headless;

#[cfg(unix)]
mod unix_impl {
    use super::{ops, sftp, ssh};
    use crate::cli::HeadlessCommand;
    use kerminal_core::models::saved_command::SavedCommand;
    use kerminal_core::models::ssh::{SSHProfile, TunnelWithStatus};
    use kerminal_core::state::AppState;
    use std::io::{self, BufRead, Write};
    use std::sync::Arc;

    pub fn run_headless(cmd: HeadlessCommand) -> i32 {
        let rt = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                eprintln!("kerminal: failed to initialize async runtime: {e}");
                return 1;
            }
        };

        rt.block_on(async move {
            kerminal_core::utils::set_runtime_handle(tokio::runtime::Handle::current());
            let state = match AppState::new().await {
                Ok(st) => Arc::new(st),
                Err(e) => {
                    eprintln!("kerminal: failed to initialize core state: {e}");
                    return 1;
                }
            };

            if let Err(e) = ensure_unlocked(&state).await {
                eprintln!("kerminal: {e}");
                return 1;
            }

            let res = match cmd {
                HeadlessCommand::SshList { json } => ssh::list(&state, json).await,
                HeadlessCommand::SshConnect { profile, command } => {
                    return match ssh::connect(&state, &profile, command.as_deref()).await {
                        Ok(code) => code,
                        Err(e) => {
                            eprintln!("kerminal ssh: {e}");
                            1
                        }
                    };
                }
                HeadlessCommand::SftpLs {
                    profile,
                    path,
                    json,
                } => sftp::ls(&state, &profile, path.as_deref(), json).await,
                HeadlessCommand::SftpCat { profile, path } => {
                    sftp::cat(&state, &profile, &path).await
                }
                HeadlessCommand::SftpGet {
                    profile,
                    remote,
                    local,
                } => sftp::get(&state, &profile, &remote, local.as_deref()).await,
                HeadlessCommand::SftpPut {
                    profile,
                    local,
                    remote,
                } => sftp::put(&state, &profile, &local, &remote).await,
                HeadlessCommand::TunnelList { json } => ops::tunnel_list(&state, json).await,
                HeadlessCommand::TunnelStart { target } => ops::tunnel_start(&state, &target).await,
                HeadlessCommand::CmdList { json } => ops::cmd_list(&state, json).await,
                HeadlessCommand::CmdRun { target } => {
                    return match ops::cmd_run(&state, &target).await {
                        Ok(code) => code,
                        Err(e) => {
                            eprintln!("kerminal cmd: {e}");
                            1
                        }
                    };
                }
                HeadlessCommand::SyncStatus { json } => ops::sync_status(&state, json).await,
                HeadlessCommand::SyncRun {
                    database_id,
                    direction,
                } => ops::sync_run(&state, database_id.as_deref(), direction.as_deref()).await,
            };

            match res {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("kerminal: {e}");
                    1
                }
            }
        })
    }

    async fn ensure_unlocked(state: &AppState) -> Result<(), String> {
        let is_setup = state
            .auth_service
            .is_master_password_setup()
            .await
            .map_err(|e| format!("Failed to check master password status: {e}"))?;
        if !is_setup {
            return Ok(());
        }

        if state
            .auth_service
            .try_auto_unlock()
            .await
            .unwrap_or(false)
        {
            return Ok(());
        }

        let is_tty = unsafe { libc::isatty(libc::STDIN_FILENO) == 1 };
        if !is_tty {
            return Err(
                "Vault is locked and stdin is not a TTY. Enable keychain auto-unlock or run interactively."
                    .to_string(),
            );
        }

        let pw = prompt_password("Master password: ")?;
        state
            .auth_service
            .verify_master_password(pw)
            .await
            .map_err(|e| format!("Failed to unlock vault: {e}"))
    }

    fn prompt_password(prompt: &str) -> Result<String, String> {
        struct EchoGuard {
            fd: libc::c_int,
            orig: libc::termios,
        }
        impl Drop for EchoGuard {
            fn drop(&mut self) {
                unsafe {
                    libc::tcsetattr(self.fd, libc::TCSANOW, &self.orig);
                }
            }
        }

        eprint!("{prompt}");
        let _ = io::stderr().flush();

        let fd = libc::STDIN_FILENO;
        let mut orig: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut orig) } != 0 {
            return Err("Failed to read terminal attributes".to_string());
        }
        let mut no_echo = orig;
        no_echo.c_lflag &= !libc::ECHO;
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &no_echo) } != 0 {
            return Err("Failed to disable terminal echo".to_string());
        }
        let _guard = EchoGuard { fd, orig };

        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|e| format!("Failed to read password: {e}"))?;
        eprintln!();
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    }

    pub async fn resolve_ssh_profile(state: &AppState, query: &str) -> Result<SSHProfile, String> {
        let profiles = state
            .ssh_service
            .get_ssh_profiles()
            .await
            .map_err(|e| format!("Failed to load SSH profiles: {e}"))?;

        if let Some(p) = profiles.iter().find(|p| p.base.id == query) {
            return Ok(p.clone());
        }

        let q_lower = query.to_lowercase();
        let exact: Vec<_> = profiles
            .iter()
            .filter(|p| p.name.to_lowercase() == q_lower)
            .collect();
        if exact.len() == 1 {
            return Ok(exact[0].clone());
        }

        let partial: Vec<_> = profiles
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&q_lower))
            .collect();
        if partial.len() == 1 {
            return Ok(partial[0].clone());
        }

        if partial.len() > 1 {
            let names: Vec<_> = partial.iter().map(|p| p.name.as_str()).collect();
            return Err(format!(
                "Ambiguous SSH profile '{query}'. Matches: {}",
                names.join(", ")
            ));
        }

        Err(format!("SSH profile '{query}' not found."))
    }

    pub async fn resolve_tunnel(state: &AppState, query: &str) -> Result<TunnelWithStatus, String> {
        let tunnels = state
            .tunnel_service
            .get_all_tunnels_with_status()
            .await
            .map_err(|e| format!("Failed to load tunnels: {e}"))?;

        if let Some(t) = tunnels.iter().find(|t| t.tunnel.base.id == query) {
            return Ok(t.clone());
        }
        let q_lower = query.to_lowercase();
        let exact: Vec<_> = tunnels
            .iter()
            .filter(|t| t.tunnel.name.to_lowercase() == q_lower)
            .collect();
        if exact.len() == 1 {
            return Ok(exact[0].clone());
        }
        Err(format!("Tunnel '{query}' not found."))
    }

    pub async fn resolve_saved_command(
        state: &AppState,
        query: &str,
    ) -> Result<SavedCommand, String> {
        let cmds = state
            .saved_command_service
            .get_commands()
            .await
            .map_err(|e| format!("Failed to load saved commands: {e}"))?;

        if let Some(c) = cmds.iter().find(|c| c.base.id == query) {
            return Ok(c.clone());
        }
        let q_lower = query.to_lowercase();
        let exact: Vec<_> = cmds
            .iter()
            .filter(|c| c.name.to_lowercase() == q_lower)
            .collect();
        if exact.len() == 1 {
            return Ok(exact[0].clone());
        }
        Err(format!("Saved command '{query}' not found."))
    }
}
