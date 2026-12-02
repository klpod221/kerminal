// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Window,
};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::ssh::{SSHProfile, TunnelStatus, TunnelType, TunnelWithStatus};

/// SSH Tunnels Manager modal matching `TunnelList.vue`.
pub struct TunnelListModal {
    tunnels: Vec<TunnelWithStatus>,
    profiles: Vec<SSHProfile>,
    pending_delete_id: Option<String>,
}

impl TunnelListModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |this, _, cx| {
            this.reload(cx);
            cx.notify();
        })
        .detach();

        let mut modal = Self {
            tunnels: Vec::new(),
            profiles: Vec::new(),
            pending_delete_id: None,
        };
        modal.reload(cx);
        modal
    }

    fn reload(&mut self, cx: &gpui::App) {
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        if let Ok(list) = rt.block_on(app_state.tunnel_service.get_all_tunnels_with_status()) {
            self.tunnels = list;
        }
        if let Ok(list) = rt.block_on(app_state.ssh_service.get_ssh_profiles()) {
            self.profiles = list;
        }
    }

    fn toggle_tunnel(&mut self, id: String, is_running: bool, cx: &mut Context<Self>) {
        let res = {
            let s = app_store(cx).read(cx);
            if is_running {
                s.tokio_rt
                    .block_on(s.app_state.tunnel_service.stop_tunnel(id))
            } else {
                s.tokio_rt.block_on(
                    s.app_state
                        .tunnel_service
                        .start_tunnel(id, get_default_known_hosts_path()),
                )
            }
        };
        match res {
            Ok(()) => {
                self.reload(cx);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Success,
                        if is_running {
                            "Tunnel stopped"
                        } else {
                            "Tunnel started"
                        },
                        cx,
                    );
                });
                cx.notify();
            }
            Err(err) => {
                self.reload(cx);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Tunnel error: {err}"), cx);
                });
                cx.notify();
            }
        }
    }

    fn delete_tunnel(&mut self, id: &str, cx: &mut Context<Self>) {
        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt
                .block_on(s.app_state.tunnel_service.delete_tunnel(id))
        };
        match res {
            Ok(()) => {
                self.pending_delete_id = None;
                self.reload(cx);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Info, "Tunnel deleted", cx);
                });
                cx.notify();
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                });
            }
        }
    }
}

impl Render for TunnelListModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity_refresh = cx.entity().clone();
        let pending_del = self.pending_delete_id.clone();

        let body = if self.tunnels.is_empty() {
            div()
                .p_8()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(icon("route", 28.0, rgb(TEXT_MUTED)))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("No SSH Tunnels"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("Create Local, Remote, or Dynamic SOCKS5 port forwarding tunnels."),
                )
                .into_any_element()
        } else {
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.tunnels.iter().map(|item| {
                    let t = &item.tunnel;
                    let tid = t.base.id.clone();
                    let tid_toggle = tid.clone();
                    let tid_edit = tid.clone();
                    let tid_del = tid.clone();
                    let is_running = item.status == TunnelStatus::Running;
                    let is_confirming = pending_del.as_deref() == Some(&tid);

                    let prof_name = self
                        .profiles
                        .iter()
                        .find(|p| p.base.id == t.profile_id)
                        .map(|p| p.display_name())
                        .unwrap_or_else(|| "Unknown Profile".to_string());

                    let type_label = match t.tunnel_type {
                        TunnelType::Local => "Local (-L)",
                        TunnelType::Remote => "Remote (-R)",
                        TunnelType::Dynamic => "Dynamic (-D)",
                    };

                    let route_desc = match t.tunnel_type {
                        TunnelType::Dynamic => {
                            format!("SOCKS5 {}:{} via {}", t.local_host, t.local_port, prof_name)
                        }
                        TunnelType::Local | TunnelType::Remote => {
                            format!(
                                "{}:{} -> {}:{} via {}",
                                t.local_host,
                                t.local_port,
                                t.remote_host.as_deref().unwrap_or("127.0.0.1"),
                                t.remote_port.unwrap_or(0),
                                prof_name
                            )
                        }
                    };

                    let status_badge = match item.status {
                        TunnelStatus::Running => Badge::new("Running").success(),
                        TunnelStatus::Starting => Badge::new("Starting").accent(),
                        TunnelStatus::Error => Badge::new("Error").danger(),
                        TunnelStatus::Stopped => Badge::new("Stopped"),
                    };

                    let ent_toggle = cx.entity().clone();
                    let ent_del = cx.entity().clone();

                    div()
                        .id(SharedString::from(format!("tunnel-row-{tid}")))
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(BG_SECONDARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .truncate()
                                                .child(t.name.clone()),
                                        )
                                        .child(Badge::new(type_label).accent())
                                        .child(status_badge),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .truncate()
                                        .child(route_desc),
                                )
                                .when_some(item.error_message.clone(), |el, err| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(ROSE_TEXT))
                                            .truncate()
                                            .child(err),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("tun-toggle-{tid}")))
                                        .p_1p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                        .child(icon(
                                            if is_running { "square" } else { "play" },
                                            13.0,
                                            if is_running {
                                                rgb(AMBER_TEXT)
                                            } else {
                                                rgb(0x34d399)
                                            },
                                        ))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            ent_toggle.update(cx, |this, cx| {
                                                this.toggle_tunnel(
                                                    tid_toggle.clone(),
                                                    is_running,
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("tun-edit-{tid}")))
                                        .p_1p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                        .child(icon("pencil", 13.0, rgb(TEXT_MUTED)))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_tunnel_editor(Some(tid_edit.clone()), cx);
                                            });
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("tun-del-{tid}")))
                                        .px_1p5()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .when(is_confirming, |el| el.bg(rgba(0xef444433)))
                                        .hover(|s| s.bg(rgba(0xef444422)))
                                        .child(if is_confirming {
                                            div()
                                                .text_xs()
                                                .text_color(rgb(ROSE_TEXT))
                                                .child("Confirm?")
                                                .into_any_element()
                                        } else {
                                            icon("trash-2", 13.0, rgb(ROSE_TEXT)).into_any_element()
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            if is_confirming {
                                                ent_del.update(cx, |this, cx| {
                                                    this.delete_tunnel(&tid_del, cx);
                                                });
                                            } else {
                                                let id_c = tid_del.clone();
                                                ent_del.update(cx, |this, cx| {
                                                    this.pending_delete_id = Some(id_c);
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                ),
                        )
                }))
                .into_any_element()
        };

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                Button::new("tun-refresh", "Refresh")
                    .icon("refresh-cw")
                    .on_click(move |_, cx| {
                        entity_refresh.update(cx, |this, cx| {
                            this.reload(cx);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Button::new("tun-close", "Close").on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }))
                    .child(
                        Button::new("tun-new", "New Tunnel")
                            .primary()
                            .icon("plus")
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| s.open_tunnel_editor(None, cx));
                            }),
                    ),
            );

        Modal::new("SSH Tunnels", px(660.0), px(580.0), body)
            .icon("route")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
