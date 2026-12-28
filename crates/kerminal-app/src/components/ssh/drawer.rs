// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod items;

use crate::state::{app_store, ToastKind};
use crate::ui::{empty_state, icon, Button, Drawer, DrawerPosition, TextInput, TextInputAction};
use gpui::{
    div, AnyElement, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
};
use kerminal_core::models::ssh::profile::AuthMethod;
use kerminal_core::models::ssh::{
    AuthData, CreateSSHProfileRequest, DeleteGroupAction, SSHConfigHost, SSHGroup, SSHProfile,
};
use kerminal_core::services::ssh_config_parser::parse_ssh_config;
use std::collections::HashSet;

use crate::theme::Theme;

/// Left slide-over drawer for SSH Profiles, Groups, and `~/.ssh/config` hosts.
pub struct SshProfileDrawer {
    pub(super) search_input: Entity<TextInput>,
    pub(super) profiles: Vec<SSHProfile>,
    pub(super) groups: Vec<SSHGroup>,
    pub(super) config_hosts: Vec<SSHConfigHost>,
    pub(super) collapsed_groups: HashSet<String>,
    pub(super) pending_delete_profile_id: Option<String>,
    pub(super) pending_delete_group_id: Option<String>,
}

impl SshProfileDrawer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |this, _, cx| {
            this.reload(cx);
            cx.notify();
        })
        .detach();

        let entity = cx.entity().clone();
        let search_input = cx.new(|cx| {
            TextInput::new("Search SSH profiles or hosts...", cx)
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Changed => {
                        entity.update(cx, |_, cx| cx.notify());
                    }
                    TextInputAction::Escape => {
                        app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
                    }
                    _ => {}
                })
        });

        let mut drawer = Self {
            search_input,
            profiles: Vec::new(),
            groups: Vec::new(),
            config_hosts: Vec::new(),
            collapsed_groups: HashSet::new(),
            pending_delete_profile_id: None,
            pending_delete_group_id: None,
        };
        drawer.reload(cx);
        drawer
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (app_state, rt, show_ssh_config) = {
            let s = app_store(cx).read(cx);
            (
                s.app_state.clone(),
                s.tokio_rt.clone(),
                s.show_ssh_config_hosts,
            )
        };
        if !show_ssh_config {
            self.config_hosts.clear();
        }
        rt.spawn_to_gpui(
            cx,
            async move {
                let profiles = app_state.ssh_service.get_ssh_profiles().await.ok();
                let groups = app_state.ssh_service.get_ssh_groups().await.ok();
                let hosts = if show_ssh_config {
                    parse_ssh_config(None).await.ok()
                } else {
                    Some(Vec::new())
                };
                (profiles, groups, hosts)
            },
            |this, (profiles, groups, hosts), cx| {
                if let Some(list) = profiles {
                    this.profiles = list;
                }
                if let Some(list) = groups {
                    this.groups = list;
                }
                if let Some(hosts) = hosts {
                    this.config_hosts = hosts;
                }
                cx.notify();
            },
        );
    }

    pub(super) fn delete_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_string();
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                app_state
                    .ssh_service
                    .delete_ssh_profile(&id)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.pending_delete_profile_id = None;
                    this.reload(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Info, "SSH profile deleted", cx);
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

    pub(super) fn delete_group(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_string();
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                app_state
                    .ssh_service
                    .delete_ssh_group(&id, DeleteGroupAction::MoveToUngrouped)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.pending_delete_group_id = None;
                    this.reload(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Info, "SSH group deleted", cx);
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

    pub(super) fn import_config_host(&mut self, host: &SSHConfigHost, cx: &mut Context<Self>) {
        let username = host
            .user
            .clone()
            .unwrap_or_else(|| std::env::var("USER").unwrap_or_else(|_| "root".to_string()));
        let req = CreateSSHProfileRequest {
            name: host.name.clone(),
            host: host.hostname.clone(),
            port: Some(host.port),
            username,
            group_id: None,
            auth_method: AuthMethod::Password,
            auth_data: AuthData::default(),
            timeout: Some(30),
            keep_alive: Some(true),
            compression: Some(false),
            proxy: None,
            jump_hosts: None,
            color: Some("#3b82f6".to_string()),
            description: Some(format!("Imported from ~/.ssh/config ({})", host.name)),
            command: None,
            working_dir: None,
            env: None,
        };
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                app_state
                    .ssh_service
                    .create_ssh_profile(req)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(created) => {
                    this.reload(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Success,
                            format!("Imported '{}' — edit auth if needed", created.name),
                            cx,
                        );
                    });
                    cx.notify();
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Import failed: {err}"), cx);
                    });
                }
            },
        );
    }
}

impl Focusable for SshProfileDrawer {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshProfileDrawer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let query = self.search_input.read(cx).value().trim().to_lowercase();
        let matches_profile = |p: &SSHProfile| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.host.to_lowercase().contains(&query)
                || p.username.to_lowercase().contains(&query)
        };

        let mut sections: Vec<AnyElement> = Vec::new();

        for grp in &self.groups {
            let group_profiles: Vec<&SSHProfile> = self
                .profiles
                .iter()
                .filter(|p| p.group_id.as_deref() == Some(&grp.base.id) && matches_profile(p))
                .collect();
            if !query.is_empty() && group_profiles.is_empty() {
                continue;
            }
            sections.push(self.render_group_section(grp, group_profiles, cx));
        }

        let ungrouped: Vec<&SSHProfile> = self
            .profiles
            .iter()
            .filter(|p| p.group_id.is_none() && matches_profile(p))
            .collect();
        if !ungrouped.is_empty() {
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .px_2()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_dim)
                            .child("Profiles"),
                    )
                    .children(
                        ungrouped
                            .into_iter()
                            .map(|p| self.render_profile_item(p, cx)),
                    )
                    .into_any_element(),
            );
        }

        let show_ssh_config = app_store(cx).read(cx).show_ssh_config_hosts;
        let filtered_hosts: Vec<SSHConfigHost> = if show_ssh_config {
            self.config_hosts
                .iter()
                .filter(|h| {
                    query.is_empty()
                        || h.name.to_lowercase().contains(&query)
                        || h.hostname.to_lowercase().contains(&query)
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        if !show_ssh_config || !filtered_hosts.is_empty() {
            let mut section = div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .px_2()
                        .pt_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_dim)
                                .child("From ~/.ssh/config"),
                        )
                        .child(
                            div()
                                .id("ssh-toggle-config")
                                .p_1()
                                .rounded_md()
                                .cursor_pointer()
                                .hover(|s| s.bg(c.bg_tertiary))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_show_ssh_config_hosts(!show_ssh_config, cx);
                                    });
                                })
                                .child(icon(
                                    if show_ssh_config { "eye" } else { "eye-off" },
                                    13.0,
                                    c.text_dim,
                                )),
                        ),
                );
            if show_ssh_config {
                section = section.children(
                    filtered_hosts
                        .into_iter()
                        .enumerate()
                        .map(|(idx, host)| self.render_config_host_item(idx, host, cx)),
                );
            }
            sections.push(section.into_any_element());
        }

        let body = if sections.is_empty() {
            empty_state(
                "server",
                "No SSH Profiles",
                "Create your first SSH profile or add hosts to ~/.ssh/config.",
                None,
            )
            .into_any_element()
        } else {
            div()
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .children(sections)
                .into_any_element()
        };

        Drawer::new("SSH Profiles", body)
            .position(DrawerPosition::Left)
            .icon("server")
            .header_action(self.search_input.clone())
            .footer(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(
                        Button::new("ssh-new-group", "New Group")
                            .icon("folder-plus")
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_ssh_group_editor(None, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("ssh-new-profile", "New Profile")
                            .primary()
                            .icon("plus")
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_ssh_profile_editor(None, cx);
                                });
                            }),
                    ),
            )
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
            })
    }
}
