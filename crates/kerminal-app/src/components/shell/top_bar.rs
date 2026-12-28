// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveDrawer, ActiveModal, ActiveView};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{icon, Button};
use crate::workspace::layout::BroadcastScope;
use crate::workspace::tab_bar::{open_broadcast_scope_menu, DraggedTab};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, App, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Styled,
};

fn nav_icon_btn(
    id: &'static str,
    icon_name: &'static str,
    active: bool,
    target: ActiveView,
    ui_colors: crate::theme::UiThemeColors,
    cx: &App,
) -> impl IntoElement {
    let store = app_store(cx);
    let icon_color = if active {
        gpui::rgb(ui_colors.text_primary)
    } else {
        gpui::rgb(ui_colors.text_muted)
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
            gpui::rgb(ui_colors.surface_hover)
        } else {
            gpui::rgb(ui_colors.bg_primary)
        })
        .hover(|s| s.bg(gpui::rgb(ui_colors.surface_hover)))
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

pub fn render_top_bar(ui_colors: crate::theme::UiThemeColors, cx: &App) -> impl IntoElement {
    let theme = Theme::active(cx);
    let c = theme.colors;
    let p = StatusPalette::for_theme(&theme);
    let store_entity = app_store(cx);
    let store = store_entity.read(cx);
    let active_view = store.active_view;
    let active_drawer = store.active_drawer;
    let active_modal = store.active_modal;
    let has_update = store.latest_update.as_ref().is_some_and(|u| u.available);
    let guard_enabled = store.settings.security_protection_enabled;
    let agent_panel_open = store.agent_panel_open;
    let store_dash = store_entity.clone();
    let store_ssh = store_entity.clone();
    let store_tp = store_entity.clone();
    let store_sec = store_entity.clone();
    let store_agent = store_entity.clone();

    let ws_entity = workspace_store(cx);
    let (broadcast_enabled, broadcast_scope, selected_bc_count, rec_count) = {
        let w = ws_entity.read(cx);
        (
            w.broadcast.is_enabled,
            w.broadcast.scope,
            w.broadcast.selected_tab_ids.len(),
            w.recording_count(cx),
        )
    };
    let is_recording = rec_count > 0;
    let is_dragging_tab = cx.has_active_drag();
    let ws_bc = ws_entity.clone();
    let ws_rec = ws_entity.clone();
    let store_rec = store_entity.clone();
    let store_rec_menu = store_entity.clone();

    div()
        .h(px(36.0))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .bg(gpui::rgb(ui_colors.bg_primary))
        .border_b_1()
        .border_color(gpui::rgb(ui_colors.border_subtle))
        .on_drop::<DraggedTab>(|dragged, _, cx| {
            crate::workspace::detached_window::open_detached_tab_window(
                &dragged.source_panel_id,
                &dragged.tab_id,
                cx,
            );
        })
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
                        .bg(gpui::rgb(ui_colors.bg_primary))
                        .hover(|s| s.bg(gpui::rgb(ui_colors.surface_hover)))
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
                    ui_colors,
                    cx,
                ))
                .child(nav_icon_btn(
                    "nav-sftp",
                    "folder-open",
                    active_view == ActiveView::Sftp,
                    ActiveView::Sftp,
                    ui_colors,
                    cx,
                ))
                .child(div().w(px(1.0)).h(px(20.0)).bg(c.border_strong))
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
        // Center: SyncStatusIndicator slot / Drag-to-detach drop zone
        .child(
            div()
                .flex_1()
                .h_full()
                .px_2()
                .flex()
                .items_center()
                .justify_center()
                .when(is_dragging_tab, |el| {
                    el.child(
                        div()
                            .id("top-detach-drop-zone")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(c.accent_bg)
                            .border_1()
                            .border_color(c.accent_border)
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .drag_over::<DraggedTab>(move |style, _, _, _| {
                                style
                                    .bg(c.accent_border)
                                    .border_color(c.accent)
                            })
                            .on_drop::<DraggedTab>(|dragged, _, cx| {
                                crate::workspace::detached_window::open_detached_tab_window(
                                    &dragged.source_panel_id,
                                    &dragged.tab_id,
                                    cx,
                                );
                            })
                            .child(icon("maximize-2", 12.0, c.accent))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.accent)
                                    .child("Drop here to Detach to New Window"),
                            ),
                    )
                }),
        )
        // Right: Command Palette + action icon strip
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
                .child(
                    Button::icon_only("top-ai-agent", "bot")
                        .active(agent_panel_open)
                        .on_click(move |_, cx| {
                            store_agent.update(cx, |s, cx| s.toggle_agent_panel(cx));
                        }),
                )
                .child(div().mx_1().w(px(1.0)).h(px(18.0)).bg(c.border_strong))
                .child(
                    div()
                        .id("top-broadcast")
                        .p_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .when(broadcast_enabled, |el| {
                            el.bg(p.amber_bg).border_1().border_color(p.amber_border)
                        })
                        .hover(|s| {
                            s.bg(if broadcast_enabled {
                                p.amber_bg_hover
                            } else {
                                c.border_subtle
                            })
                        })
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(icon(
                            "radio",
                            15.0,
                            if broadcast_enabled {
                                p.amber_text
                            } else {
                                c.text_muted
                            },
                        ))
                        .when(
                            broadcast_enabled && broadcast_scope == BroadcastScope::Selected,
                            |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.amber_text)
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
                        .id("top-recordings")
                        .p_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .when(is_recording, |el| {
                            el.bg(p.danger_bg)
                                .border_1()
                                .border_color(p.danger_border)
                        })
                        .when(!is_recording && active_drawer == ActiveDrawer::TerminalTools, |el| {
                            el.bg(c.border_subtle)
                        })
                        .hover(|s| {
                            s.bg(if is_recording {
                                p.danger_bg_hover
                            } else {
                                c.border_subtle
                            })
                        })
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(icon(
                            "video",
                            15.0,
                            if is_recording {
                                p.rose_text
                            } else if active_drawer == ActiveDrawer::TerminalTools {
                                c.text_primary
                            } else {
                                c.text_muted
                            },
                        ))
                        .when(is_recording, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(p.rose_text)
                                    .child(if rec_count == 1 {
                                        "REC".to_string()
                                    } else {
                                        format!("REC {rec_count}")
                                    }),
                            )
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            store_rec.update(cx, |s, cx| {
                                s.open_drawer(ActiveDrawer::TerminalTools, cx);
                            });
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            use crate::ui::{context_menu_store, ContextMenuItem};

                            let terminals = ws_rec.read(cx).open_terminals(cx);
                            let mut items = Vec::new();
                            for term in terminals.iter().filter(|t| t.is_recording) {
                                let view = term.view.clone();
                                let title = term.title.clone();
                                let tid = term.tab_id.clone();
                                items.push(
                                    ContextMenuItem::new(
                                        format!("top-stop-rec-{tid}"),
                                        format!("Stop: {}", term.title),
                                        move |_, cx| {
                                            view.update(cx, |v, cx| {
                                                v.toggle_recording_with_label(Some(&title), cx);
                                            });
                                        },
                                    )
                                    .icon("square")
                                    .danger(true),
                                );
                            }
                            if let Some(active) =
                                terminals.iter().find(|t| t.is_active && !t.is_recording)
                            {
                                let view = active.view.clone();
                                let title = active.title.clone();
                                items.push(
                                    ContextMenuItem::new(
                                        "top-start-rec-active",
                                        format!("Record: {}", active.title),
                                        move |_, cx| {
                                            view.update(cx, |v, cx| {
                                                v.toggle_recording_with_label(Some(&title), cx);
                                            });
                                        },
                                    )
                                    .icon("video"),
                                );
                            }
                            let store_open = store_rec_menu.clone();
                            let mut manage_item = ContextMenuItem::new(
                                "top-manage-rec",
                                "Terminal Tools...",
                                move |_, cx| {
                                    store_open.update(cx, |s, cx| {
                                        s.open_drawer(ActiveDrawer::TerminalTools, cx);
                                    });
                                },
                            )
                            .icon("folder-open");
                            if !items.is_empty() {
                                manage_item = manage_item.divider_before();
                            }
                            items.push(manage_item);

                            context_menu_store(cx).update(cx, |m, cx| {
                                m.show(event.position, items, cx);
                            });
                            cx.stop_propagation();
                        }),
                )
                .child(
                    div()
                        .id("top-security-guard")
                        .p_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(c.border_subtle))
                        .child(icon(
                            if guard_enabled {
                                "shield-check"
                            } else {
                                "shield-alert"
                            },
                            15.0,
                            if guard_enabled {
                                p.success_text
                            } else {
                                c.text_dim
                            },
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
                                    .bg(gpui::rgb(0x34d399)),
                            )
                        }),
                ),
        )
}
