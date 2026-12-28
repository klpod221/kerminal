// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::SshProfileDrawer;
use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{confirm_delete_button, icon, parse_hex_color, Badge};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, AnyElement, Context, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, Styled,
};
use kerminal_core::models::ssh::{SSHConfigHost, SSHGroup, SSHProfile};

impl SshProfileDrawer {
    pub(super) fn render_profile_item(
        &self,
        prof: &SSHProfile,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let dot_col = prof
            .color
            .as_deref()
            .and_then(parse_hex_color)
            .unwrap_or(0x60a5fa);
        let prof_connect = prof.clone();
        let pid_sftp = prof.base.id.clone();
        let pid_edit = prof.base.id.clone();
        let pid_del = prof.base.id.clone();
        let is_confirming = self.pending_delete_profile_id.as_deref() == Some(&prof.base.id);
        let entity_del = cx.entity().clone();

        div()
            .id(SharedString::from(format!("ssh-prof-{}", prof.base.id)))
            .p_2p5()
            .rounded_md()
            .bg(c.bg_tertiary)
            .border_1()
            .border_color(c.border_subtle)
            .hover(|s| s.border_color(c.accent_border))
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
                    .child(icon("server", 14.0, gpui::rgb(dot_col)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .truncate()
                                    .child(prof.display_name()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_dim)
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
                            .id(SharedString::from(format!("ssh-sftp-{}", prof.base.id)))
                            .p_1()
                            .rounded_sm()
                            .hover(|s| s.bg(c.surface_hover))
                            .child(icon("folder-open", 13.0, c.accent))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_sftp_with_profile(pid_sftp.clone(), cx);
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("ssh-edit-{}", prof.base.id)))
                            .p_1()
                            .rounded_sm()
                            .hover(|s| s.bg(c.surface_hover))
                            .child(icon("pencil", 13.0, c.text_muted))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_ssh_profile_editor(Some(pid_edit.clone()), cx);
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .child(confirm_delete_button(
                        format!("ssh-del-{}", prof.base.id),
                        is_confirming,
                        move |_, cx| {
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
                        },
                    )),
            )
    }

    pub(super) fn render_group_section(
        &self,
        grp: &SSHGroup,
        group_profiles: Vec<&SSHProfile>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let is_collapsed = self.collapsed_groups.contains(&grp.base.id);
        let gid_toggle = grp.base.id.clone();
        let gid_edit = grp.base.id.clone();
        let gid_del = grp.base.id.clone();
        let is_del_grp = self.pending_delete_group_id.as_deref() == Some(&grp.base.id);
        let grp_color = grp
            .color
            .as_deref()
            .and_then(parse_hex_color)
            .unwrap_or(0x60a5fa);
        let ent_toggle = cx.entity().clone();
        let ent_del = cx.entity().clone();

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
                    .hover(|s| s.bg(c.surface_hover))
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
                                c.text_muted,
                            ))
                            .child(icon(
                                if is_collapsed {
                                    "folder"
                                } else {
                                    "folder-open"
                                },
                                13.0,
                                gpui::rgb(grp_color),
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_secondary)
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
                                    .id(SharedString::from(format!("grp-edit-{}", grp.base.id)))
                                    .p_1()
                                    .rounded_sm()
                                    .hover(|s| s.bg(c.bg_tertiary))
                                    .child(icon("pencil", 12.0, c.text_muted))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        app_store(cx).update(cx, |s, cx| {
                                            s.open_ssh_group_editor(Some(gid_edit.clone()), cx);
                                        });
                                        cx.stop_propagation();
                                    }),
                            )
                            .child(confirm_delete_button(
                                format!("grp-del-{}", grp.base.id),
                                is_del_grp,
                                move |_, cx| {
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
                                },
                            )),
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
            .into_any_element()
    }

    pub(super) fn render_config_host_item(
        &self,
        idx: usize,
        host: SSHConfigHost,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let host_conn = host.clone();
        let host_imp = host.clone();
        let ent_i = cx.entity().clone();

        div()
            .id(SharedString::from(format!("ssh-cfg-{idx}")))
            .p_2()
            .rounded_md()
            .bg(c.bg_tertiary)
            .border_1()
            .border_color(c.border_subtle)
            .hover(|s| s.border_color(c.accent_border))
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
                    .child(icon("server", 13.0, c.text_muted))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_primary)
                                    .truncate()
                                    .child(host.name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_dim)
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
                            .hover(|s| s.bg(c.surface_hover))
                            .child(icon("download", 12.0, c.accent))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                ent_i.update(cx, |this, cx| {
                                    this.import_config_host(&host_imp, cx);
                                });
                                cx.stop_propagation();
                            }),
                    ),
            )
    }
}
