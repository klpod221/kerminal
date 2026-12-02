// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    checkbox, chip, field_label, form_field, select_field, Button, Modal, SelectOption, TextInput,
    TextInputAction,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::{
    CreateSSHTunnelRequest, SSHProfile, TunnelType, UpdateSSHTunnelRequest,
};

/// Create / Edit SSH Tunnel modal matching `TunnelModal.vue`.
pub struct TunnelModal {
    editing_id: Option<String>,
    profiles: Vec<SSHProfile>,
    selected_profile_id: Option<String>,
    tunnel_type: TunnelType,
    auto_start: bool,
    name_input: Entity<TextInput>,
    local_host_input: Entity<TextInput>,
    local_port_input: Entity<TextInput>,
    remote_host_input: Entity<TextInput>,
    remote_port_input: Entity<TextInput>,
}

impl TunnelModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_tunnel_id.clone();
        let (existing, profiles) = {
            let s = app_store(cx).read(cx);
            let existing = editing_id.as_ref().and_then(|id| {
                s.tokio_rt
                    .block_on(s.app_state.tunnel_service.get_tunnel(id))
                    .ok()
            });
            let profiles = s
                .tokio_rt
                .block_on(s.app_state.ssh_service.get_ssh_profiles())
                .unwrap_or_default();
            (existing, profiles)
        };

        let selected_profile_id = existing
            .as_ref()
            .map(|t| t.profile_id.clone())
            .or_else(|| profiles.first().map(|p| p.base.id.clone()));
        let tunnel_type = existing
            .as_ref()
            .map(|t| t.tunnel_type.clone())
            .unwrap_or(TunnelType::Local);
        let auto_start = existing.as_ref().map(|t| t.auto_start).unwrap_or(false);

        let name_val = existing.as_ref().map(|t| t.name.clone()).unwrap_or_default();
        let lh_val = existing
            .as_ref()
            .map(|t| t.local_host.clone())
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let lp_val = existing
            .as_ref()
            .map(|t| t.local_port.to_string())
            .unwrap_or_else(|| "8080".to_string());
        let rh_val = existing
            .as_ref()
            .and_then(|t| t.remote_host.clone())
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let rp_val = existing
            .as_ref()
            .and_then(|t| t.remote_port.map(|p| p.to_string()))
            .unwrap_or_else(|| "80".to_string());

        let make_input = |ph: &str, val: String, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut t = TextInput::new(ph, cx).with_on_event(|action, _, cx| {
                    if matches!(action, TextInputAction::Escape) {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }
                });
                t.set_value(val, cx);
                t
            })
        };

        Self {
            editing_id,
            profiles,
            selected_profile_id,
            tunnel_type,
            auto_start,
            name_input: make_input("My Tunnel", name_val, cx),
            local_host_input: make_input("127.0.0.1", lh_val, cx),
            local_port_input: make_input("8080", lp_val, cx),
            remote_host_input: make_input("127.0.0.1", rh_val, cx),
            remote_port_input: make_input("80", rp_val, cx),
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let local_host = self.local_host_input.read(cx).value().trim().to_string();
        let local_port: u16 = self
            .local_port_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(0);
        let Some(profile_id) = self.selected_profile_id.clone() else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Please select an SSH profile", cx);
            });
            return;
        };

        if name.is_empty() || local_host.is_empty() || local_port == 0 {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Error,
                    "Name, Local Host, and valid Local Port are required",
                    cx,
                );
            });
            return;
        }

        let (remote_host, remote_port) = if self.tunnel_type == TunnelType::Dynamic {
            (None, None)
        } else {
            let rh = self.remote_host_input.read(cx).value().trim().to_string();
            let rp: u16 = self
                .remote_port_input
                .read(cx)
                .value()
                .trim()
                .parse()
                .unwrap_or(0);
            if rh.is_empty() || rp == 0 {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Error,
                        "Remote Host and valid Remote Port are required",
                        cx,
                    );
                });
                return;
            }
            (Some(rh), Some(rp))
        };

        let res = {
            let s = app_store(cx).read(cx);
            if let Some(id) = &self.editing_id {
                let req = UpdateSSHTunnelRequest {
                    name: Some(name),
                    description: None,
                    profile_id: Some(profile_id),
                    tunnel_type: Some(self.tunnel_type.clone()),
                    local_host: Some(local_host),
                    local_port: Some(local_port),
                    remote_host,
                    remote_port,
                    auto_start: Some(self.auto_start),
                };
                s.tokio_rt
                    .block_on(s.app_state.tunnel_service.update_tunnel(id, req))
                    .map(|_| ())
            } else {
                let req = CreateSSHTunnelRequest {
                    name,
                    description: None,
                    profile_id,
                    tunnel_type: self.tunnel_type.clone(),
                    local_host,
                    local_port,
                    remote_host,
                    remote_port,
                    auto_start: Some(self.auto_start),
                };
                s.tokio_rt
                    .block_on(s.app_state.tunnel_service.create_tunnel(req))
                    .map(|_| ())
            }
        };

        match res {
            Ok(()) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Success, "Tunnel saved", cx);
                    s.close_modal(cx);
                });
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Failed to save tunnel: {err}"), cx);
                });
            }
        }
    }
}

impl Focusable for TunnelModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for TunnelModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.editing_id.is_some() {
            "Edit SSH Tunnel"
        } else {
            "Create SSH Tunnel"
        };
        let ent_auto = cx.entity().clone();
        let ent_save = cx.entity().clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Tunnel Name *", self.name_input.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(field_label("SSH Profile *"))
                    .child(if self.profiles.is_empty() {
                        div()
                            .text_xs()
                            .text_color(rgb(ROSE_TEXT))
                            .child("Create an SSH profile first")
                            .into_any_element()
                    } else {
                        let profile_options: Vec<SelectOption> = self
                            .profiles
                            .iter()
                            .map(|p| SelectOption::new(p.base.id.clone(), p.display_name()))
                            .collect();
                        let ent = cx.entity().clone();
                        select_field(
                            "tun-profile-select",
                            profile_options,
                            self.selected_profile_id.clone(),
                            "Select SSH Profile",
                            Some("server"),
                            false,
                            move |val, _, cx| {
                                ent.update(cx, |this, cx| {
                                    this.selected_profile_id = Some(val);
                                    cx.notify();
                                });
                            },
                        )
                        .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(field_label("Tunnel Type"))
                    .child(
                        div()
                            .flex()
                            .gap_1p5()
                            .children(
                                [
                                    (TunnelType::Local, "Local (-L)"),
                                    (TunnelType::Remote, "Remote (-R)"),
                                    (TunnelType::Dynamic, "Dynamic SOCKS5 (-D)"),
                                ]
                                .into_iter()
                                .map(|(tt, lbl)| {
                                    let sel = self.tunnel_type == tt;
                                    let ent = cx.entity().clone();
                                    chip(format!("tun-t-{lbl}"), lbl, sel, move |_, cx| {
                                        ent.update(cx, |this, cx| {
                                            this.tunnel_type = tt.clone();
                                            cx.notify();
                                        });
                                    })
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(form_field("Local Host *", self.local_host_input.clone())),
                    )
                    .child(
                        div()
                            .w(px(110.0))
                            .child(form_field("Local Port *", self.local_port_input.clone())),
                    ),
            )
            .when(self.tunnel_type != TunnelType::Dynamic, |el| {
                el.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .child(form_field("Remote Host *", self.remote_host_input.clone())),
                        )
                        .child(
                            div()
                                .w(px(110.0))
                                .child(form_field("Remote Port *", self.remote_port_input.clone())),
                        ),
                )
            })
            .child(checkbox(
                "tun-autostart",
                "Auto-start tunnel on launch",
                self.auto_start,
                move |_, cx| {
                    ent_auto.update(cx, |this, cx| {
                        this.auto_start = !this.auto_start;
                        cx.notify();
                    });
                },
            ));

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("tun-m-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("tun-m-save", "Save Tunnel")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        ent_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new(title, px(520.0), px(580.0), body)
            .icon("route")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
