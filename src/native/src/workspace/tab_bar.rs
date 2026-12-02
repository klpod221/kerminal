// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveDrawer, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    context_menu_store, icon, parse_hex_color, Button, ContextMenuItem,
};
use crate::workspace::layout::{BroadcastScope, Panel, SplitDirection, TabStatus};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, linear_color_stop, linear_gradient, px, rgb, rgba, App, AppContext, Context,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

#[derive(Clone)]
pub struct DraggedTab {
    pub tab_id: String,
    pub source_panel_id: String,
    pub title: String,
}

struct DraggedTabGhost {
    title: String,
}

impl Render for DraggedTabGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_1p5()
            .rounded_lg()
            .bg(rgba(0x171717f0))
            .border_1()
            .border_color(rgba(0x74c7ec66))
            .shadow_lg()
            .flex()
            .items_center()
            .gap_2()
            .child(icon("terminal", 13.0, rgb(BLUE_400)))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(self.title.clone()),
            )
    }
}

fn latency_badge_color(ms: u64) -> u32 {
    if ms < 100 {
        0x34d399
    } else if ms < 300 {
        0xfbbf24
    } else {
        0xf87171
    }
}

fn render_tab_status_icon(status: &TabStatus, is_active: bool) -> impl IntoElement {
    match status {
        TabStatus::Disconnected(_) => icon("unplug", 13.0, rgb(TEXT_DIM)).into_any_element(),
        TabStatus::Error(_) => icon("triangle-alert", 13.0, rgb(0xef4444)).into_any_element(),
        TabStatus::Connected | TabStatus::Connecting => {
            let icon_col = if is_active {
                rgb(BLUE_400)
            } else {
                rgb(TEXT_MUTED)
            };
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .child(icon("terminal", 13.0, icon_col))
                .when(*status == TabStatus::Connected, |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(-2.0))
                            .right(px(-2.0))
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(rgb(0x22c55e))
                            .border_1()
                            .border_color(rgb(BG_PRIMARY)),
                    )
                })
                .into_any_element()
        }
    }
}

pub fn render_tab_bar(panel: &Panel, is_active: bool, panel_count: usize, cx: &App) -> impl IntoElement {
    let ws = workspace_store(cx);
    let ws_read = ws.read(cx);
    let broadcast_enabled = ws_read.broadcast.is_enabled;
    let broadcast_scope = ws_read.broadcast.scope;
    let profiles = ws_read.profiles.clone();
    let default_profile = ws_read.default_profile();
    let guard_enabled = app_store(cx).read(cx).settings.security_protection_enabled;

    let panel_id = panel.id.clone();
    let active_tab_id = panel.active_tab_id.clone();

    div()
        .id(SharedString::from(format!("tab-bar-{}", panel.id)))
        .h(px(30.0))
        .min_h(px(30.0))
        .max_h(px(30.0))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .bg(rgb(BG_PRIMARY))
        .border_b_1()
        .border_color(rgb(BORDER_GRAY_800))
        .when(is_active, |el| {
            el.bg(linear_gradient(
                90.0,
                linear_color_stop(rgba(0x1e3a8a33), 0.0),
                linear_color_stop(rgba(0x1e3a8a00), 1.0),
            ))
        })
        .child(
            // Scrollable tabs + Add Tab button
            div()
                .id(SharedString::from(format!("tabs-scroll-{}", panel.id)))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_x_scroll()
                .children(panel.tabs.iter().enumerate().map(|(tab_idx, tab)| {
                    let is_tab_active = active_tab_id.as_deref() == Some(&tab.id);
                    let custom_color = tab.color.as_deref().and_then(parse_hex_color);
                    let pid_select = panel_id.clone();
                    let tid_select = tab.id.clone();
                    let ws_select = ws.clone();

                    let pid_close = panel_id.clone();
                    let tid_close = tab.id.clone();
                    let ws_close = ws.clone();

                    let pid_mid = panel_id.clone();
                    let tid_mid = tab.id.clone();
                    let ws_mid = ws.clone();

                    let pid_ctx = panel_id.clone();
                    let tid_ctx = tab.id.clone();
                    let tab_count = panel.tabs.len();

                    let pid_drop = panel_id.clone();
                    let ws_drop = ws.clone();

                    let drag_payload = DraggedTab {
                        tab_id: tab.id.clone(),
                        source_panel_id: panel_id.clone(),
                        title: tab.title.clone(),
                    };

                    div()
                        .id(SharedString::from(format!("tab-{}", tab.id)))
                        .relative()
                        .h_full()
                        .min_w(px(110.0))
                        .max_w(px(200.0))
                        .px_2p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .border_r_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .cursor_pointer()
                        .when(is_tab_active, |el| el.bg(rgb(BG_SECONDARY)))
                        .hover(|s| {
                            s.bg(if is_tab_active {
                                rgb(BG_SECONDARY)
                            } else {
                                rgb(BORDER_GRAY_800)
                            })
                        })
                        .when(is_tab_active, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(2.0))
                                    .bg(rgb(0x3b82f6)),
                            )
                        })
                        .on_drag(drag_payload, |dragged, _, _, cx| {
                            cx.new(|_| DraggedTabGhost {
                                title: dragged.title.clone(),
                            })
                        })
                        .drag_over::<DraggedTab>(|style, _, _, _| {
                            style.bg(rgba(0x3b82f61c)).border_l_2().border_color(rgb(ACCENT_BLUE))
                        })
                        .on_drop::<DraggedTab>(move |dragged, _, cx| {
                            ws_drop.update(cx, |w, cx| {
                                w.move_tab_to_panel(
                                    &dragged.source_panel_id,
                                    &dragged.tab_id,
                                    &pid_drop,
                                    Some(tab_idx),
                                    cx,
                                );
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            ws_select.update(cx, |w, cx| w.select_tab(&pid_select, &tid_select, cx));
                            cx.stop_propagation();
                        })
                        .on_mouse_down(MouseButton::Middle, move |_, _, cx| {
                            ws_mid.update(cx, |w, cx| w.close_tab(&pid_mid, &tid_mid, cx));
                            cx.stop_propagation();
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            let ws_dup = workspace_store(cx);
                            let ws_others = ws_dup.clone();
                            let ws_right = ws_dup.clone();
                            let ws_move = ws_dup.clone();
                            let p1 = pid_ctx.clone();
                            let t1 = tid_ctx.clone();
                            let p2 = pid_ctx.clone();
                            let t2 = tid_ctx.clone();
                            let p3 = pid_ctx.clone();
                            let t3 = tid_ctx.clone();
                            let p4 = pid_ctx.clone();
                            let t4 = tid_ctx.clone();

                            let mut items = vec![
                                ContextMenuItem::new("dup", "Duplicate Tab", move |_, cx| {
                                    ws_dup.update(cx, |w, cx| w.duplicate_tab(&p1, &t1, cx));
                                })
                                .icon("copy-plus"),
                            ];
                            if tab_count > 1 {
                                items.push(
                                    ContextMenuItem::new("move-new", "Move to New Panel", move |_, cx| {
                                        ws_move.update(cx, |w, cx| {
                                            w.move_tab_to_new_panel(&p4, &t4, cx)
                                        });
                                    })
                                    .icon("arrow-right-from-line"),
                                );
                                items.push(
                                    ContextMenuItem::new("close-others", "Close Others", move |_, cx| {
                                        ws_others.update(cx, |w, cx| {
                                            w.close_other_tabs(&p2, &t2, cx)
                                        });
                                    })
                                    .icon("x")
                                    .divider_before(),
                                );
                                if tab_idx + 1 < tab_count {
                                    items.push(
                                        ContextMenuItem::new(
                                            "close-right",
                                            "Close to Right",
                                            move |_, cx| {
                                                ws_right.update(cx, |w, cx| {
                                                    w.close_tabs_to_right(&p3, &t3, cx)
                                                });
                                            },
                                        )
                                        .icon("x"),
                                    );
                                }
                            }
                            let pos = event.position;
                            context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                            cx.stop_propagation();
                        })
                        .child(render_tab_status_icon(&tab.status, is_tab_active))
                        .when_some(custom_color, |el, col| {
                            el.child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(col)))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(if is_tab_active {
                                    rgb(TEXT_PRIMARY)
                                } else {
                                    rgb(TEXT_SECONDARY)
                                })
                                .truncate()
                                .child(tab.title.clone()),
                        )
                        .when_some(tab.latency_ms, |el, ms| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(latency_badge_color(ms)))
                                    .child(format!("{ms}ms")),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("tab-close-{}", tab.id)))
                                .p_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgba(0xef444433)))
                                .child(icon("x", 11.0, rgb(TEXT_DIM)))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    ws_close.update(cx, |w, cx| {
                                        w.close_tab(&pid_close, &tid_close, cx)
                                    });
                                    cx.stop_propagation();
                                }),
                        )
                }))
                .child({
                    let ws_add = ws.clone();
                    let pid_add = panel_id.clone();
                    let pid_menu = panel_id.clone();
                    let def_prof = default_profile.clone();

                    div()
                        .id(SharedString::from(format!("add-tab-{}", panel.id)))
                        .h_full()
                        .px_2()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .child(icon("plus", 14.0, rgb(TEXT_MUTED)))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            ws_add.update(cx, |w, cx| {
                                w.add_tab(Some(pid_add.clone()), def_prof.clone(), cx)
                            });
                            cx.stop_propagation();
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            let mut items = Vec::new();
                            let ws_def = workspace_store(cx);
                            let p_def = pid_menu.clone();
                            items.push(
                                ContextMenuItem::new("default-shell", "Default Shell", move |_, cx| {
                                    ws_def.update(cx, |w, cx| {
                                        w.add_tab(Some(p_def.clone()), None, cx)
                                    });
                                })
                                .icon("terminal"),
                            );

                            for (idx, prof) in profiles.iter().enumerate() {
                                let ws_p = workspace_store(cx);
                                let p_id = pid_menu.clone();
                                let prof_clone = prof.clone();
                                let label = if prof.is_default {
                                    format!("{} (Default)", prof.name)
                                } else {
                                    prof.name.clone()
                                };
                                let mut item = ContextMenuItem::new(
                                    format!("prof-{idx}"),
                                    label,
                                    move |_, cx| {
                                        ws_p.update(cx, |w, cx| {
                                            w.add_tab(
                                                Some(p_id.clone()),
                                                Some(prof_clone.clone()),
                                                cx,
                                            )
                                        });
                                    },
                                )
                                .icon("terminal");
                                if idx == 0 {
                                    item = item.divider_before();
                                }
                                items.push(item);
                            }

                            items.push(
                                ContextMenuItem::new("manage-prof", "Manage Profiles...", |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.open_drawer(ActiveDrawer::TerminalProfiles, cx);
                                    });
                                })
                                .icon("settings")
                                .divider_before(),
                            );

                            let pos = event.position;
                            context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                            cx.stop_propagation();
                        })
                }),
        )
        .child(
            // Panel action buttons on the right
            div()
                .flex()
                .items_center()
                .h_full()
                .pr_1()
                .gap_0p5()
                .child({
                    let ws_sh = ws.clone();
                    let pid = panel_id.clone();
                    Button::icon_only(
                        SharedString::from(format!("split-h-{}", panel.id)),
                        "square-split-horizontal",
                    )
                    .on_click(move |_, cx| {
                        ws_sh.update(cx, |w, cx| {
                            w.split_panel(&pid, SplitDirection::Horizontal, cx)
                        });
                    })
                })
                .child({
                    let ws_sv = ws.clone();
                    let pid = panel_id.clone();
                    Button::icon_only(
                        SharedString::from(format!("split-v-{}", panel.id)),
                        "square-split-vertical",
                    )
                    .on_click(move |_, cx| {
                        ws_sv.update(cx, |w, cx| {
                            w.split_panel(&pid, SplitDirection::Vertical, cx)
                        });
                    })
                })
                .child(
                    Button::icon_only(
                        SharedString::from(format!("srv-tools-{}", panel.id)),
                        "activity",
                    )
                    .on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Info,
                                "Server Tools (Monitor & Docker) — scheduled in Phase 7",
                                cx,
                            );
                        });
                    }),
                )
                .child({
                    let ws_bc = ws.clone();
                    div()
                        .id(SharedString::from(format!("broadcast-btn-{}", panel.id)))
                        .p_1()
                        .rounded_md()
                        .cursor_pointer()
                        .when(broadcast_enabled, |el| {
                            el.bg(rgba(AMBER_BG)).border_1().border_color(rgba(AMBER_BORDER))
                        })
                        .hover(|s| {
                            s.bg(if broadcast_enabled {
                                rgba(AMBER_BG_HOVER)
                            } else {
                                rgba(GHOST_HOVER)
                            })
                        })
                        .child(icon(
                            "radio",
                            14.0,
                            if broadcast_enabled {
                                rgb(AMBER_TEXT)
                            } else {
                                rgb(TEXT_MUTED)
                            },
                        ))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            ws_bc.update(cx, |w, cx| w.toggle_broadcast(cx));
                            cx.stop_propagation();
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            let ws_w = workspace_store(cx);
                            let ws_p = ws_w.clone();
                            let items = vec![
                                ContextMenuItem::new(
                                    "bc-ws",
                                    if broadcast_scope == BroadcastScope::Workspace {
                                        "Scope: Workspace (Active)"
                                    } else {
                                        "Scope: Workspace"
                                    },
                                    move |_, cx| {
                                        ws_w.update(cx, |w, cx| {
                                            w.set_broadcast_scope(BroadcastScope::Workspace, cx)
                                        });
                                    },
                                )
                                .icon("layout-grid"),
                                ContextMenuItem::new(
                                    "bc-panel",
                                    if broadcast_scope == BroadcastScope::Panel {
                                        "Scope: Current Panel (Active)"
                                    } else {
                                        "Scope: Current Panel"
                                    },
                                    move |_, cx| {
                                        ws_p.update(cx, |w, cx| {
                                            w.set_broadcast_scope(BroadcastScope::Panel, cx)
                                        });
                                    },
                                )
                                .icon("panel-right-open"),
                            ];
                            let pos = event.position;
                            context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
                            cx.stop_propagation();
                        })
                })
                .child(
                    div()
                        .id(SharedString::from(format!("sec-btn-{}", panel.id)))
                        .p_1()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(GHOST_HOVER)))
                        .child(icon(
                            if guard_enabled {
                                "shield-check"
                            } else {
                                "shield-alert"
                            },
                            14.0,
                            if guard_enabled {
                                rgb(0x34d399)
                            } else {
                                rgb(TEXT_DIM)
                            },
                        ))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            app_store(cx).update(cx, |s, cx| s.toggle_security_protection(cx));
                            cx.stop_propagation();
                        }),
                )
                .when(panel_count > 1, |el| {
                    let ws_cp = ws.clone();
                    let pid = panel_id.clone();
                    el.child(
                        Button::icon_only(
                            SharedString::from(format!("close-panel-{}", panel.id)),
                            "x",
                        )
                        .on_click(move |_, cx| {
                            ws_cp.update(cx, |w, cx| w.close_panel(&pid, cx));
                        }),
                    )
                }),
        )
}
