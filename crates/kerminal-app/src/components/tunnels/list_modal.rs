// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{confirm_delete_button, empty_state, icon, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Window,
};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::ssh::{SSHProfile, TunnelStatus, TunnelType, TunnelWithStatus};

/// SSH Tunnels Manager modal.
pub struct TunnelListModal {
    tunnels: Vec<TunnelWithStatus>,
    profiles: Vec<SSHProfile>,
    pending_delete_id: Option<String>,
    busy_tunnel_id: Option<String>,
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
            busy_tunnel_id: None,
        };
        modal.reload(cx);
        modal
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                let tunnels = app_state
                    .tunnel_service
                    .get_all_tunnels_with_status()
                    .await
                    .ok();
                let profiles = app_state.ssh_service.get_ssh_profiles().await.ok();
                (tunnels, profiles)
            },
            |this, (tunnels, profiles), cx| {
                if let Some(list) = tunnels {
                    this.tunnels = list;
                }
                if let Some(list) = profiles {
                    this.profiles = list;
                }
                cx.notify();
            },
        );
    }

    fn toggle_tunnel(&mut self, id: String, is_running: bool, cx: &mut Context<Self>) {
        if self.busy_tunnel_id.is_some() {
            return;
        }
        self.busy_tunnel_id = Some(id.clone());
        cx.notify();

        let (service, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.tunnel_service.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded::<Result<(), String>>(1);

        rt.spawn(async move {
            let res = if is_running {
                service.stop_tunnel(id).await
            } else {
                service
                    .start_tunnel(id, get_default_known_hosts_path())
                    .await
            };
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |modal, cx| {
                modal.busy_tunnel_id = None;
                modal.reload(cx);
                match res {
                    Ok(()) => {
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
                    }
                    Err(err) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Tunnel error: {err}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_tunnel(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_string();
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                app_state
                    .tunnel_service
                    .delete_tunnel(&id)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.pending_delete_id = None;
                    this.reload(cx);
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
            },
        );
    }
}

impl Render for TunnelListModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let entity_refresh = cx.entity().clone();
        let pending_del = self.pending_delete_id.clone();
        let busy_id = self.busy_tunnel_id.clone();

        let body = if self.tunnels.is_empty() {
            empty_state(
                "route",
                "No SSH Tunnels",
                "Create Local, Remote, or Dynamic SOCKS5 port forwarding tunnels.",
                None,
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
                    let is_busy = busy_id.as_deref() == Some(&tid);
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

                    let status_badge = if is_busy {
                        Badge::new("Working...").accent()
                    } else {
                        match item.status {
                            TunnelStatus::Running => Badge::new("Running").success(),
                            TunnelStatus::Starting => Badge::new("Starting").accent(),
                            TunnelStatus::Error => Badge::new("Error").danger(),
                            TunnelStatus::Stopped => Badge::new("Stopped"),
                        }
                    };

                    let ent_toggle = cx.entity().clone();
                    let ent_del = cx.entity().clone();

                    div()
                        .id(SharedString::from(format!("tunnel-row-{tid}")))
                        .p_3()
                        .rounded_lg()
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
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
                                                .text_color(c.text_primary)
                                                .truncate()
                                                .child(t.name.clone()),
                                        )
                                        .child(Badge::new(type_label).accent())
                                        .child(status_badge),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_dim)
                                        .truncate()
                                        .child(route_desc),
                                )
                                .when_some(item.error_message.clone(), |el, err| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(p.rose_text)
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
                                        .hover(|s| s.bg(c.surface_hover))
                                        .child(icon(
                                            if is_running { "square" } else { "play" },
                                            13.0,
                                            if is_running {
                                                p.amber_text
                                            } else {
                                                p.success_text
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
                                        .hover(|s| s.bg(c.surface_hover))
                                        .child(icon("pencil", 13.0, c.text_muted))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_tunnel_editor(Some(tid_edit.clone()), cx);
                                            });
                                        }),
                                )
                                .child(confirm_delete_button(
                                    format!("tun-del-{tid}"),
                                    is_confirming,
                                    move |_, cx| {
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
                                    },
                                )),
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
