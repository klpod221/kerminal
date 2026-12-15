// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::providers::{
    cleanup_agy_mcp_async, extra_bin_dirs, probe_installed_providers, AgentPanelSettings,
    AgentProvider, AgentSessionRecord, AI_AGENT_SESSIONS_KEY, AI_AGENT_SETTINGS_KEY,
};
use super::skill::{
    check_skill_status, inject_skill, SkillStatus, KERMINAL_CTL_SKILL_VERSION,
};
use crate::components::terminal::TerminalView;
use crate::ipc::{BOUND_TERMINAL_ENV, IPC_SOCKET_ENV};
use crate::state::{app_store, ActiveModal, ToastKind};
use crate::terminal::session::{PtyWriteCallback, TerminalSession};
use crate::theme::ui_tokens::*;
use crate::ui::{
    context_menu_store, form_field, icon, Button, ContextMenuItem, TextInput, TextInputAction,
};
use crate::workspace::workspace_store;
use alacritty_terminal::term::TermMode;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, TerminalConfig, TerminalState, TerminalType,
    WriteTerminalRequest,
};
use kerminal_mcp::McpRuntimeState;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const AGENT_CONTEXT_MAX_BYTES: usize = 4096;
const MAX_STORED_SESSIONS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextMode {
    Smart,
    Selection,
    LastOutput,
    Screen,
}

pub struct AiAgentPanel {
    provider: AgentProvider,
    custom_cmd_input: Entity<TextInput>,
    installed: Vec<(AgentProvider, bool)>,
    skill_status: SkillStatus,
    sessions: Vec<AgentSessionRecord>,
    filter_current_tab: bool,
    renaming_session_id: Option<String>,
    rename_input: Entity<TextInput>,
    agent_terminal_id: Option<String>,
    agent_session: Option<Arc<TerminalSession>>,
    agent_view: Option<Entity<TerminalView>>,
    temp_mcp_config: Option<PathBuf>,
    injected_agy_mcp: bool,
    launching: bool,
    installing: Option<AgentProvider>,
    pending_focus_agent: bool,
    error: Option<String>,
    focus_handle: FocusHandle,
}

impl Drop for AiAgentPanel {
    fn drop(&mut self) {
        if let Some(path) = self.temp_mcp_config.take() {
            let _ = std::fs::remove_file(path);
        }
        if self.injected_agy_mcp {
            self.injected_agy_mcp = false;
            cleanup_agy_mcp_async();
        }
    }
}

impl AiAgentPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();

        let (saved, sessions): (AgentPanelSettings, Vec<AgentSessionRecord>) = {
            let ss = &store.read(cx).app_state.settings_store;
            (
                ss.get(AI_AGENT_SETTINGS_KEY).unwrap_or_default(),
                ss.get(AI_AGENT_SESSIONS_KEY).unwrap_or_default(),
            )
        };

        let self_weak = cx.entity().downgrade();
        let custom_cmd_input = cx.new(|cx| {
            let mut input = TextInput::new("e.g. aider --model sonnet", cx).with_on_event(
                move |action, _, app| {
                    if matches!(action, TextInputAction::Submit(_)) {
                        let _ = self_weak.update(app, |this, cx| {
                            this.launch_agent(cx);
                        });
                    }
                },
            );
            if !saved.custom_command.is_empty() {
                input.set_value(saved.custom_command.clone(), cx);
            }
            input
        });

        let rename_weak = cx.entity().downgrade();
        let rename_input = cx.new(|cx| {
            TextInput::new("Session name", cx).with_on_event(move |action, _, app| match action {
                TextInputAction::Submit(_) => {
                    let _ = rename_weak.update(app, |this, cx| {
                        this.commit_rename(cx);
                    });
                }
                TextInputAction::Escape => {
                    let _ = rename_weak.update(app, |this, cx| {
                        this.renaming_session_id = None;
                        cx.notify();
                    });
                }
                _ => {}
            })
        });

        Self {
            provider: saved.provider,
            custom_cmd_input,
            installed: probe_installed_providers(),
            skill_status: check_skill_status(saved.provider),
            sessions,
            filter_current_tab: false,
            renaming_session_id: None,
            rename_input,
            agent_terminal_id: None,
            agent_session: None,
            agent_view: None,
            temp_mcp_config: None,
            injected_agy_mcp: false,
            launching: false,
            installing: None,
            pending_focus_agent: false,
            error: None,
            focus_handle: cx.focus_handle(),
        }
    }

    fn save_settings(&self, cx: &App) {
        let settings = AgentPanelSettings {
            provider: self.provider,
            custom_command: self.custom_cmd_input.read(cx).value().to_string(),
        };
        let _ = app_store(cx)
            .read(cx)
            .app_state
            .settings_store
            .set(AI_AGENT_SETTINGS_KEY, &settings);
    }

    fn save_sessions(&self, cx: &App) {
        let _ = app_store(cx)
            .read(cx)
            .app_state
            .settings_store
            .set(AI_AGENT_SESSIONS_KEY, &self.sessions);
    }

    fn record_session(
        &mut self,
        provider: AgentProvider,
        bound_title: &str,
        cx: &mut Context<Self>,
    ) {
        let now = chrono::Utc::now().timestamp();
        let id = format!("agent-{now}-{}", std::process::id());
        let title = if bound_title.is_empty() {
            format!("{} Session", provider.label())
        } else {
            format!("{} · {bound_title}", provider.label())
        };
        self.sessions.insert(
            0,
            AgentSessionRecord {
                id,
                title,
                provider,
                bound_title: bound_title.to_string(),
                created_at: now,
            },
        );
        self.sessions.truncate(MAX_STORED_SESSIONS);
        self.save_sessions(cx);
    }

    fn start_rename(&mut self, id: String, current_title: String, cx: &mut Context<Self>) {
        self.rename_input
            .update(cx, |inp, cx| inp.set_value(current_title, cx));
        self.renaming_session_id = Some(id);
        cx.notify();
    }

    fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.renaming_session_id.take() else {
            return;
        };
        let next_title = self.rename_input.read(cx).value().trim().to_string();
        if !next_title.is_empty() {
            if let Some(item) = self.sessions.iter_mut().find(|s| s.id == id) {
                item.title = next_title;
            }
            self.save_sessions(cx);
        }
        cx.notify();
    }

    fn delete_session(&mut self, id: &str, cx: &mut Context<Self>) {
        self.sessions.retain(|s| s.id != id);
        if self.renaming_session_id.as_deref() == Some(id) {
            self.renaming_session_id = None;
        }
        self.save_sessions(cx);
        cx.notify();
    }

    fn reinject_skill(&mut self, cx: &mut Context<Self>) {
        match inject_skill(self.provider) {
            Ok(path) => {
                self.skill_status = check_skill_status(self.provider);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Success,
                        format!(
                            "Re-wrote kerminal-ctl skill v{KERMINAL_CTL_SKILL_VERSION} ({})",
                            path.display()
                        ),
                        cx,
                    );
                });
                cx.notify();
            }
            Err(e) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, e, cx);
                });
            }
        }
    }

    fn handle_skill_action(&mut self, cx: &mut Context<Self>) {
        match &self.skill_status {
            SkillStatus::CustomPrompt | SkillStatus::UpToDate => {
                app_store(cx).update(cx, |s, cx| {
                    s.active_modal = ActiveModal::AgentSkillGuide;
                    cx.notify();
                });
            }
            SkillStatus::NotInstalled | SkillStatus::Outdated { .. } => {
                let was_outdated = matches!(self.skill_status, SkillStatus::Outdated { .. });
                match inject_skill(self.provider) {
                    Ok(path) => {
                        self.skill_status = check_skill_status(self.provider);
                        let verb = if was_outdated { "Updated" } else { "Injected" };
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!(
                                    "{verb} kerminal-ctl skill v{KERMINAL_CTL_SKILL_VERSION} ({})",
                                    path.display()
                                ),
                                cx,
                            );
                        });
                        cx.notify();
                    }
                    Err(e) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, e, cx);
                        });
                    }
                }
            }
        }
    }

    fn install_selected_provider(&mut self, cx: &mut Context<Self>) {
        let provider = self.provider;
        let Some(cmd) = provider.install_command() else {
            return;
        };

        let prev_tid = workspace_store(cx)
            .read(cx)
            .active_bound_terminal()
            .map(|(id, _)| id);
        workspace_store(cx).update(cx, |w, cx| {
            w.add_tab(None, None, cx);
        });

        self.installing = Some(provider);
        self.error = None;
        cx.notify();

        let (tm, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.terminal_manager.clone(), s.tokio_rt.clone())
        };

        // Wait briefly for the newly opened local terminal tab to connect, then send the install command.
        let cmd_to_run = format!("{cmd}\r");
        cx.spawn(async move |_, cx| {
            for _ in 0..30 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let ready_tid = cx
                    .update(|cx| {
                        workspace_store(cx)
                            .read(cx)
                            .active_bound_terminal()
                            .map(|(id, _)| id)
                    })
                    .ok()
                    .flatten();
                if let Some(tid) = ready_tid {
                    if prev_tid.as_deref() != Some(tid.as_str()) {
                        rt.spawn(async move {
                            let _ = tm
                                .write_to_terminal(WriteTerminalRequest {
                                    terminal_id: tid,
                                    data: cmd_to_run,
                                })
                                .await;
                        });
                        break;
                    }
                }
            }
        })
        .detach();

        // Poll PATH until the newly installed binary appears (up to 2 minutes).
        cx.spawn(async move |this, cx| {
            for _ in 0..60 {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let still_waiting = cx
                    .update(|cx| {
                        this.read_with(cx, |p, _| p.installing == Some(provider))
                            .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if !still_waiting {
                    return;
                }
                let probed = probe_installed_providers();
                let is_now_ready = probed
                    .iter()
                    .find(|(p, _)| *p == provider)
                    .is_some_and(|(_, ok)| *ok);
                if is_now_ready {
                    let _ = cx.update(|cx| {
                        let _ = this.update(cx, |panel, cx| {
                            panel.installed = probed;
                            panel.installing = None;
                            panel.skill_status = check_skill_status(panel.provider);
                            panel.error = None;
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(
                                    ToastKind::Success,
                                    format!("{} is installed and ready!", provider.label()),
                                    cx,
                                );
                            });
                            cx.notify();
                        });
                    });
                    return;
                }
            }
            let _ = cx.update(|cx| {
                let _ = this.update(cx, |panel, cx| {
                    if panel.installing == Some(provider) {
                        panel.installing = None;
                        cx.notify();
                    }
                });
            });
        })
        .detach();
    }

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
                        shell: None,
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

    fn attach_terminal(&mut self, terminal_id: &str, cx: &mut Context<Self>) {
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

    pub fn send_bound_context(&mut self, mode: ContextMode, cx: &mut Context<Self>) {
        let Some(agent_tid) = self.agent_terminal_id.clone() else {
            return;
        };
        let Some((bound_tid, bound_title, bound_view)) =
            workspace_store(cx).read(cx).active_bound_terminal_view()
        else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Info, "No active terminal tab to capture", cx);
            });
            return;
        };

        let (emitter, tm, rt) = {
            let s = app_store(cx).read(cx);
            (
                s.emitter.clone(),
                s.app_state.terminal_manager.clone(),
                s.tokio_rt.clone(),
            )
        };

        let (source_label, content) = match mode {
            ContextMode::Selection => (
                "selection",
                bound_view.read(cx).selected_text().unwrap_or_default(),
            ),
            ContextMode::LastOutput => (
                "last command output",
                bound_view
                    .read(cx)
                    .last_command_output()
                    .unwrap_or_default(),
            ),
            ContextMode::Screen => (
                "screen snapshot",
                emitter
                    .mcp_output_buffer()
                    .snapshot(&bound_tid, AGENT_CONTEXT_MAX_BYTES, true),
            ),
            ContextMode::Smart => {
                if let Some(sel) = bound_view.read(cx).selected_text() {
                    ("selection", sel)
                } else if let Some(last) = bound_view.read(cx).last_command_output() {
                    ("last command output", last)
                } else {
                    (
                        "screen snapshot",
                        emitter.mcp_output_buffer().snapshot(
                            &bound_tid,
                            AGENT_CONTEXT_MAX_BYTES,
                            true,
                        ),
                    )
                }
            }
        };

        if content.trim().is_empty() && mode != ContextMode::Smart {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Info,
                    format!("No {source_label} available in '{bound_title}'"),
                    cx,
                );
            });
            return;
        }

        let body = if content.trim().is_empty() {
            format!(
                "[Kerminal Bound Terminal: {bound_title} (id: {bound_tid}) — no recent output | ctl: `kerminal ctl help`]\n"
            )
        } else {
            format!(
                "[Kerminal Bound Terminal: {bound_title} (id: {bound_tid}) | {source_label} | ctl: `kerminal ctl help`]\n```\n{content}\n```\n"
            )
        };

        let bracketed = self
            .agent_session
            .as_ref()
            .is_some_and(|s| s.mode().contains(TermMode::BRACKETED_PASTE));
        let payload = if bracketed {
            format!("\x1b[200~{body}\x1b[201~")
        } else {
            body
        };

        rt.spawn(async move {
            let _ = tm
                .write_to_terminal(WriteTerminalRequest {
                    terminal_id: agent_tid,
                    data: payload,
                })
                .await;
        });

        self.pending_focus_agent = true;
        cx.notify();

        app_store(cx).update(cx, |s, cx| {
            s.push_toast(
                ToastKind::Success,
                format!("Sent {source_label} from '{bound_title}' to AI Agent"),
                cx,
            );
        });
    }
}

fn format_session_time(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%m/%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

impl Focusable for AiAgentPanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if let Some(view) = &self.agent_view {
            view.read(cx).focus_handle(cx)
        } else {
            self.focus_handle.clone()
        }
    }
}

impl Render for AiAgentPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pending_focus_agent {
            self.pending_focus_agent = false;
            if let Some(view) = &self.agent_view {
                window.focus(&view.read(cx).focus_handle(cx));
            }
        }

        let bound = workspace_store(cx).read(cx).active_bound_terminal();
        let is_running = self.agent_view.is_some();

        let ent_send = cx.entity().clone();
        let ent_send_menu = cx.entity().clone();
        let ent_stop = cx.entity().clone();
        let ent_launch = cx.entity().clone();
        let ent_install = cx.entity().clone();
        let ent_refresh = cx.entity().clone();
        let ent_skill = cx.entity().clone();
        let ent_reinject = cx.entity().clone();
        let ent_provider_menu = cx.entity().clone();
        let ent_filter_tab = cx.entity().clone();
        let ent_filter_all = cx.entity().clone();

        let header = div()
            .w_full()
            .px_3()
            .py_2()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon("bot", 14.0, rgb(BLUE_400)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("AI Agent"),
                    )
                    .when(is_running, |el| {
                        el.when_some(bound.as_ref(), |el, (_, title)| {
                            el.child(
                                div()
                                    .min_w_0()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(rgb(BG_TERTIARY))
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .truncate()
                                    .child(format!("Bound: {title}")),
                            )
                        })
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(is_running && bound.is_some(), |el| {
                        el.child(
                            div()
                                .on_mouse_down(MouseButton::Right, move |ev, _, cx| {
                                    let e1 = ent_send_menu.clone();
                                    let e2 = ent_send_menu.clone();
                                    let e3 = ent_send_menu.clone();
                                    let items = vec![
                                        ContextMenuItem::new(
                                            "ctx-send-sel",
                                            "Send Selection",
                                            move |_, cx| {
                                                e1.update(cx, |this, cx| {
                                                    this.send_bound_context(
                                                        ContextMode::Selection,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                        .icon("copy"),
                                        ContextMenuItem::new(
                                            "ctx-send-last",
                                            "Send Last Command Output",
                                            move |_, cx| {
                                                e2.update(cx, |this, cx| {
                                                    this.send_bound_context(
                                                        ContextMode::LastOutput,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                        .icon("terminal"),
                                        ContextMenuItem::new(
                                            "ctx-send-screen",
                                            "Send Screen Snapshot",
                                            move |_, cx| {
                                                e3.update(cx, |this, cx| {
                                                    this.send_bound_context(
                                                        ContextMode::Screen,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                        .icon("file-text"),
                                    ];
                                    context_menu_store(cx).update(cx, |m, cx| {
                                        m.show(ev.position, items, cx);
                                    });
                                    cx.stop_propagation();
                                })
                                .child(
                                    Button::new("agent-send-ctx", "Send Context").on_click(
                                        move |_, cx| {
                                            ent_send.update(cx, |this, cx| {
                                                this.send_bound_context(ContextMode::Smart, cx);
                                            });
                                        },
                                    ),
                                ),
                        )
                    })
                    .when(is_running, |el| {
                        el.child(
                            Button::new("agent-stop", "Stop")
                                .danger()
                                .on_click(move |_, cx| {
                                    ent_stop.update(cx, |this, cx| {
                                        this.stop_agent(cx);
                                    });
                                }),
                        )
                    })
                    .child(Button::icon_only("agent-close", "x").on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.set_agent_panel_open(false, cx));
                    })),
            );

        let body: gpui::AnyElement = if let Some(view) = &self.agent_view {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(view.clone())
                .into_any_element()
        } else {
            let current_bound_title = bound.as_ref().map(|(_, t)| t.as_str()).unwrap_or("");
            let current_installed = self
                .installed
                .iter()
                .find(|(p, _)| *p == self.provider)
                .is_some_and(|(_, ok)| *ok);
            let status_text = match self.provider.binary() {
                Some(bin) if current_installed => format!("Ready · {bin}"),
                Some(bin) => format!("Missing · {bin}"),
                None => "Custom command".to_string(),
            };
            let status_color = if current_installed {
                SUCCESS_TEXT
            } else {
                ROSE_TEXT
            };

            let total_count = self.sessions.len();
            let current_tab_count = if current_bound_title.is_empty() {
                0
            } else {
                self.sessions
                    .iter()
                    .filter(|s| s.bound_title == current_bound_title)
                    .count()
            };
            let filtered_sessions: Vec<AgentSessionRecord> = self
                .sessions
                .iter()
                .filter(|s| {
                    !self.filter_current_tab
                        || (!current_bound_title.is_empty()
                            && s.bound_title == current_bound_title)
                })
                .cloned()
                .collect();

            let target_line = if let Some((_, title)) = &bound {
                format!("Target · {title}")
            } else {
                "Target · No active terminal".to_string()
            };

            let install_cmd = self.provider.install_command();
            let is_installing_current = self.installing == Some(self.provider);
            let current_label = self.provider.label();
            let installed_snapshot = self.installed.clone();
            let selected_provider = self.provider;
            let skill_badge = match &self.skill_status {
                SkillStatus::CustomPrompt => (ACCENT_BLUE, "Skill / Prompt".to_string()),
                SkillStatus::NotInstalled => (ACCENT_BLUE, "Inject Skill".to_string()),
                SkillStatus::Outdated { .. } => (AMBER_TEXT, "Update Skill".to_string()),
                SkillStatus::UpToDate => (
                    SUCCESS_TEXT,
                    format!("Skill v{KERMINAL_CTL_SKILL_VERSION}"),
                ),
            };

            let sessions_list = if filtered_sessions.is_empty() {
                div()
                    .py_8()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1p5()
                    .child(icon("bot", 22.0, rgb(TEXT_DIM)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(if self.filter_current_tab {
                                "No sessions for this tab yet"
                            } else {
                                "No recent agent sessions"
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Click Launch above to start an AI session."),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(filtered_sessions.into_iter().enumerate().map(|(idx, sess)| {
                        let is_renaming = self.renaming_session_id.as_deref() == Some(&sess.id);
                        let id_rename = sess.id.clone();
                        let title_rename = sess.title.clone();
                        let id_del = sess.id.clone();
                        let sess_provider = sess.provider;
                        let ent_resume = cx.entity().clone();
                        let ent_rename = cx.entity().clone();
                        let ent_del = cx.entity().clone();
                        let subtitle = format!(
                            "{} · {}",
                            sess.provider.label(),
                            format_session_time(sess.created_at)
                        );

                        div()
                            .id(SharedString::from(format!("agent-sess-{idx}")))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(BG_SECONDARY))
                            .border_1()
                            .border_color(rgb(BORDER_GRAY_800))
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if !is_renaming {
                                    ent_resume.update(cx, |this, cx| {
                                        this.provider = sess_provider;
                                        this.save_settings(cx);
                                        this.launch_agent_with_options(true, cx);
                                    });
                                }
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(if is_renaming {
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .child(self.rename_input.clone())
                                            .into_any_element()
                                    } else {
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .truncate()
                                            .child(sess.title)
                                            .into_any_element()
                                    })
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "agent-sess-ren-{idx}"
                                                    )))
                                                    .p_1()
                                                    .rounded_sm()
                                                    .hover(|s| s.bg(rgb(BG_TERTIARY)))
                                                    .cursor_pointer()
                                                    .child(icon("pencil", 12.0, rgb(TEXT_MUTED)))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            ent_rename.update(cx, |this, cx| {
                                                                this.start_rename(
                                                                    id_rename.clone(),
                                                                    title_rename.clone(),
                                                                    cx,
                                                                );
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "agent-sess-del-{idx}"
                                                    )))
                                                    .p_1()
                                                    .rounded_sm()
                                                    .hover(|s| s.bg(rgb(BG_TERTIARY)))
                                                    .cursor_pointer()
                                                    .child(icon("trash-2", 12.0, rgb(ROSE_TEXT)))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            ent_del.update(cx, |this, cx| {
                                                                this.delete_session(&id_del, cx);
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child(subtitle),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Click to resume"),
                                    ),
                            )
                    }))
                    .into_any_element()
            };

            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .p_3p5()
                .flex()
                .flex_col()
                .gap_3()
                // Compact Target + Auto-MCP bar
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .truncate()
                                .child(target_line),
                        )
                        .when(current_installed, |el| {
                            let (dot_color, label) = skill_badge;
                            let is_up_to_date = self.skill_status == SkillStatus::UpToDate;
                            el.child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("agent-skill-btn")
                                            .px_2()
                                            .py_0p5()
                                            .rounded_full()
                                            .bg(rgb(BG_SECONDARY))
                                            .border_1()
                                            .border_color(rgb(BORDER_GRAY_800))
                                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .w(px(6.0))
                                                    .h(px(6.0))
                                                    .rounded_full()
                                                    .bg(rgb(dot_color)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_SECONDARY))
                                                    .child(label),
                                            )
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                move |_, _, cx| {
                                                    ent_skill.update(cx, |this, cx| {
                                                        this.handle_skill_action(cx);
                                                    });
                                                    cx.stop_propagation();
                                                },
                                            ),
                                    )
                                    .when(is_up_to_date, |el| {
                                        el.child(
                                            div()
                                                .id("agent-skill-reinject")
                                                .p_1()
                                                .rounded_sm()
                                                .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                                .cursor_pointer()
                                                .child(icon("refresh-cw", 12.0, rgb(TEXT_MUTED)))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        ent_reinject.update(cx, |this, cx| {
                                                            this.reinject_skill(cx);
                                                        });
                                                        cx.stop_propagation();
                                                    },
                                                ),
                                        )
                                    }),
                            )
                        }),
                )
                // 1-row Provider dropdown + Launch button
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("agent-provider-select")
                                .flex_1()
                                .min_w_0()
                                .px_2p5()
                                .py_1p5()
                                .rounded_md()
                                .bg(rgb(BG_SECONDARY))
                                .border_1()
                                .border_color(rgb(BORDER_GRAY_800))
                                .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                                    let mut items: Vec<ContextMenuItem> = installed_snapshot
                                        .iter()
                                        .map(|&(p, ok)| {
                                            let ent = ent_provider_menu.clone();
                                            let suffix = match p.binary() {
                                                Some(_) if ok => " (ready)",
                                                Some(_) => " (missing)",
                                                None => "",
                                            };
                                            let mut item = ContextMenuItem::new(
                                                format!("prov-menu-{}", p.label()),
                                                format!("{}{suffix}", p.label()),
                                                move |_, cx| {
                                                    ent.update(cx, |this, cx| {
                                                        this.provider = p;
                                                        this.error = None;
                                                        this.skill_status = check_skill_status(p);
                                                        this.save_settings(cx);
                                                        cx.notify();
                                                    });
                                                },
                                            );
                                            if p == selected_provider {
                                                item = item.icon("check");
                                            }
                                            item
                                        })
                                        .collect();
                                    let ent_rescan = ent_provider_menu.clone();
                                    items.push(
                                        ContextMenuItem::new(
                                            "prov-menu-rescan",
                                            "Rescan PATH",
                                            move |_, cx| {
                                                ent_rescan.update(cx, |this, cx| {
                                                    this.installed = probe_installed_providers();
                                                    this.skill_status =
                                                        check_skill_status(this.provider);
                                                    cx.notify();
                                                });
                                            },
                                        )
                                        .icon("refresh-cw")
                                        .divider_before(),
                                    );
                                    context_menu_store(cx).update(cx, |m, cx| {
                                        m.show(ev.position, items, cx);
                                    });
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icon("terminal", 14.0, rgb(TEXT_MUTED)))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .truncate()
                                                        .child(self.provider.label()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .w(px(6.0))
                                                                .h(px(6.0))
                                                                .rounded_full()
                                                                .bg(rgb(status_color)),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(TEXT_DIM))
                                                                .truncate()
                                                                .child(status_text),
                                                        ),
                                                ),
                                        ),
                                )
                                .child(icon("chevron-down", 13.0, rgb(TEXT_MUTED))),
                        )
                        .child(
                            div().flex_shrink_0().child(
                                Button::new(
                                    "agent-launch-btn",
                                    if self.launching {
                                        "Launching..."
                                    } else {
                                        "Launch"
                                    },
                                )
                                .primary()
                                .on_click(move |_, cx| {
                                    ent_launch.update(cx, |this, cx| {
                                        this.launch_agent(cx);
                                    });
                                }),
                            ),
                        ),
                )
                .when(self.provider == AgentProvider::Custom, |el| {
                    el.child(form_field("Custom CLI Command", self.custom_cmd_input.clone()))
                })
                .when(!current_installed, |el| {
                    el.when_some(install_cmd, |el, cmd| {
                        let cmd_copy = cmd.to_string();
                        el.child(
                            div()
                                .p_3()
                                .rounded_md()
                                .bg(rgb(BG_SECONDARY))
                                .border_1()
                                .border_color(rgb(BORDER_GRAY_800))
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .child(if is_installing_current {
                                                    format!("Installing {current_label}...")
                                                } else {
                                                    format!("Install {current_label}")
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_DIM))
                                                .child(if is_installing_current {
                                                    "Detecting binary..."
                                                } else {
                                                    "Not found in PATH"
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded_sm()
                                        .bg(rgb(BG_PRIMARY))
                                        .border_1()
                                        .border_color(rgb(BORDER_GRAY_800))
                                        .text_xs()
                                        .text_color(rgb(TEXT_SECONDARY))
                                        .truncate()
                                        .child(cmd),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            Button::new("agent-install-copy", "Copy").on_click(
                                                move |_, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                                        cmd_copy.clone(),
                                                    ));
                                                    app_store(cx).update(cx, |s, cx| {
                                                        s.push_toast(
                                                            ToastKind::Success,
                                                            "Copied install command",
                                                            cx,
                                                        );
                                                    });
                                                },
                                            ),
                                        )
                                        .child(
                                            Button::new(
                                                "agent-install-run",
                                                if is_installing_current {
                                                    "Installing..."
                                                } else {
                                                    "Install in Terminal"
                                                },
                                            )
                                            .primary()
                                            .on_click(move |_, cx| {
                                                ent_install.update(cx, |this, cx| {
                                                    this.install_selected_provider(cx);
                                                });
                                            }),
                                        ),
                                ),
                        )
                    })
                })
                .when_some(self.error.clone(), |el, err| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(rgb(BG_TERTIARY))
                            .border_1()
                            .border_color(rgb(DANGER_SOLID))
                            .text_xs()
                            .text_color(rgb(DANGER_TEXT))
                            .child(err),
                    )
                })
                // Sessions header + filter
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child("Sessions"),
                                )
                                .child(
                                    div()
                                        .id("agent-sessions-refresh")
                                        .p_1()
                                        .rounded_sm()
                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                        .cursor_pointer()
                                        .child(icon("refresh-cw", 12.0, rgb(TEXT_MUTED)))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            ent_refresh.update(cx, |this, cx| {
                                                this.installed = probe_installed_providers();
                                                this.skill_status =
                                                    check_skill_status(this.provider);
                                                this.sessions = app_store(cx)
                                                    .read(cx)
                                                    .app_state
                                                    .settings_store
                                                    .get(AI_AGENT_SESSIONS_KEY)
                                                    .unwrap_or_default();
                                                cx.notify();
                                            });
                                            cx.stop_propagation();
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .p_0p5()
                                .rounded_md()
                                .bg(rgb(BG_SECONDARY))
                                .border_1()
                                .border_color(rgb(BORDER_GRAY_800))
                                .child(
                                    div()
                                        .id("agent-filter-tab")
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .bg(if self.filter_current_tab {
                                            rgb(BG_TERTIARY)
                                        } else {
                                            rgb(BG_SECONDARY)
                                        })
                                        .text_xs()
                                        .text_color(rgb(if self.filter_current_tab {
                                            TEXT_PRIMARY
                                        } else {
                                            TEXT_DIM
                                        }))
                                        .child(format!("Current Tab {current_tab_count}"))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            ent_filter_tab.update(cx, |this, cx| {
                                                this.filter_current_tab = true;
                                                cx.notify();
                                            });
                                            cx.stop_propagation();
                                        }),
                                )
                                .child(
                                    div()
                                        .id("agent-filter-all")
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .bg(if !self.filter_current_tab {
                                            rgb(BG_TERTIARY)
                                        } else {
                                            rgb(BG_SECONDARY)
                                        })
                                        .text_xs()
                                        .text_color(rgb(if !self.filter_current_tab {
                                            TEXT_PRIMARY
                                        } else {
                                            TEXT_DIM
                                        }))
                                        .child(format!("All {total_count}"))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            ent_filter_all.update(cx, |this, cx| {
                                                this.filter_current_tab = false;
                                                cx.notify();
                                            });
                                            cx.stop_propagation();
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("agent-sessions-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(sessions_list),
                )
                .into_any_element()
        };

        div()
            .w_full()
            .h_full()
            .bg(rgb(BG_PRIMARY))
            .flex()
            .flex_col()
            .child(header)
            .child(body)
    }
}
