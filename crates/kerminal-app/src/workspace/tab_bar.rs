// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod menus;

use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{icon, parse_hex_color, Button};
use crate::workspace::layout::{BroadcastScope, Panel, SplitDirection, TabStatus};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, AppContext, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use menus::{open_add_tab_menu, open_tab_context_menu};
pub(crate) use menus::open_broadcast_scope_menu;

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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        div()
            .px_3()
            .py_1p5()
            .rounded_lg()
            .bg(p.ghost_bg)
            .border_1()
            .border_color(c.accent_border)
            .shadow_lg()
            .flex()
            .items_center()
            .gap_2()
            .child(icon("terminal", 13.0, c.accent))
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_primary)
                    .child(self.title.clone()),
            )
    }
}

fn latency_badge_color(ms: u64, p: &StatusPalette) -> gpui::Rgba {
    if ms < 100 {
        p.success_text
    } else if ms < 300 {
        p.amber_text
    } else {
        p.danger_icon
    }
}

fn render_tab_status_icon(status: &TabStatus, is_active: bool, c: crate::theme::ThemeColors, p: StatusPalette) -> impl IntoElement {
    match status {
        TabStatus::Disconnected(_) => icon("unplug", 13.0, c.text_dim).into_any_element(),
        TabStatus::Error(_) => icon("triangle-alert", 13.0, p.danger_solid).into_any_element(),
        TabStatus::Connected | TabStatus::Connecting => {
            let icon_col = if is_active {
                c.accent
            } else {
                c.text_muted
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
                            .bg(p.success_dot)
                            .border_1()
                            .border_color(c.bg_primary),
                    )
                })
                .into_any_element()
        }
    }
}

pub fn render_tab_bar(
    panel: &Panel,
    is_active: bool,
    panel_count: usize,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::active(cx);
    let c = theme.colors;
    let p = StatusPalette::for_theme(&theme);
    let ws = workspace_store(cx);
    let ws_read = ws.read(cx);
    let broadcast_enabled = ws_read.broadcast.is_enabled;
    let broadcast_scope = ws_read.broadcast.scope;
    let selected_bc_ids = ws_read.broadcast.selected_tab_ids.clone();
    let profiles = ws_read.profiles.clone();
    let default_profile = ws_read.default_profile();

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
        .bg(c.bg_primary)
        .border_b_1()
        .border_color(c.border_subtle)
        .when(is_active, |el| el.bg(c.bg_secondary))
        .child({
            let ws_dbl = ws.clone();
            let pid_dbl = panel_id.clone();
            let def_prof_dbl = default_profile.clone();
            div()
                .id(SharedString::from(format!("tabs-scroll-{}", panel.id)))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_x_scroll()
                .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                    if ev.click_count >= 2 {
                        ws_dbl.update(cx, |w, cx| {
                            w.add_tab(Some(pid_dbl.clone()), def_prof_dbl.clone(), cx)
                        });
                        cx.stop_propagation();
                    }
                })
                .children(panel.tabs.iter().enumerate().map(|(tab_idx, tab)| {
                    let is_tab_active = active_tab_id.as_deref() == Some(&tab.id);
                    let is_tab_recording = ws_read.is_tab_recording(&tab.id, cx);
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

                    let show_bc_chip =
                        broadcast_enabled && broadcast_scope == BroadcastScope::Selected;
                    let is_tab_selected_bc = selected_bc_ids.contains(&tab.id);
                    let tid_bc = tab.id.clone();
                    let ws_bc_tab = ws.clone();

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
                        .border_color(c.border_subtle)
                        .cursor_pointer()
                        .when(is_tab_active, |el| el.bg(c.bg_secondary))
                        .hover(|s| {
                            s.bg(if is_tab_active {
                                c.bg_secondary
                            } else {
                                c.border_subtle
                            })
                        })
                        .when_some(
                            custom_color,
                            |el, color| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .right_0()
                                        .h(px(1.0))
                                        .bg(gpui::rgb(color)),
                                )
                            },
                        )
                        .when(is_tab_recording && custom_color.is_none(), |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(1.0))
                                    .bg(p.danger_solid),
                            )
                        })
                        .when(is_tab_active, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(1.0))
                                    .bg(p.tab_active_indicator),
                            )
                        })
                        .on_drag(drag_payload, |dragged, _, _, cx| {
                            cx.new(|_| DraggedTabGhost {
                                title: dragged.title.clone(),
                            })
                        })
                        .drag_over::<DraggedTab>(move |style, _, _, _| {
                            style
                                .bg(p.drop_zone_bg)
                                .border_l_2()
                                .border_color(c.accent)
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
                            ws_mid.update(cx, |w, cx| w.request_close_tab(&pid_mid, &tid_mid, cx));
                            cx.stop_propagation();
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            open_tab_context_menu(
                                event.position,
                                &pid_ctx,
                                &tid_ctx,
                                tab_idx,
                                tab_count,
                                cx,
                            );
                            cx.stop_propagation();
                        })
                        .when(show_bc_chip, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!("tab-bc-{}", tab.id)))
                                    .p_0p5()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .when(is_tab_selected_bc, |b| {
                                        b.bg(p.amber_bg)
                                            .border_1()
                                            .border_color(p.amber_border)
                                    })
                                    .hover(|s| s.bg(p.amber_bg_hover))
                                    .child(icon(
                                        "radio",
                                        11.0,
                                        if is_tab_selected_bc {
                                            p.amber_text
                                        } else {
                                            c.text_dim
                                        },
                                    ))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        ws_bc_tab.update(cx, |w, cx| {
                                            w.toggle_tab_broadcast(&tid_bc, cx);
                                        });
                                        cx.stop_propagation();
                                    }),
                            )
                        })
                        .child(render_tab_status_icon(&tab.status, is_tab_active, c, p))
                        .when(is_tab_recording, |el| {
                            el.child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .rounded_full()
                                    .bg(p.danger_solid),
                            )
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(if is_tab_active {
                                    c.text_primary
                                } else {
                                    c.text_secondary
                                })
                                .truncate()
                                .child(tab.title.clone()),
                        )
                        .when_some(tab.latency_ms, |el, ms| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(latency_badge_color(ms, &p))
                                    .child(format!("{ms}ms")),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("tab-close-{}", tab.id)))
                                .p_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.danger_bg_strong))
                                .child(icon("x", 11.0, c.text_dim))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    ws_close.update(cx, |w, cx| {
                                        w.request_close_tab(&pid_close, &tid_close, cx)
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
                        .hover(|s| s.bg(c.surface_hover))
                        .child(icon("plus", 14.0, c.text_muted))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            ws_add.update(cx, |w, cx| {
                                w.add_tab(Some(pid_add.clone()), def_prof.clone(), cx)
                            });
                            cx.stop_propagation();
                        })
                        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                            open_add_tab_menu(event.position, &pid_menu, &profiles, cx);
                            cx.stop_propagation();
                        })
                })
            })
        .child(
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
                .when(panel_count > 1, |el| {
                    let ws_z = ws.clone();
                    let pid_z = panel_id.clone();
                    let is_zoomed = ws.read(cx).zoomed_panel_id.as_deref() == Some(panel.id.as_str());
                    el.child(
                        Button::icon_only(
                            SharedString::from(format!("zoom-panel-{}", panel.id)),
                            "maximize-2",
                        )
                        .active(is_zoomed)
                        .on_click(move |_, cx| {
                            ws_z.update(cx, |w, cx| w.toggle_zoom_panel(&pid_z, cx));
                        }),
                    )
                })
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
