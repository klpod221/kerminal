// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::core::title_detector::TitleDetector;
use crate::error::AppError;
use crate::models::terminal::{LocalConfig, TerminalConfig, TerminalExited, TerminalState};
use log::{error, warn};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::sync::mpsc as std_mpsc;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Local terminal implementation using portable-pty
pub struct LocalTerminal {
    id: String,
    config: TerminalConfig,
    local_config: LocalConfig,
    state: TerminalState,
    pty_pair: Option<(Box<dyn MasterPty + Send>, Box<dyn Child + Send + Sync>)>,
    writer_tx: Option<std_mpsc::Sender<Vec<u8>>>,
    title_detector: TitleDetector,
}

impl LocalTerminal {
    /// Create a new local terminal instance
    pub fn new(
        id: String,
        config: TerminalConfig,
        local_config: LocalConfig,
    ) -> Result<Self, AppError> {
        Ok(LocalTerminal {
            id,
            config,
            local_config,
            state: TerminalState::Disconnected,
            pty_pair: None,
            writer_tx: None,
            title_detector: TitleDetector::new(),
        })
    }

    /// Connect to the local terminal by creating a PTY
    pub async fn connect(&mut self) -> Result<(), AppError> {
        self.state = TerminalState::Connecting;

        let pty_system = portable_pty::native_pty_system();
        let pty_pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| AppError::pty_error(e.to_string()))?;

        let shell = self
            .local_config
            .shell
            .clone()
            .or_else(|| std::env::var("SHELL").ok())
            .unwrap_or_else(|| {
                if cfg!(windows) {
                    "cmd.exe".to_string()
                } else {
                    let preferred_shells =
                        ["/bin/zsh", "/usr/bin/zsh", "/bin/bash", "/usr/bin/bash"];
                    for shell_path in &preferred_shells {
                        if std::path::Path::new(shell_path).exists() {
                            return shell_path.to_string();
                        }
                    }
                    "/bin/sh".to_string()
                }
            });

        let mut cmd = CommandBuilder::new(&shell);

        if shell.contains("zsh") || shell.contains("bash") {
            cmd.arg("-l");
        }

        if let Some(command) = &self.local_config.command {
            if !command.is_empty() {
                apply_shell_command_args(
                    &mut cmd,
                    &shell,
                    command,
                    self.local_config.exit_on_command_end,
                );
            }
        }

        if let Some(working_dir) = &self.local_config.working_dir {
            if !working_dir.is_empty() {
                cmd.cwd(working_dir);
            }
        }

        for (key, value) in std::env::vars() {
            cmd.env(&key, &value);
        }

        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        if let Some(env_vars) = &self.local_config.env_vars {
            for (key, value) in env_vars {
                cmd.env(key, value);
            }
        }

        let child = pty_pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| AppError::pty_error(e.to_string()))?;
        let mut writer = pty_pair
            .master
            .take_writer()
            .map_err(|e| AppError::pty_error(e.to_string()))?;

        // Dedicated OS writer thread keeps blocking ConPTY/PTY WriteFile calls off Tokio workers
        // and preserves strict FIFO keystroke ordering with burst coalescing.
        let (writer_tx, writer_rx) = std_mpsc::channel::<Vec<u8>>();
        let writer_tid = self.id.clone();
        std::thread::Builder::new()
            .name(format!("pty-writer-{writer_tid}"))
            .spawn(move || {
                while let Ok(mut buf) = writer_rx.recv() {
                    while let Ok(more) = writer_rx.try_recv() {
                        buf.extend_from_slice(&more);
                    }
                    if let Err(e) = writer.write_all(&buf).and_then(|_| writer.flush()) {
                        warn!("PTY writer thread for {} stopped: {}", writer_tid, e);
                        break;
                    }
                }
            })
            .map_err(|e| AppError::pty_error(format!("Failed to spawn PTY writer thread: {e}")))?;

        self.writer_tx = Some(writer_tx);
        self.pty_pair = Some((pty_pair.master, child));
        self.state = TerminalState::Connected;

        Ok(())
    }

    /// Disconnect from the terminal
    pub async fn disconnect(&mut self) -> Result<(), AppError> {
        self.writer_tx = None;

        if let Some((pty_master, mut child)) = self.pty_pair.take() {
            drop(pty_master);
            let _ = tokio::task::spawn_blocking(move || {
                if let Err(e) = child.kill() {
                    warn!("Failed to kill child process: {}", e);
                }
                if let Err(e) = child.wait() {
                    warn!("Failed to wait for child process: {}", e);
                }
            })
            .await;
        }

        self.state = TerminalState::Disconnected;
        Ok(())
    }

    /// Write data to the terminal (non-blocking enqueue to dedicated FIFO writer thread)
    pub async fn write(&mut self, data: &[u8]) -> Result<(), AppError> {
        if let Some(tx) = &self.writer_tx {
            tx.send(data.to_vec())
                .map_err(|_| AppError::terminal_error("Terminal writer closed".to_string()))?;
            Ok(())
        } else {
            Err(AppError::terminal_error(
                "Terminal not connected".to_string(),
            ))
        }
    }

    /// Resize the terminal
    pub async fn resize(&mut self, cols: u16, rows: u16) -> Result<(), AppError> {
        if let Some((pty_master, _)) = &mut self.pty_pair {
            let size = PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            };
            pty_master
                .resize(size)
                .map_err(|e| AppError::pty_error(e.to_string()))?;
            Ok(())
        } else {
            Err(AppError::terminal_error(
                "Terminal not connected".to_string(),
            ))
        }
    }

    /// Get current state of the terminal
    pub fn get_state(&self) -> TerminalState {
        self.state.clone()
    }

    /// Get terminal configuration
    pub fn get_config(&self) -> &TerminalConfig {
        &self.config
    }

    /// Start reading from terminal and send output directly to the emitter
    pub async fn start_read_loop(
        &mut self,
        emitter: Option<Arc<dyn crate::events::CoreEventEmitter>>,
        title_sender: Option<mpsc::UnboundedSender<String>>,
        exit_sender: Option<mpsc::UnboundedSender<TerminalExited>>,
        _latency_sender: Option<mpsc::UnboundedSender<crate::models::terminal::TerminalLatency>>,
    ) -> Result<(), AppError> {
        if let Some((pty_master, _)) = &mut self.pty_pair {
            let mut reader = pty_master
                .try_clone_reader()
                .map_err(|e| AppError::pty_error(e.to_string()))?;

            let mut title_detector = std::mem::take(&mut self.title_detector);
            let terminal_id = self.id.clone();

            tokio::task::spawn_blocking(move || {
                let mut buffer = [0u8; 65536]; // 64KB for better throughput
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => {
                            if let Some(ref exit_sender) = exit_sender {
                                let exit_event = TerminalExited {
                                    terminal_id: terminal_id.clone(),
                                    exit_code: None::<i32>,
                                    reason: Some("user-closed".to_string()),
                                };
                                if exit_sender.send(exit_event).is_err() {
                                    warn!("Exit event channel closed for terminal {}", terminal_id);
                                }
                            }
                            break;
                        }
                        Ok(n) => {
                            let data = &buffer[..n];

                            if let Some(ref title_sender) = title_sender {
                                if let Some(new_title) = title_detector.process_output(data) {
                                    let _ = title_sender.send(new_title);
                                }
                            }

                            if let Some(ref em) = emitter {
                                em.send_terminal_output(&terminal_id, data);
                            }
                        }
                        Err(e) => {
                            // On Linux/Unix, closing the slave side of a PTY yields EIO (errno 5).
                            // Treat it as a normal shell exit so TerminalExited is delivered.
                            #[cfg(unix)]
                            let is_pty_eof = e.raw_os_error() == Some(5);
                            #[cfg(not(unix))]
                            let is_pty_eof = false;

                            if is_pty_eof {
                                if let Some(ref exit_sender) = exit_sender {
                                    let _ = exit_sender.send(TerminalExited {
                                        terminal_id: terminal_id.clone(),
                                        exit_code: None,
                                        reason: Some("user-closed".to_string()),
                                    });
                                }
                            } else {
                                error!("Failed to read from PTY: {}", e);
                                if let Some(ref em) = emitter {
                                    let error_msg = format!("PTY read error: {}", e);
                                    em.send_terminal_output(&terminal_id, error_msg.as_bytes());
                                }
                                if let Some(ref exit_sender) = exit_sender {
                                    let _ = exit_sender.send(TerminalExited {
                                        terminal_id: terminal_id.clone(),
                                        exit_code: None,
                                        reason: Some(format!("read-error: {}", e)),
                                    });
                                }
                            }
                            break;
                        }
                    }
                }
            });

            Ok(())
        } else {
            Err(AppError::terminal_error(
                "Terminal not connected".to_string(),
            ))
        }
    }
}

fn reap_process_tree(child: &mut Box<dyn Child + Send + Sync>) {
    let pid = child.process_id();

    #[cfg(unix)]
    {
        if let Some(pid) = pid.filter(|&p| p > 1) {
            let pgid = -(pid as libc::pid_t);
            // Send SIGTERM to the PTY session's process group first for graceful cleanup.
            unsafe {
                libc::kill(pgid, libc::SIGTERM);
            }
            for _ in 0..5 {
                if let Ok(Some(_)) = child.try_wait() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            unsafe {
                libc::kill(pgid, libc::SIGKILL);
            }
        }
        let _ = child.kill();
        let _ = child.try_wait();
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = child.kill();
        if let Some(pid) = pid {
            if matches!(child.try_wait(), Ok(None)) {
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }
        }
        let _ = child.try_wait();
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = child.kill();
        let _ = child.try_wait();
    }
}

impl Drop for LocalTerminal {
    fn drop(&mut self) {
        self.writer_tx = None;
        if let Some((pty_master, mut child)) = self.pty_pair.take() {
            drop(pty_master);
            reap_process_tree(&mut child);
        }
    }
}

/// Builds the shell-specific arguments needed to execute `command` and optionally stay interactive.
fn build_shell_command_args(
    shell: &str,
    command: &str,
    exit_on_command_end: bool,
) -> Vec<String> {
    let bin = shell
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(shell)
        .to_ascii_lowercase();

    if bin == "cmd" || bin == "cmd.exe" {
        let flag = if exit_on_command_end { "/C" } else { "/K" };
        return vec![flag.to_string(), command.to_string()];
    }

    if matches!(
        bin.as_str(),
        "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe"
    ) {
        let mut args = vec!["-NoLogo".to_string()];
        if !exit_on_command_end {
            args.push("-NoExit".to_string());
        }
        args.push("-Command".to_string());
        args.push(command.to_string());
        return args;
    }

    if !exit_on_command_end
        && (shell.contains("zsh") || shell.contains("bash") || shell.ends_with("/sh"))
    {
        let escaped_shell = shell.replace('\'', "'\\''");
        let new_cmd = format!("{command}; exec '{escaped_shell}' -l");
        vec!["-c".to_string(), new_cmd]
    } else {
        vec!["-c".to_string(), command.to_string()]
    }
}

fn apply_shell_command_args(
    cmd: &mut CommandBuilder,
    shell: &str,
    command: &str,
    exit_on_command_end: bool,
) {
    for arg in build_shell_command_args(shell, command, exit_on_command_end) {
        cmd.arg(arg);
    }
}

#[cfg(test)]
mod tests {
    use super::build_shell_command_args;

    #[test]
    fn cmd_exe_uses_slash_c_or_slash_k() {
        assert_eq!(
            build_shell_command_args(r"C:\Windows\System32\cmd.exe", "echo hi", true),
            vec!["/C", "echo hi"]
        );
        assert_eq!(
            build_shell_command_args("cmd", "echo hi", false),
            vec!["/K", "echo hi"]
        );
    }

    #[test]
    fn powershell_and_pwsh_use_command_and_optional_noexit() {
        assert_eq!(
            build_shell_command_args("powershell.exe", "& claude", true),
            vec!["-NoLogo", "-Command", "& claude"]
        );
        assert_eq!(
            build_shell_command_args(r"C:\Program Files\PowerShell\7\pwsh.exe", "ls", false),
            vec!["-NoLogo", "-NoExit", "-Command", "ls"]
        );
    }

    #[test]
    fn posix_shells_use_dash_c_and_exec_when_persistent() {
        assert_eq!(
            build_shell_command_args("/bin/bash", "top", true),
            vec!["-c", "top"]
        );
        assert_eq!(
            build_shell_command_args("/bin/zsh", "ls", false),
            vec!["-c", "ls; exec '/bin/zsh' -l"]
        );
        assert_eq!(
            build_shell_command_args("/bin/sh", "pwd", false),
            vec!["-c", "pwd; exec '/bin/sh' -l"]
        );
    }
}
