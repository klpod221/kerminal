// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::providers::{
    probe_installed_providers, AgentProvider, AgentSessionRecord, AI_AGENT_SESSIONS_KEY,
};
use super::super::skill::{
    check_skill_status, SkillStatus, KERMINAL_CTL_SKILL_VERSION,
};
use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    context_menu_store, form_field, icon, Button, ContextMenuItem,
};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, AppContext, ClipboardItem, Context, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

use super::context::format_session_time;
use super::{AiAgentPanel, ContextMode};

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
