// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::providers::{
    probe_installed_providers, AgentPanelSettings, AgentProvider, AI_AGENT_SETTINGS_KEY,
};
use crate::components::terminal::TerminalView;
use crate::state::{app_store, ToastKind};
use crate::terminal::session::{PtyWriteCallback, TerminalSession};
use crate::theme::ui_tokens::*;
use crate::ui::{chip, form_field, icon, Badge, Button, TextInput, TextInputAction};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, App, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    ParentElement, Render, Styled, Window,
};
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, TerminalConfig, TerminalType, WriteTerminalRequest,
};
use kerminal_mcp::McpRuntimeState;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

const AGENT_CONTEXT_MAX_BYTES: usize = 4096;

pub struct AiAgentPanel {
    provider: AgentProvider,
    custom_cmd_input: Entity<TextInput>,
    installed: Vec<(AgentProvider, bool)>,
    agent_terminal_id: Option<String>,
    agent_session: Option<Arc<TerminalSession>>,
    agent_view: Option<Entity<TerminalView>>,
    launching: bool,
    error: Option<String>,
    focus_handle: FocusHandle,
}

impl AiAgentPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();

        let saved: AgentPanelSettings = store
            .read(cx)
            .app_state
            .settings_store
            .get(AI_AGENT_SETTINGS_KEY)
            .unwrap_or_default();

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

        Self {
            provider: saved.provider,
            custom_cmd_input,
            installed: probe_installed_providers(),
            agent_terminal_id: None,
            agent_session: None,
            agent_view: None,
            launching: false,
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

    pub fn launch_agent(&mut self, cx: &mut Context<Self>) {
        if self.launching || self.agent_terminal_id.is_some() {
            return;
        }
        let command = match self.provider {
            AgentProvider::Custom => self.custom_cmd_input.read(cx).value().trim().to_string(),
            p => p.default_command().to_string(),
        };
        if command.is_empty() {
            self.error = Some("Enter a custom CLI command first.".to_string());
            cx.notify();
            return;
        }

        self.save_settings(cx);
        self.launching = true;
        self.error = None;
        cx.notify();

        let (app_state, tokio_rt, emitter, mcp_ctrl) = {
            let s = app_store(cx).read(cx);
            (
                s.app_state.clone(),
                s.tokio_rt.clone(),
                s.emitter.clone(),
                s.mcp_controller.clone(),
            )
        };

        let mut env_vars = HashMap::new();
        if let Some((bound_tid, bound_title)) = workspace_store(cx).read(cx).active_bound_terminal()
        {
            env_vars.insert("KERMINAL_BOUND_TERMINAL_ID".to_string(), bound_tid);
            env_vars.insert("KERMINAL_BOUND_TERMINAL_TITLE".to_string(), bound_title);
        }
        let mcp_snap = mcp_ctrl.snapshot();
        if mcp_snap.state == McpRuntimeState::Running {
            if let Some(endpoint) = mcp_snap.endpoint {
                env_vars.insert("KERMINAL_MCP_URL".to_string(), endpoint);
                env_vars.insert(
                    "KERMINAL_MCP_TOKEN".to_string(),
                    mcp_ctrl.access_token_plain(),
                );
            }
        }

        let title = format!("AI: {}", self.provider.label());
        let req = CreateTerminalRequest {
            config: TerminalConfig {
                terminal_type: TerminalType::Local,
                local_config: Some(LocalConfig {
                    shell: None,
                    working_dir: None,
                    env_vars: Some(env_vars),
                    command: Some(command),
                }),
                ssh_profile_id: None,
                ssh_config_host: None,
                ssh_config_password: None,
                terminal_profile_id: None,
            },
            title: Some(title),
        };

        let (tx, rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let em = emitter.clone();
        tokio_rt.spawn(async move {
            let res = tm
                .create_terminal(req, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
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
                        Ok(tid) => {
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
        });

        self.agent_terminal_id = Some(terminal_id.to_string());
        self.agent_session = Some(session);
        self.agent_view = Some(view);
    }

    pub fn stop_agent(&mut self, cx: &mut Context<Self>) {
        let Some(tid) = self.agent_terminal_id.take() else {
            return;
        };
        self.agent_session = None;
        self.agent_view = None;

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

    pub fn send_bound_context(&mut self, cx: &mut Context<Self>) {
        let Some(agent_tid) = self.agent_terminal_id.clone() else {
            return;
        };
        let Some((bound_tid, bound_title)) = workspace_store(cx).read(cx).active_bound_terminal()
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
        let snapshot = emitter
            .mcp_output_buffer()
            .snapshot(&bound_tid, AGENT_CONTEXT_MAX_BYTES, true);

        let payload = if snapshot.trim().is_empty() {
            format!("[Kerminal Bound Terminal: {bound_title} (id: {bound_tid}) — no recent output]\n")
        } else {
            format!(
                "[Kerminal Bound Terminal: {bound_title} (id: {bound_tid})]\n```\n{snapshot}\n```\n"
            )
        };

        rt.spawn(async move {
            let _ = tm
                .write_to_terminal(WriteTerminalRequest {
                    terminal_id: agent_tid,
                    data: payload,
                })
                .await;
        });

        app_store(cx).update(cx, |s, cx| {
            s.push_toast(
                ToastKind::Success,
                format!("Sent context from '{bound_title}' to AI Agent"),
                cx,
            );
        });
    }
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bound = workspace_store(cx).read(cx).active_bound_terminal();
        let is_running = self.agent_view.is_some();
        let mcp_running = app_store(cx)
            .read(cx)
            .mcp_controller
            .snapshot()
            .state
            == McpRuntimeState::Running;

        let ent_send = cx.entity().clone();
        let ent_stop = cx.entity().clone();
        let ent_launch = cx.entity().clone();
        let ent_refresh = cx.entity().clone();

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
                    .child(icon("cpu", 14.0, rgb(BLUE_400)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("AI Agent"),
                    )
                    .when_some(bound.as_ref(), |el, (_, title)| {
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
                            Button::new("agent-send-ctx", "Send Context").on_click(move |_, cx| {
                                ent_send.update(cx, |this, cx| {
                                    this.send_bound_context(cx);
                                });
                            }),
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
            let provider_chips = self.installed.iter().map(|&(p, is_installed)| {
                let selected = self.provider == p;
                let ent_sel = cx.entity().clone();
                let label = if p == AgentProvider::Custom {
                    p.label().to_string()
                } else if is_installed {
                    format!("{} ✓", p.label())
                } else {
                    format!("{} (missing)", p.label())
                };
                chip(
                    format!("agent-prov-{}", p.label()),
                    label,
                    selected,
                    move |_, cx| {
                        ent_sel.update(cx, |this, cx| {
                            this.provider = p;
                            this.error = None;
                            this.save_settings(cx);
                            cx.notify();
                        });
                    },
                )
            });

            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .p_4()
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Choose AI CLI Provider"),
                        )
                        .child(Button::new("agent-refresh-probe", "Rescan").ghost().on_click(
                            move |_, cx| {
                                ent_refresh.update(cx, |this, cx| {
                                    this.installed = probe_installed_providers();
                                    cx.notify();
                                });
                            },
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(provider_chips),
                )
                .when(self.provider == AgentProvider::Custom, |el| {
                    el.child(form_field("Custom CLI Command", self.custom_cmd_input.clone()))
                })
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(BG_SECONDARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child("Session Context & MCP"),
                                )
                                .child(if mcp_running {
                                    Badge::new("MCP Ready").success()
                                } else {
                                    Badge::new("MCP Off")
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child("Launches inside an interactive PTY with KERMINAL_BOUND_TERMINAL_* and KERMINAL_MCP_* env vars injected."),
                        ),
                )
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
                .child(
                    Button::new(
                        "agent-launch-btn",
                        if self.launching {
                            "Launching..."
                        } else {
                            "Launch Agent"
                        },
                    )
                    .primary()
                    .on_click(move |_, cx| {
                        ent_launch.update(cx, |this, cx| {
                            this.launch_agent(cx);
                        });
                    }),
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
