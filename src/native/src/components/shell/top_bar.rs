// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveDrawer, ActiveModal, ActiveView};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Button};
use crate::workspace::layout::BroadcastScope;
use crate::workspace::tab_bar::open_broadcast_scope_menu;
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, App, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Styled,
};

fn nav_icon_btn(
    id: &'static str,
    icon_name: &'static str,
    active: bool,
    target: ActiveView,
    cx: &App,
) -> impl IntoElement {
    let store = app_store(cx);
    let icon_color = if active {
        rgb(TEXT_PRIMARY)
    } else {
        rgb(TEXT_MUTED)
    };
    div()
        .id(id)
        .h(px(36.0))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(if active {
            rgb(BORDER_GRAY_800)
        } else {
            rgb(BG_PRIMARY)
        })
        .hover(|s| s.bg(rgb(BORDER_GRAY_800)))
        .child(icon(icon_name, 16.0, icon_color))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            store.update(cx, |s, cx| s.set_active_view(target, cx));
        })
}

fn modal_icon_btn(
    id: &'static str,
    icon_name: &'static str,
    active: bool,
    modal: ActiveModal,
    cx: &App,
) -> impl IntoElement {
    let store = app_store(cx);
    Button::icon_only(id, icon_name)
        .active(active)
        .on_click(move |_, cx| {
            store.update(cx, |s, cx| s.open_modal(modal, cx));
        })
}

pub fn render_top_bar(cx: &App) -> impl IntoElement {
    let store_entity = app_store(cx);
    let store = store_entity.read(cx);
    let active_view = store.active_view;
    let active_drawer = store.active_drawer;
    let active_modal = store.active_modal;
    let has_update = store.latest_update.as_ref().is_some_and(|u| u.available);
    let guard_enabled = store.settings.security_protection_enabled;
    let store_dash = store_entity.clone();
    let store_ssh = store_entity.clone();
    let store_tp = store_entity.clone();
    let store_sec = store_entity.clone();

    let ws_entity = workspace_store(cx);
    let (broadcast_enabled, broadcast_scope, selected_bc_count) = {
        let w = ws_entity.read(cx);
        (
            w.broadcast.is_enabled,
            w.broadcast.scope,
            w.broadcast.selected_tab_ids.len(),
        )
    };
    let ws_bc = ws_entity.clone();

    div()
        .h(px(36.0))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .bg(rgb(BG_PRIMARY))
        .border_b_1()
        .border_color(rgb(BORDER_GRAY_800))
        // Left: Home (logo), Workspace, SFTP | SSH Profiles, Terminal Profiles
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .id("nav-home")
                        .h(px(36.0))
                        .px_3()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(rgb(BG_PRIMARY))
                        .hover(|s| s.bg(rgb(BORDER_GRAY_800)))
                        .child(img("images/logo_250.png").size(px(16.0)))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            store_dash.update(cx, |s, cx| s.set_active_view(ActiveView::Workspace, cx));
                        }),
                )
                .child(nav_icon_btn(
                    "nav-workspace",
                    "layout-grid",
                    active_view == ActiveView::Workspace,
                    ActiveView::Workspace,
                    cx,
                ))
                .child(nav_icon_btn(
                    "nav-sftp",
                    "folder-open",
                    active_view == ActiveView::Sftp,
                    ActiveView::Sftp,
                    cx,
                ))
                .child(div().w(px(1.0)).h(px(20.0)).bg(rgb(BORDER_GRAY_700)))
                .child(
                    Button::icon_only("top-ssh-profiles", "server")
                        .active(active_drawer == ActiveDrawer::SshProfiles)
                        .on_click(move |_, cx| {
                            store_ssh.update(cx, |s, cx| {
                                s.open_drawer(ActiveDrawer::SshProfiles, cx);
                            });
                        }),
                )
                .child(
                    Button::icon_only("top-term-profiles", "terminal")
                        .active(active_drawer == ActiveDrawer::TerminalProfiles)
                        .on_click(move |_, cx| {
                            store_tp.update(cx, |s, cx| {
                                s.open_drawer(ActiveDrawer::TerminalProfiles, cx);
                            });
                        }),
                ),
        )
        // Center: SyncStatusIndicator slot (clean like TopBar.vue)
        .child(div())
        // Right: Command Palette + TopBar.vue icon strip
        .child(
            div()
                .pr_1()
                .flex()
                .items_center()
                .gap_0p5()
                .child(modal_icon_btn(
                    "top-palette",
                    "search",
                    active_modal == ActiveModal::CommandPalette,
                    ActiveModal::CommandPalette,
                    cx,
                ))
                .child({
                    let store_sc = store_entity.clone();
                    Button::icon_only("top-saved-cmds", "file-code")
                        .active(active_drawer == ActiveDrawer::SavedCommands)
                        .on_click(move |_, cx| {
                            store_sc.update(cx, |s, cx| {
                                s.open_drawer(ActiveDrawer::SavedCommands, cx);
                            });
                        })
                })
                .child(modal_icon_btn(
                    "top-tunnels",
                    "route",
                    active_modal == ActiveModal::TunnelList,
                    ActiveModal::TunnelList,
                    cx,
                ))
                .child(modal_icon_btn(
                    "top-ssh-keys",
                    "key",
                    active_modal == ActiveModal::SshKeyManager,
                    ActiveModal::SshKeyManager,
                    cx,
                ))
                .child(div().mx_1().w(px(1.0)).h(px(18.0)).bg(rgb(BORDER_GRAY_700)))
                .child(
                    div()
                        .id("top-broadcast")
                        .p_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .when(broadcast_enabled, |el| {
                            el.bg(rgba(AMBER_BG)).border_1().border_color(rgba(AMBER_BORDER))
                        })
                        .hover(|s| {
                            s.bg(if broadcast_enabled {
                                rgba(AMBER_BG_HOVER)
                            } else {
                                rgb(BORDER_GRAY_800)
                            })
                        })
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(icon(
                            "radio",
                            15.0,
                            rgb(if broadcast_enabled {
                                AMBER_TEXT
                            } else {
                                TEXT_MUTED
                            }),
                        ))
                        .when(
                            broadcast_enabled && broadcast_scope == BroadcastScope::Selected,
                            |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(AMBER_TEXT))
                                        .child(format!("{selected_bc_count}")),
                                )
                            },
                        )
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            ws_bc.update(cx, |w, cx| w.toggle_broadcast(cx));
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            open_broadcast_scope_menu(event.position, broadcast_scope, cx);
                            cx.stop_propagation();
                        }),
                )
                .child(
                    div()
                        .id("top-security-guard")
                        .p_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(BORDER_GRAY_800)))
                        .child(icon(
                            if guard_enabled {
                                "shield-check"
                            } else {
                                "shield-alert"
                            },
                            15.0,
                            rgb(if guard_enabled {
                                SUCCESS_TEXT
                            } else {
                                TEXT_DIM
                            }),
                        ))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            store_sec.update(cx, |s, cx| s.toggle_security_protection(cx));
                        }),
                )
                .child(
                    div()
                        .relative()
                        .child(modal_icon_btn(
                            "top-settings",
                            "settings",
                            active_modal == ActiveModal::Settings,
                            ActiveModal::Settings,
                            cx,
                        ))
                        .when(has_update, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .top(px(4.0))
                                    .right(px(4.0))
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(rgb(0x34d399)),
                            )
                        }),
                ),
        )
}
