// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{icon, toggle_switch, Badge, Button, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Window,
};
use kerminal_mcp::McpRuntimeState;

pub struct McpSettingsModal {
    port_input: Entity<TextInput>,
    busy: bool,
    show_secret: bool,
    copied_json: bool,
    copied_token: bool,
}

impl McpSettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        let initial_port = store.read(cx).mcp_controller.settings().port;
        let store_esc = store.clone();
        let port_input = cx.new(|cx| {
            let mut input = TextInput::new("19480", cx).with_on_event(move |action, _, app| {
                if matches!(action, TextInputAction::Escape) {
                    store_esc.update(app, |s, cx| s.close_modal(cx));
                }
            });
            input.set_value(initial_port.to_string(), cx);
            input
        });

        Self {
            port_input,
            busy: false,
            show_secret: false,
            copied_json: false,
            copied_token: false,
        }
    }

    fn copy_text(&mut self, text: String, is_token: bool, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if is_token {
            self.copied_token = true;
        } else {
            self.copied_json = true;
        }
        cx.notify();

        let msg = if is_token {
            "Copied MCP Bearer token to clipboard"
        } else {
            "Copied MCP client config to clipboard"
        };
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Success, msg, cx);
        });

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            let _ = cx.update(|cx| {
                let _ = this.update(cx, |m, cx| {
                    if is_token {
                        m.copied_token = false;
                    } else {
                        m.copied_json = false;
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn toggle_enabled(&mut self, next: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();

        let (controller, rt) = {
            let s = app_store(cx).read(cx);
            (s.mcp_controller.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded::<Result<(), String>>(1);
        rt.spawn(async move {
            let res = controller.set_enabled(next).await.map(|_| ());
            let _ = tx.send(res).await;
        });

        let store = app_store(cx);
        cx.spawn(async move |this, cx| {
            let res = rx.recv().await.unwrap_or_else(|_| Err("Task aborted".into()));
            let _ = cx.update(|cx| {
                let _ = this.update(cx, |m, cx| {
                    m.busy = false;
                    cx.notify();
                });
                store.update(cx, |s, cx| match res {
                    Ok(()) => {
                        let msg = if next {
                            "MCP Server started"
                        } else {
                            "MCP Server stopped"
                        };
                        s.push_toast(ToastKind::Success, msg, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, format!("MCP error: {e}"), cx),
                });
            });
        })
        .detach();
    }

    fn apply_port(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let raw = self.port_input.read(cx).value().trim().to_string();
        let Ok(port) = raw.parse::<u16>() else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Invalid port (1–65535)", cx);
            });
            return;
        };
        if port == 0 {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Port must be between 1 and 65535", cx);
            });
            return;
        }

        self.busy = true;
        cx.notify();

        let (controller, rt) = {
            let s = app_store(cx).read(cx);
            (s.mcp_controller.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded::<Result<(), String>>(1);
        rt.spawn(async move {
            let res = controller.set_port(port).await.map(|_| ());
            let _ = tx.send(res).await;
        });

        let store = app_store(cx);
        cx.spawn(async move |this, cx| {
            let res = rx.recv().await.unwrap_or_else(|_| Err("Task aborted".into()));
            let _ = cx.update(|cx| {
                let _ = this.update(cx, |m, cx| {
                    m.busy = false;
                    cx.notify();
                });
                store.update(cx, |s, cx| match res {
                    Ok(()) => s.push_toast(ToastKind::Success, format!("MCP port updated to {port}"), cx),
                    Err(e) => s.push_toast(ToastKind::Error, format!("Failed to update port: {e}"), cx),
                });
            });
        })
        .detach();
    }

    fn regenerate_token(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();

        let (controller, rt) = {
            let s = app_store(cx).read(cx);
            (s.mcp_controller.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded::<Result<(), String>>(1);
        rt.spawn(async move {
            let res = controller.regenerate_token().await.map(|_| ());
            let _ = tx.send(res).await;
        });

        let store = app_store(cx);
        cx.spawn(async move |this, cx| {
            let res = rx.recv().await.unwrap_or_else(|_| Err("Task aborted".into()));
            let _ = cx.update(|cx| {
                let _ = this.update(cx, |m, cx| {
                    m.busy = false;
                    cx.notify();
                });
                store.update(cx, |s, cx| match res {
                    Ok(()) => s.push_toast(ToastKind::Success, "MCP token regenerated", cx),
                    Err(e) => s.push_toast(ToastKind::Error, format!("Failed to regenerate token: {e}"), cx),
                });
            });
        })
        .detach();
    }
}

impl Focusable for McpSettingsModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.port_input.read(cx).focus_handle(cx)
    }
}

impl Render for McpSettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let store = app_store(cx);
        let controller = store.read(cx).mcp_controller.clone();
        let snap = controller.snapshot();
        let is_running = snap.state == McpRuntimeState::Running;
        let is_enabled = snap.settings.enabled;
        let mgmt_enabled = snap.settings.enable_management_tools;

        let status_badge = match snap.state {
            McpRuntimeState::Running => Badge::new("Running").success(),
            McpRuntimeState::Stopped => Badge::new("Stopped"),
            McpRuntimeState::Failed => Badge::new("Failed"),
        };

        let endpoint_text = snap
            .endpoint
            .clone()
            .unwrap_or_else(|| format!("http://127.0.0.1:{}/mcp", snap.settings.port));

        let client_json = controller.client_config_json();
        let preview_json = if self.show_secret {
            client_json.clone()
        } else {
            controller.client_config_json_masked()
        };
        let raw_token = controller.access_token_plain();
        let show_secret = self.show_secret;
        let copied_json = self.copied_json;
        let copied_token = self.copied_token;
        let ent_enable = cx.entity().clone();
        let ent_port = cx.entity().clone();
        let ent_toggle_secret = cx.entity().clone();
        let ent_copy_tok = cx.entity().clone();
        let ent_copy_json = cx.entity().clone();
        let ent_regen = cx.entity().clone();

        div()
            .id("mcp-settings-scroll")
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon("server", 15.0, c.accent))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c.text_primary)
                                            .child("MCP Server (Streamable HTTP & stdio)"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_dim)
                                    .child("Expose live PTY, SSH, SFTP, and Tunnel sessions to external AI agents over localhost."),
                            ),
                    )
                    .child(div().flex_shrink_0().child(status_badge)),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .p_3p5()
                    .rounded_lg()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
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
                                            .text_color(c.text_primary)
                                            .child("Enable Local HTTP Server"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_dim)
                                            .child(format!("Bound to 127.0.0.1 only • Endpoint: {endpoint_text}")),
                                    ),
                            )
                            .child(toggle_switch(
                                "mcp-toggle-enable",
                                is_enabled,
                                move |_, cx| {
                                    ent_enable.update(cx, |this, cx| {
                                        this.toggle_enabled(!is_enabled, cx);
                                    });
                                },
                            )),
                    )
                    .child(div().h(px(1.0)).w_full().bg(c.border_subtle))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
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
                                            .text_color(c.text_primary)
                                            .child("Management Tools (CRUD & Sync)"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_dim)
                                            .child("Allow agents to create/edit/delete SSH profiles, tunnels, saved commands, and trigger sync."),
                                    ),
                            )
                            .child(toggle_switch(
                                "mcp-toggle-mgmt",
                                mgmt_enabled,
                                move |_, cx| {
                                    let s = app_store(cx);
                                    let res = s.read(cx).mcp_controller.set_management_tools(!mgmt_enabled);
                                    s.update(cx, |st, cx| {
                                        if let Err(e) = res {
                                            st.push_toast(ToastKind::Error, e, cx);
                                        }
                                        cx.notify();
                                    });
                                },
                            )),
                    )
                    .child(div().h(px(1.0)).w_full().bg(c.border_subtle))
                    .child({
                        let auto_inject = snap.settings.auto_inject_to_agent;
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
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
                                            .text_color(c.text_primary)
                                            .child("Auto-Inject into AI Agent Sidecar"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_dim)
                                            .child("Automatically wire this MCP server into Antigravity, Claude, and Codex when running."),
                                    ),
                            )
                            .child(toggle_switch(
                                "mcp-toggle-auto-inject",
                                auto_inject,
                                move |_, cx| {
                                    let s = app_store(cx);
                                    let res = s
                                        .read(cx)
                                        .mcp_controller
                                        .set_auto_inject_to_agent(!auto_inject);
                                    s.update(cx, |st, cx| {
                                        if let Err(e) = res {
                                            st.push_toast(ToastKind::Error, e, cx);
                                        }
                                        cx.notify();
                                    });
                                },
                            ))
                    })
                    .child(div().h(px(1.0)).w_full().bg(c.border_subtle))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .child("Listen Port"),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(110.0)).child(self.port_input.clone()))
                                    .child(Button::new("mcp-apply-port", "Apply").on_click(
                                        move |_, cx| {
                                            ent_port.update(cx, |this, cx| {
                                                this.apply_port(cx);
                                            });
                                        },
                                    )),
                            ),
                    ),
            )
            .when_some(snap.failure_reason, |el, reason| {
                el.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(c.bg_tertiary)
                        .border_1()
                        .border_color(p.danger_solid)
                        .text_xs()
                        .text_color(p.danger_text)
                        .child(format!("Error: {reason}")),
                )
            })
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .p_3p5()
                    .rounded_lg()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .child("Client Configuration (Bearer Auth)"),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new(
                                            "mcp-toggle-secret",
                                            if show_secret { "Hide" } else { "Show" },
                                        )
                                        .on_click(move |_, cx| {
                                            ent_toggle_secret.update(cx, |this, cx| {
                                                this.show_secret = !this.show_secret;
                                                cx.notify();
                                            });
                                        }),
                                    )
                                    .child(
                                        Button::new(
                                            "mcp-copy-token",
                                            if copied_token { "Copied!" } else { "Copy Token" },
                                        )
                                        .active(copied_token)
                                        .on_click(move |_, cx| {
                                            let tok = raw_token.clone();
                                            ent_copy_tok.update(cx, |this, cx| {
                                                this.copy_text(tok, true, cx);
                                            });
                                        }),
                                    )
                                    .child(
                                        Button::new(
                                            "mcp-copy-json",
                                            if copied_json {
                                                "Copied!"
                                            } else {
                                                "Copy Client JSON"
                                            },
                                        )
                                        .active(copied_json)
                                        .on_click(move |_, cx| {
                                            let json_text = client_json.clone();
                                            ent_copy_json.update(cx, |this, cx| {
                                                this.copy_text(json_text, false, cx);
                                            });
                                        }),
                                    )
                                    .child(
                                        Button::new("mcp-regen-token", "Regenerate Token").on_click(
                                            move |_, cx| {
                                                ent_regen.update(cx, |this, cx| {
                                                    this.regenerate_token(cx);
                                                });
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .p_2p5()
                            .rounded_md()
                            .bg(c.bg_primary)
                            .border_1()
                            .border_color(c.border_subtle)
                            .text_xs()
                            .text_color(c.text_secondary)
                            .child(preview_json),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_dim)
                            .child(if is_running {
                                "Paste into Claude Code, Cursor, or Codex MCP config. Headless stdio is also available via `kerminal-mcp --stdio`."
                            } else {
                                "Enable the server above to accept connections. Headless stdio is always available via `kerminal-mcp --stdio`."
                            }),
                    ),
            )
    }
}
