// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::providers::{
    cleanup_agy_mcp_async, probe_installed_providers,
    AgentPanelSettings, AgentProvider, AgentSessionRecord, AI_AGENT_SESSIONS_KEY,
    AI_AGENT_SETTINGS_KEY,
};
use super::skill::{
    check_skill_status, inject_skill, SkillStatus, KERMINAL_CTL_SKILL_VERSION,
};
use crate::components::terminal::TerminalView;
use crate::state::{app_store, ActiveModal, ToastKind};
use crate::terminal::session::TerminalSession;
use crate::ui::{
    TextInput, TextInputAction,
};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, Styled,
};
use kerminal_core::models::terminal::WriteTerminalRequest;
use std::path::PathBuf;
use std::sync::Arc;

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
    pub(super) provider: AgentProvider,
    pub(super) custom_cmd_input: Entity<TextInput>,
    pub(super) installed: Vec<(AgentProvider, bool)>,
    pub(super) skill_status: SkillStatus,
    pub(super) sessions: Vec<AgentSessionRecord>,
    pub(super) filter_current_tab: bool,
    pub(super) renaming_session_id: Option<String>,
    pub(super) rename_input: Entity<TextInput>,
    pub(super) agent_terminal_id: Option<String>,
    pub(super) agent_session: Option<Arc<TerminalSession>>,
    pub(super) agent_view: Option<Entity<TerminalView>>,
    pub(super) temp_mcp_config: Option<PathBuf>,
    pub(super) injected_agy_mcp: bool,
    pub(super) launching: bool,
    pub(super) installing: Option<AgentProvider>,
    pub(super) pending_focus_agent: bool,
    pub(super) error: Option<String>,
    pub(super) focus_handle: FocusHandle,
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

    pub(super) fn save_settings(&self, cx: &App) {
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

    pub(super) fn save_sessions(&self, cx: &App) {
        let _ = app_store(cx)
            .read(cx)
            .app_state
            .settings_store
            .set(AI_AGENT_SESSIONS_KEY, &self.sessions);
    }

    pub(super) fn record_session(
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

    pub(super) fn start_rename(&mut self, id: String, current_title: String, cx: &mut Context<Self>) {
        self.rename_input
            .update(cx, |inp, cx| inp.set_value(current_title, cx));
        self.renaming_session_id = Some(id);
        cx.notify();
    }

    pub(super) fn commit_rename(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn delete_session(&mut self, id: &str, cx: &mut Context<Self>) {
        self.sessions.retain(|s| s.id != id);
        if self.renaming_session_id.as_deref() == Some(id) {
            self.renaming_session_id = None;
        }
        self.save_sessions(cx);
        cx.notify();
    }

    pub(super) fn reinject_skill(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn handle_skill_action(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn install_selected_provider(&mut self, cx: &mut Context<Self>) {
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

}

mod context;
mod launch;
mod render;
