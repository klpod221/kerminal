// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    icon, parse_hex_color, Badge, Button, Drawer, DrawerPosition, TextInput, TextInputAction,
};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Styled,
    Window,
};
use kerminal_core::models::ssh::profile::AuthMethod;
use kerminal_core::models::ssh::{
    AuthData, CreateSSHProfileRequest, DeleteGroupAction, SSHConfigHost, SSHGroup, SSHProfile,
};
use kerminal_core::services::ssh_config_parser::parse_ssh_config;
use std::collections::HashSet;

/// Left slide-over drawer for SSH Profiles, Groups, and `~/.ssh/config` hosts.
pub struct SshProfileDrawer {
    search_input: Entity<TextInput>,
    profiles: Vec<SSHProfile>,
    groups: Vec<SSHGroup>,
    config_hosts: Vec<SSHConfigHost>,
    collapsed_groups: HashSet<String>,
    pending_delete_profile_id: Option<String>,
    pending_delete_group_id: Option<String>,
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

    fn reload(&mut self, cx: &gpui::App) {
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        if let Ok(list) = rt.block_on(app_state.ssh_service.get_ssh_profiles()) {
            self.profiles = list;
        }
        if let Ok(list) = rt.block_on(app_state.ssh_service.get_ssh_groups()) {
            self.groups = list;
        }
        if let Ok(hosts) = rt.block_on(parse_ssh_config(None)) {
            self.config_hosts = hosts;
        }
    }

    fn delete_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt
                .block_on(s.app_state.ssh_service.delete_ssh_profile(id))
        };
        match res {
            Ok(()) => {
                self.pending_delete_profile_id = None;
                self.reload(cx);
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
        }
    }

    fn delete_group(&mut self, id: &str, cx: &mut Context<Self>) {
        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt.block_on(
                s.app_state
                    .ssh_service
                    .delete_ssh_group(id, DeleteGroupAction::MoveToUngrouped),
            )
        };
        match res {
            Ok(()) => {
                self.pending_delete_group_id = None;
                self.reload(cx);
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
        }
    }

    fn import_config_host(&mut self, host: &SSHConfigHost, cx: &mut Context<Self>) {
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
        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt
                .block_on(s.app_state.ssh_service.create_ssh_profile(req))
        };
        match res {
            Ok(created) => {
                self.reload(cx);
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
        }
    }

    fn render_profile_item(&self, prof: &SSHProfile, cx: &mut Context<Self>) -> impl IntoElement {
        let dot_col = prof
            .color
            .as_deref()
            .and_then(parse_hex_color)
            .unwrap_or(BLUE_400);
        let prof_connect = prof.clone();
        let pid_edit = prof.base.id.clone();
        let pid_del = prof.base.id.clone();
        let is_confirming = self.pending_delete_profile_id.as_deref() == Some(&prof.base.id);
        let entity_del = cx.entity().clone();

        div()
            .id(SharedString::from(format!("ssh-prof-{}", prof.base.id)))
            .p_2p5()
            .rounded_md()
            .bg(rgb(BG_TERTIARY))
            .border_1()
            .border_color(rgb(BORDER_GRAY_800))
            .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                workspace_store(cx).update(cx, |w, cx| w.add_ssh_tab(prof_connect.clone(), cx));
                app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .min_w_0()
                    .child(div().w(px(9.0)).h(px(9.0)).rounded_full().bg(rgb(dot_col)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .truncate()
                                    .child(prof.display_name()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .truncate()
                                    .child(format!("{}@{}:{}", prof.username, prof.host, prof.port)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id(SharedString::from(format!("ssh-edit-{}", prof.base.id)))
                            .p_1()
                            .rounded_sm()
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .child(icon("pencil", 13.0, rgb(TEXT_MUTED)))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_ssh_profile_editor(Some(pid_edit.clone()), cx);
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("ssh-del-{}", prof.base.id)))
                            .px_1p5()
                            .py_1()
                            .rounded_sm()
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
                                    entity_del.update(cx, |this, cx| {
                                        this.delete_profile(&pid_del, cx);
                                    });
                                } else {
                                    let id_copy = pid_del.clone();
                                    entity_del.update(cx, |this, cx| {
                                        this.pending_delete_profile_id = Some(id_copy);
                                        cx.notify();
                                    });
                                }
                                cx.stop_propagation();
                            }),
                    ),
            )
    }
}

impl Focusable for SshProfileDrawer {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshProfileDrawer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search_input.read(cx).value().trim().to_lowercase();
        let matches_profile = |p: &SSHProfile| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.host.to_lowercase().contains(&query)
                || p.username.to_lowercase().contains(&query)
        };

        let mut sections: Vec<gpui::AnyElement> = Vec::new();

        // Grouped profiles
        for grp in &self.groups {
            let group_profiles: Vec<&SSHProfile> = self
                .profiles
                .iter()
                .filter(|p| p.group_id.as_deref() == Some(&grp.base.id) && matches_profile(p))
                .collect();
            if !query.is_empty() && group_profiles.is_empty() {
                continue;
            }
            let is_collapsed = self.collapsed_groups.contains(&grp.base.id);
            let gid_toggle = grp.base.id.clone();
            let gid_edit = grp.base.id.clone();
            let gid_del = grp.base.id.clone();
            let is_del_grp = self.pending_delete_group_id.as_deref() == Some(&grp.base.id);
            let grp_color = grp
                .color
                .as_deref()
                .and_then(parse_hex_color)
                .unwrap_or(BLUE_400);
            let ent_toggle = cx.entity().clone();
            let ent_del = cx.entity().clone();

            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .id(SharedString::from(format!("ssh-grp-{}", grp.base.id)))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                ent_toggle.update(cx, |this, cx| {
                                    if !this.collapsed_groups.remove(&gid_toggle) {
                                        this.collapsed_groups.insert(gid_toggle.clone());
                                    }
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(
                                        if is_collapsed {
                                            "chevron-right"
                                        } else {
                                            "chevron-down"
                                        },
                                        13.0,
                                        rgb(TEXT_MUTED),
                                    ))
                                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(grp_color)))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(format!("{} ({})", grp.name, group_profiles.len())),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "grp-edit-{}",
                                                grp.base.id
                                            )))
                                            .p_1()
                                            .rounded_sm()
                                            .hover(|s| s.bg(rgb(BG_TERTIARY)))
                                            .child(icon("pencil", 12.0, rgb(TEXT_MUTED)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                app_store(cx).update(cx, |s, cx| {
                                                    s.open_ssh_group_editor(
                                                        Some(gid_edit.clone()),
                                                        cx,
                                                    );
                                                });
                                                cx.stop_propagation();
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "grp-del-{}",
                                                grp.base.id
                                            )))
                                            .px_1()
                                            .py_0p5()
                                            .rounded_sm()
                                            .hover(|s| s.bg(rgba(0xef444422)))
                                            .child(if is_del_grp {
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(ROSE_TEXT))
                                                    .child("Del?")
                                                    .into_any_element()
                                            } else {
                                                icon("trash-2", 12.0, rgb(ROSE_TEXT))
                                                    .into_any_element()
                                            })
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                if is_del_grp {
                                                    ent_del.update(cx, |this, cx| {
                                                        this.delete_group(&gid_del, cx);
                                                    });
                                                } else {
                                                    let id_c = gid_del.clone();
                                                    ent_del.update(cx, |this, cx| {
                                                        this.pending_delete_group_id = Some(id_c);
                                                        cx.notify();
                                                    });
                                                }
                                                cx.stop_propagation();
                                            }),
                                    ),
                            ),
                    )
                    .when(!is_collapsed, |el| {
                        el.child(
                            div()
                                .pl_3()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .children(
                                    group_profiles
                                        .into_iter()
                                        .map(|p| self.render_profile_item(p, cx)),
                                ),
                        )
                    })
                    .into_any_element(),
            );
        }

        // Ungrouped profiles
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
                            .text_color(rgb(TEXT_DIM))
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

        // ~/.ssh/config hosts
        let filtered_hosts: Vec<SSHConfigHost> = self
            .config_hosts
            .iter()
            .filter(|h| {
                query.is_empty()
                    || h.name.to_lowercase().contains(&query)
                    || h.hostname.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        if !filtered_hosts.is_empty() {
            let ent_imp = cx.entity().clone();
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .px_2()
                            .pt_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_DIM))
                            .child("From ~/.ssh/config"),
                    )
                    .children(filtered_hosts.into_iter().enumerate().map(|(idx, host)| {
                        let host_conn = host.clone();
                        let host_imp = host.clone();
                        let ent_i = ent_imp.clone();
                        div()
                            .id(SharedString::from(format!("ssh-cfg-{idx}")))
                            .p_2()
                            .rounded_md()
                            .bg(rgb(BG_TERTIARY))
                            .border_1()
                            .border_color(rgb(BORDER_GRAY_800))
                            .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if host_conn.requires_password() {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.open_ssh_config_password(host_conn.clone(), cx);
                                    });
                                } else {
                                    workspace_store(cx).update(cx, |w, cx| {
                                        w.add_ssh_config_tab(host_conn.clone(), None, cx);
                                    });
                                    app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
                                }
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(icon("server", 13.0, rgb(TEXT_MUTED)))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .truncate()
                                                    .child(host.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_DIM))
                                                    .truncate()
                                                    .child(format!(
                                                        "{}@{}:{}",
                                                        host.user.as_deref().unwrap_or("user"),
                                                        host.hostname,
                                                        host.port
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(Badge::new("Config"))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("cfg-imp-{idx}")))
                                            .p_1()
                                            .rounded_sm()
                                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                            .child(icon("download", 12.0, rgb(BLUE_400)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                ent_i.update(cx, |this, cx| {
                                                    this.import_config_host(&host_imp, cx);
                                                });
                                                cx.stop_propagation();
                                            }),
                                    ),
                            )
                    }))
                    .into_any_element(),
            );
        }

        let body = if sections.is_empty() {
            div()
                .p_6()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(icon("server", 24.0, rgb(TEXT_MUTED)))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("No SSH profiles found"),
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
