// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::providers::{
    cleanup_agy_mcp_async, default_agent_shell, extra_bin_dirs, AgentProvider,
};
use crate::components::terminal::TerminalView;
use crate::ipc::{BOUND_TERMINAL_ENV, IPC_SOCKET_ENV};
use crate::state::{app_store, ToastKind};
use crate::terminal::session::{PtyWriteCallback, TerminalSession};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, ParentElement,
};
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, TerminalConfig, TerminalState, TerminalType,
    WriteTerminalRequest,
};
use kerminal_mcp::McpRuntimeState;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use super::{AiAgentPanel};

impl AiAgentPanel {
    pub fn launch_agent(&mut self, cx: &mut Context<Self>) {
        self.launch_agent_with_options(false, cx);
    }

    pub fn launch_agent_with_options(&mut self, resume: bool, cx: &mut Context<Self>) {
        if self.launching || self.agent_terminal_id.is_some() {
            return;
        }
        if let Some(bin) = self.provider.binary() {
            let installed = self
                .installed
                .iter()
                .find(|(p, _)| *p == self.provider)
                .is_some_and(|(_, ok)| *ok);
            if !installed {
                self.error = Some(format!(
                    "'{bin}' was not found in PATH. Install it or choose Custom."
                ));
                cx.notify();
                return;
            }
        }
        let custom_cmd = self.custom_cmd_input.read(cx).value().trim().to_string();
        if self.provider == AgentProvider::Custom && custom_cmd.is_empty() {
            self.error = Some("Enter a custom CLI command first.".to_string());
            cx.notify();
            return;
        }

        self.save_settings(cx);
        self.launching = true;
        self.error = None;
        cx.notify();

        let (app_state, tokio_rt, emitter, mcp_ctrl, ipc_socket_path) = {
            let s = app_store(cx).read(cx);
            (
                s.app_state.clone(),
                s.tokio_rt.clone(),
                s.emitter.clone(),
                s.mcp_controller.clone(),
                s.ipc_socket_path.clone(),
            )
        };

        let mut env_vars = HashMap::new();
        let bound_title_for_record =
            if let Some((bound_tid, bound_title)) = workspace_store(cx).read(cx).active_bound_terminal()
            {
                env_vars.insert(BOUND_TERMINAL_ENV.to_string(), bound_tid);
                env_vars.insert(
                    "KERMINAL_BOUND_TERMINAL_TITLE".to_string(),
                    bound_title.clone(),
                );
                bound_title
            } else {
                String::new()
            };

        if let Some(ref sock) = ipc_socket_path {
            env_vars.insert(
                IPC_SOCKET_ENV.to_string(),
                sock.to_string_lossy().into_owned(),
            );
        }
        {
            let existing = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(exe_dir) = exe.parent() {
                    paths.push(exe_dir.to_path_buf());
                }
            }
            for dir in extra_bin_dirs() {
                if dir.is_dir() {
                    paths.push(dir);
                }
            }
            paths.extend(std::env::split_paths(&existing));
            if let Ok(joined) = std::env::join_paths(paths) {
                env_vars.insert("PATH".to_string(), joined.to_string_lossy().into_owned());
            }
        }

        let provider = self.provider;
        let has_ipc = ipc_socket_path.is_some();
        let title = format!("AI: {}", provider.label());
        let (tx, rx) = async_channel::bounded::<Result<(String, Option<PathBuf>, bool), String>>(1);
        let tm = app_state.terminal_manager.clone();
        let em = emitter.clone();

        tokio_rt.spawn(async move {
            let mcp_snap = mcp_ctrl.snapshot();
            let (mcp_url, mcp_token) = if mcp_snap.state == McpRuntimeState::Running
                && mcp_snap.settings.auto_inject_to_agent
            {
                let url = mcp_snap.endpoint;
                let tok = url.as_ref().map(|_| mcp_ctrl.access_token_plain());
                (url, tok)
            } else {
                (None, None)
            };

            if let Some(ref url) = mcp_url {
                env_vars.insert("KERMINAL_MCP_URL".to_string(), url.clone());
            }
            if let Some(ref tok) = mcp_token {
                env_vars.insert("KERMINAL_MCP_TOKEN".to_string(), tok.clone());
            }

            let agy_injected =
                provider == AgentProvider::Antigravity && mcp_url.is_some() && mcp_token.is_some();

            let (command, temp_cfg) = match provider.build_launch_command(
                &custom_cmd,
                has_ipc,
                mcp_url.as_deref(),
                mcp_token.as_deref(),
                resume,
            ) {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(Err(e)).await;
                    return;
                }
            };

            let req = CreateTerminalRequest {
                config: TerminalConfig {
                    terminal_type: TerminalType::Local,
                    local_config: Some(LocalConfig {
                        shell: default_agent_shell(),
                        working_dir: None,
                        env_vars: Some(env_vars),
                        command: Some(command),
                        exit_on_command_end: true,
                        internal_agent: true,
                    }),
                    ssh_profile_id: None,
                    ssh_config_host: None,
                    ssh_config_password: None,
                    terminal_profile_id: None,
                },
                title: Some(title),
            };

            let res = match tm.create_terminal(req, Some(em)).await {
                Ok(r) => Ok((r.terminal_id, temp_cfg, agy_injected)),
                Err(e) => {
                    if let Some(p) = temp_cfg {
                        let _ = std::fs::remove_file(p);
                    }
                    Err(e.to_string())
                }
            };
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let res = rx
                .recv()
                .await
                .unwrap_or_else(|_| Err("Agent launch cancelled".to_string()));
            let _ = cx.update(|cx| {
                let _ = this.update(cx, |panel, cx| {
                    panel.launching = false;
                    match res {
                        Ok((tid, temp_cfg, agy_injected)) => {
                            panel.injected_agy_mcp = agy_injected;
                            if let Some(old) =
                                panel.temp_mcp_config.replace(temp_cfg.unwrap_or_default())
                            {
                                if !old.as_os_str().is_empty() {
                                    let _ = std::fs::remove_file(old);
                                }
                            }
                            if panel
                                .temp_mcp_config
                                .as_ref()
                                .is_some_and(|p| p.as_os_str().is_empty())
                            {
                                panel.temp_mcp_config = None;
                            }
                            if !resume {
                                panel.record_session(provider, &bound_title_for_record, cx);
                            }
                            panel.attach_terminal(&tid, cx);
                        }
                        Err(e) => {
                            panel.error = Some(e);
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub(super) fn attach_terminal(&mut self, terminal_id: &str, cx: &mut Context<Self>) {
        let (app_state, tokio_rt, emitter) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone(), s.emitter.clone())
        };

        let (wakeup_tx, wakeup_rx) = async_channel::bounded::<()>(1);
        let pty_write_cell: Arc<OnceLock<PtyWriteCallback>> = Arc::new(OnceLock::new());
        let tm_for_write = app_state.terminal_manager.clone();
        let rt_for_write = tokio_rt.clone();
        let tid_for_write = terminal_id.to_string();
        let _ = pty_write_cell.set(Arc::new(move |text: String| {
            let manager = tm_for_write.clone();
            let tid = tid_for_write.clone();
            rt_for_write.spawn(async move {
                let _ = manager
                    .write_to_terminal(WriteTerminalRequest {
                        terminal_id: tid,
                        data: text,
                    })
                    .await;
            });
        }));
        let pty_write_cb = pty_write_cell.get().expect("pty_write_cb").clone();
        let session = TerminalSession::new(80, 24, wakeup_tx, pty_write_cb);
        emitter.register_session(terminal_id.to_string(), session.clone());

        let buffered = emitter
            .mcp_output_buffer()
            .snapshot(terminal_id, 65536, false);
        if !buffered.is_empty() {
            session.advance_bytes(buffered.as_bytes());
        }

        let tid_owned = terminal_id.to_string();
        let view = cx.new(|cx| {
            TerminalView::new(
                tid_owned,
                "ai-agent".to_string(),
                session.clone(),
                app_state.terminal_manager.clone(),
                tokio_rt,
                wakeup_rx,
                cx,
            )
            .with_standalone(true)
        });

        self.agent_terminal_id = Some(terminal_id.to_string());
        self.agent_session = Some(session);
        self.agent_view = Some(view);
        self.pending_focus_agent = true;

        let tm_watch = app_state.terminal_manager.clone();
        let tid_watch = terminal_id.to_string();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            let still_alive = cx
                .update(|cx| {
                    this.read_with(cx, |p, _| p.agent_terminal_id.as_deref() == Some(&tid_watch))
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if !still_alive {
                break;
            }
            let ended = match tm_watch.get_terminal_info(tid_watch.clone()).await {
                Ok(info) => matches!(
                    info.state,
                    TerminalState::Disconnected | TerminalState::Error(_)
                ),
                Err(_) => true,
            };
            if ended {
                let _ = cx.update(|cx| {
                    let _ = this.update(cx, |panel, cx| {
                        if panel.agent_terminal_id.as_deref() == Some(&tid_watch) {
                            panel.stop_agent(cx);
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Info, "AI Agent session ended", cx);
                            });
                        }
                    });
                });
                break;
            }
        })
        .detach();
    }

    pub fn stop_agent(&mut self, cx: &mut Context<Self>) {
        let Some(tid) = self.agent_terminal_id.take() else {
            return;
        };
        self.agent_session = None;
        self.agent_view = None;
        if let Some(path) = self.temp_mcp_config.take() {
            let _ = std::fs::remove_file(path);
        }
        if self.injected_agy_mcp {
            self.injected_agy_mcp = false;
            cleanup_agy_mcp_async();
        }

        let (emitter, tm, rt) = {
            let s = app_store(cx).read(cx);
            (
                s.emitter.clone(),
                s.app_state.terminal_manager.clone(),
                s.tokio_rt.clone(),
            )
        };
        emitter.unregister_session(&tid);
        rt.spawn(async move {
            let _ = tm.close_terminal(tid).await;
        });
        cx.notify();
    }

}
