// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{
    checkbox, chip, field_label, form_field, select_field, Button, Modal, SelectOption, TextInput,
    TextInputAction,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::{
    CreateSSHTunnelRequest, SSHProfile, TunnelType, UpdateSSHTunnelRequest,
};

/// Create / Edit SSH Tunnel modal.
pub struct TunnelModal {
    editing_id: Option<String>,
    profiles: Vec<SSHProfile>,
    selected_profile_id: Option<String>,
    tunnel_type: TunnelType,
    auto_start: bool,
    saving: bool,
    name_input: Entity<TextInput>,
    local_host_input: Entity<TextInput>,
    local_port_input: Entity<TextInput>,
    remote_host_input: Entity<TextInput>,
    remote_port_input: Entity<TextInput>,
}

impl TunnelModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_tunnel_id.clone();
        let make_input = |ph: &str, val: &str, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut t = TextInput::new(ph, cx).with_on_event(|action, _, cx| {
                    if matches!(action, TextInputAction::Escape) {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }
                });
                if !val.is_empty() {
                    t.set_value(val, cx);
                }
                t
            })
        };

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let eid = editing_id.clone();
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let existing = match eid {
                    Some(ref id) => app_state.tunnel_service.get_tunnel(id).await.ok(),
                    None => None,
                };
                let profiles = app_state
                    .ssh_service
                    .get_ssh_profiles()
                    .await
                    .unwrap_or_default();
                (existing, profiles)
            },
            |this, (existing, profiles), cx| {
                this.selected_profile_id = existing
                    .as_ref()
                    .map(|t| t.profile_id.clone())
                    .or_else(|| profiles.first().map(|p| p.base.id.clone()));
                if let Some(t) = existing {
                    this.tunnel_type = t.tunnel_type;
                    this.auto_start = t.auto_start;
                    this.name_input.update(cx, |i, cx| i.set_value(t.name, cx));
                    this.local_host_input
                        .update(cx, |i, cx| i.set_value(t.local_host, cx));
                    this.local_port_input
                        .update(cx, |i, cx| i.set_value(t.local_port.to_string(), cx));
                    if let Some(rh) = t.remote_host {
                        this.remote_host_input.update(cx, |i, cx| i.set_value(rh, cx));
                    }
                    if let Some(rp) = t.remote_port {
                        this.remote_port_input
                            .update(cx, |i, cx| i.set_value(rp.to_string(), cx));
                    }
                }
                this.profiles = profiles;
                cx.notify();
            },
        );

        Self {
            editing_id,
            profiles: Vec::new(),
            selected_profile_id: None,
            tunnel_type: TunnelType::Local,
            auto_start: false,
            saving: false,
            name_input: make_input("My Tunnel", "", cx),
            local_host_input: make_input("127.0.0.1", "127.0.0.1", cx),
            local_port_input: make_input("8080", "8080", cx),
            remote_host_input: make_input("127.0.0.1", "127.0.0.1", cx),
            remote_port_input: make_input("80", "80", cx),
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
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

        self.saving = true;
        cx.notify();

        let editing_id = self.editing_id.clone();
        let tunnel_type = self.tunnel_type.clone();
        let auto_start = self.auto_start;
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                if let Some(id) = editing_id {
                    let req = UpdateSSHTunnelRequest {
                        name: Some(name),
                        description: None,
                        profile_id: Some(profile_id),
                        tunnel_type: Some(tunnel_type),
                        local_host: Some(local_host),
                        local_port: Some(local_port),
                        remote_host,
                        remote_port,
                        auto_start: Some(auto_start),
                    };
                    app_state
                        .tunnel_service
                        .update_tunnel(&id, req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                } else {
                    let req = CreateSSHTunnelRequest {
                        name,
                        description: None,
                        profile_id,
                        tunnel_type,
                        local_host,
                        local_port,
                        remote_host,
                        remote_port,
                        auto_start: Some(auto_start),
                    };
                    app_state
                        .tunnel_service
                        .create_tunnel(req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            },
            |this, res, cx| {
                this.saving = false;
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
                        cx.notify();
                    }
                }
            },
        );
    }
}

impl Focusable for TunnelModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for TunnelModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let p = StatusPalette::for_theme(&theme);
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
                            .text_color(p.rose_text)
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
