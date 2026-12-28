// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveDrawer, ActiveView};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{alert_box, empty_state, icon, AlertKind, Button};
use crate::workspace::layout::{DropEdge, Panel, PanelLayout, SplitDirection, Tab, TabStatus};
use crate::workspace::tab_bar::{render_tab_bar, DraggedTab};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, relative, AnyElement, Bounds, Context, DragMoveEvent, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, Point, Render, SharedString, Styled, Window,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

struct ActiveResize {
    split_id: String,
    divider_idx: usize,
    direction: SplitDirection,
    last_pos: Point<Pixels>,
    container_extent: f32,
}

/// Recursively renders the `PanelLayout` tree with draggable split dividers,
/// per-panel `TabBar`, broadcast rings/badges, and smart edge `DropZones`.
pub struct PanelManagerView {
    active_resize: Option<ActiveResize>,
    split_bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    hovered_drop: Option<(String, DropEdge)>,
}

fn collect_split_ids(node: &PanelLayout, out: &mut std::collections::HashSet<String>) {
    if let PanelLayout::Split { id, children, .. } = node {
        out.insert(id.clone());
        for child in children {
            collect_split_ids(child, out);
        }
    }
}

impl PanelManagerView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        Self {
            active_resize: None,
            split_bounds: Rc::new(RefCell::new(HashMap::new())),
            hovered_drop: None,
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(resize) = self.active_resize.as_mut() else {
            return;
        };
        let delta_px = match resize.direction {
            SplitDirection::Horizontal => f32::from(event.position.x - resize.last_pos.x),
            SplitDirection::Vertical => f32::from(event.position.y - resize.last_pos.y),
        };
        if delta_px.abs() < 1.0 {
            return;
        }
        resize.last_pos = event.position;
        let extent = resize.container_extent.max(200.0);
        let delta_ratio = delta_px / extent;
        let split_id = resize.split_id.clone();
        let idx = resize.divider_idx;

        workspace_store(cx).update(cx, |w, cx| {
            w.resize_split(&split_id, idx, delta_ratio, cx);
        });
    }

    fn on_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.active_resize = None;
    }

    fn render_layout(
        &self,
        node: &PanelLayout,
        active_panel_id: Option<&str>,
        panel_count: usize,
        broadcast_enabled: bool,
        has_active_drag: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        match node {
            PanelLayout::Panel(panel) => self
                .render_panel(
                    panel,
                    active_panel_id == Some(panel.id.as_str()),
                    panel_count,
                    broadcast_enabled,
                    has_active_drag,
                    cx,
                )
                .into_any_element(),
            PanelLayout::Split {
                id,
                direction,
                sizes,
                children,
            } => {
                let is_horiz = *direction == SplitDirection::Horizontal;
                let split_id = id.clone();
                let bounds_map = self.split_bounds.clone();
                let split_id_for_bounds = split_id.clone();

                let mut container = div()
                    .id(SharedString::from(format!("split-{}", id)))
                    .size_full()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .when(is_horiz, |el| el.flex_row())
                    .when(!is_horiz, |el| el.flex_col())
                    .child(
                        gpui::canvas(
                            move |bounds, _, _| {
                                bounds_map
                                    .borrow_mut()
                                    .insert(split_id_for_bounds.clone(), bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    );

                for (idx, child) in children.iter().enumerate() {
                    let ratio = sizes.get(idx).copied().unwrap_or(1.0 / children.len() as f32);
                    let child_el = self.render_layout(
                        child,
                        active_panel_id,
                        panel_count,
                        broadcast_enabled,
                        has_active_drag,
                        cx,
                    );

                    let pane_wrapper = div()
                        .min_w_0()
                        .min_h_0()
                        .when(is_horiz, |el| el.w(relative(ratio)).h_full())
                        .when(!is_horiz, |el| el.h(relative(ratio)).w_full())
                        .child(child_el);

                    container = container.child(pane_wrapper);

                    if idx + 1 < children.len() {
                        let sid = split_id.clone();
                        let dir = *direction;
                        let bounds_ref = self.split_bounds.clone();
                        let divider = div()
                            .id(SharedString::from(format!("div-{split_id}-{idx}")))
                            .when(is_horiz, |el| {
                                el.w(px(3.0)).h_full().cursor_col_resize()
                            })
                            .when(!is_horiz, |el| {
                                el.h(px(3.0)).w_full().cursor_row_resize()
                            })
                            .bg(c.border_subtle)
                            .hover(|s| s.bg(gpui::rgb(0x4b5563)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                    if event.click_count >= 2 {
                                        workspace_store(cx).update(cx, |w, cx| {
                                            w.reset_split_ratios(&sid, cx);
                                        });
                                        cx.stop_propagation();
                                        return;
                                    }
                                    let extent = bounds_ref
                                        .borrow()
                                        .get(&sid)
                                        .map(|b| match dir {
                                            SplitDirection::Horizontal => f32::from(b.size.width),
                                            SplitDirection::Vertical => f32::from(b.size.height),
                                        })
                                        .unwrap_or(800.0);
                                    this.active_resize = Some(ActiveResize {
                                        split_id: sid.clone(),
                                        divider_idx: idx,
                                        direction: dir,
                                        last_pos: event.position,
                                        container_extent: extent,
                                    });
                                    cx.stop_propagation();
                                }),
                            );
                        container = container.child(divider);
                    }
                }

                container.into_any_element()
            }
        }
    }

    fn render_panel(
        &self,
        panel: &Panel,
        is_active: bool,
        panel_count: usize,
        broadcast_enabled: bool,
        has_active_drag: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let ws = workspace_store(cx);
        let panel_is_broadcasting = {
            let w = ws.read(cx);
            panel.active_tab_id.as_deref().is_some_and(|tid| {
                w.broadcast
                    .is_tab_broadcasting(panel, w.active_panel_id.as_deref(), tid)
            })
        };
        let _ = broadcast_enabled;
        let active_tab = panel
            .active_tab_id
            .as_ref()
            .and_then(|tid| panel.tabs.iter().find(|t| &t.id == tid));
        let active_view = panel.active_tab_id.as_ref().and_then(|tid| {
            ws.read(cx)
                .registry
                .get_by_tab(tid)
                .map(|entry| entry.view.clone())
        });
        let disconnected_reason = active_tab.and_then(|t| match &t.status {
            TabStatus::Disconnected(reason) => Some((t.id.clone(), reason.clone())),
            _ => None,
        });
        let status_overlay = if active_view.is_none() {
            active_tab.map(|t| render_tab_status_view(&panel.id, t, cx))
        } else {
            None
        };

        let panel_id = panel.id.clone();
        let panel_id_right = panel.id.clone();
        let ws_click = ws.clone();
        let ws_right = ws.clone();
        let hovered_edge = self
            .hovered_drop
            .as_ref()
            .filter(|(pid, _)| pid == &panel.id)
            .map(|(_, edge)| *edge);

        let pid_drag = panel.id.clone();
        let pid_drop = panel.id.clone();

        div()
            .id(SharedString::from(format!("panel-{}", panel.id)))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(c.bg_primary)
            .when(panel_is_broadcasting, |el| {
                el.border_1().border_color(p.amber_border_hover)
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                ws_click.update(cx, |w, cx| w.set_active_panel(&panel_id, cx));
            })
            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                ws_right.update(cx, |w, cx| w.set_active_panel(&panel_id_right, cx));
            })
            .child(render_tab_bar(panel, is_active, panel_count, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .when_some(active_view.clone(), |el, view| el.child(view))
                    .when_some(status_overlay, |el, overlay| el.child(overlay))
                    .when_some(
                        if active_view.is_some() {
                            disconnected_reason
                        } else {
                            None
                        },
                        |el, (tab_id, reason)| {
                            el.child(render_disconnected_banner(
                                &panel.id,
                                &tab_id,
                                reason.as_deref(),
                                cx,
                            ))
                        },
                    )
                    .when(panel_is_broadcasting, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top_2()
                                .right_3()
                                .px_2()
                                .py_0p5()
                                .rounded_full()
                                .bg(gpui::rgba(0x451a03cc))
                                .border_1()
                                .border_color(p.amber_border_hover)
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(icon("radio", 11.0, p.amber_text))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.amber_text)
                                        .child("BROADCASTING"),
                                ),
                        )
                    })
                    .when(has_active_drag, |el| {
                        el.child(
                            div()
                                .id(SharedString::from(format!("dz-overlay-{}", panel.id)))
                                .absolute()
                                .inset_0()
                                .on_drag_move::<DraggedTab>(cx.listener(
                                    move |this, ev: &DragMoveEvent<DraggedTab>, _, cx| {
                                        if ev.bounds.contains(&ev.event.position) {
                                            let w = f32::from(ev.bounds.size.width).max(1.0);
                                            let h = f32::from(ev.bounds.size.height).max(1.0);
                                            let nx = f32::from(
                                                ev.event.position.x - ev.bounds.origin.x,
                                            ) / w;
                                            let ny = f32::from(
                                                ev.event.position.y - ev.bounds.origin.y,
                                            ) / h;
                                            let edge = if nx < 0.25 {
                                                DropEdge::Left
                                            } else if nx > 0.75 {
                                                DropEdge::Right
                                            } else if ny < 0.25 {
                                                DropEdge::Top
                                            } else if ny > 0.75 {
                                                DropEdge::Bottom
                                            } else {
                                                DropEdge::Center
                                            };
                                            let next = Some((pid_drag.clone(), edge));
                                            if this.hovered_drop != next {
                                                this.hovered_drop = next;
                                                cx.notify();
                                            }
                                        } else if this
                                            .hovered_drop
                                            .as_ref()
                                            .is_some_and(|(p, _)| p == &pid_drag)
                                        {
                                            this.hovered_drop = None;
                                            cx.notify();
                                        }
                                    },
                                ))
                                .on_drop::<DraggedTab>(cx.listener(
                                    move |this, dragged: &DraggedTab, _, cx| {
                                        let edge = this
                                            .hovered_drop
                                            .take()
                                            .filter(|(p, _)| p == &pid_drop)
                                            .map(|(_, e)| e)
                                            .unwrap_or(DropEdge::Center);
                                        workspace_store(cx).update(cx, |w, cx| {
                                            w.split_panel_with_existing_tab(
                                                &pid_drop,
                                                &dragged.source_panel_id,
                                                &dragged.tab_id,
                                                edge,
                                                cx,
                                            );
                                        });
                                        cx.notify();
                                    },
                                ))
                                .when_some(hovered_edge, |el, edge| {
                                    el.child(render_drop_preview(edge))
                                }),
                        )
                    }),
            )
    }
}

fn render_drop_preview(edge: DropEdge) -> impl IntoElement {
    let (icon_name, label) = match edge {
        DropEdge::Left => ("arrow-left", "Split Left"),
        DropEdge::Right => ("arrow-right", "Split Right"),
        DropEdge::Top => ("arrow-up", "Split Top"),
        DropEdge::Bottom => ("chevron-down", "Split Bottom"),
        DropEdge::Center => ("layout-grid", "Move to Panel"),
    };

    let base = div()
        .absolute()
        .rounded_xl()
        .bg(gpui::rgba(0x3b82f61c))
        .border_1()
        .border_color(gpui::rgba(0x74c7ec88))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .px_3()
                .py_1p5()
                .rounded_full()
                .bg(gpui::rgba(0x111827eb))
                .border_1()
                .border_color(gpui::rgba(0x74c7ec66))
                .shadow_lg()
                .flex()
                .items_center()
                .gap_1p5()
                .child(icon(icon_name, 13.0, gpui::rgb(0x74c7ec)))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::rgb(0xffffff))
                        .child(label),
                ),
        );

    match edge {
        DropEdge::Left => base.left_2().top_2().bottom_2().w(relative(0.48)),
        DropEdge::Right => base.right_2().top_2().bottom_2().w(relative(0.48)),
        DropEdge::Top => base.top_2().left_2().right_2().h(relative(0.48)),
        DropEdge::Bottom => base.bottom_2().left_2().right_2().h(relative(0.48)),
        DropEdge::Center => base.inset_2(),
    }
}

impl Render for PanelManagerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_active_drag = cx.has_active_drag();
        if !has_active_drag && self.hovered_drop.is_some() {
            self.hovered_drop = None;
        }

        let ws = workspace_store(cx);
        let pending_focus = ws.update(cx, |w, _| w.pending_focus_tab_id.take());
        if let Some(tab_id) = pending_focus {
            if let Some(entry) = ws.read(cx).registry.get_by_tab(&tab_id) {
                let focus_handle = gpui::Focusable::focus_handle(entry.view.read(cx), cx);
                window.focus(&focus_handle, cx);
            }
        }

        let (layout, active_panel_id, zoomed_panel_id, broadcast_enabled) = {
            let w = ws.read(cx);
            (
                w.layout.clone(),
                w.active_panel_id.clone(),
                w.zoomed_panel_id.clone(),
                w.broadcast.is_enabled,
            )
        };

        let content = match layout {
            Some(tree) => {
                let mut active_splits = std::collections::HashSet::new();
                collect_split_ids(&tree, &mut active_splits);
                self.split_bounds
                    .borrow_mut()
                    .retain(|id, _| active_splits.contains(id));

                let count = tree.panel_count();
                if let Some(z_panel) = zoomed_panel_id
                    .as_deref()
                    .filter(|_| count > 1)
                    .and_then(|z_id| tree.find_panel(z_id))
                {
                    self.render_panel(
                        z_panel,
                        active_panel_id.as_deref() == Some(z_panel.id.as_str()),
                        count,
                        broadcast_enabled,
                        has_active_drag,
                        cx,
                    )
                    .into_any_element()
                } else {
                    self.render_layout(
                        &tree,
                        active_panel_id.as_deref(),
                        count,
                        broadcast_enabled,
                        has_active_drag,
                        cx,
                    )
                }
            }
            None => {
                let actions = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("empty-ws-new-term", "New Terminal")
                            .primary()
                            .icon("terminal")
                            .on_click(|_, cx| {
                                workspace_store(cx).update(cx, |w, cx| {
                                    let def = w.default_profile();
                                    w.add_tab(None, def, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("empty-ws-ssh", "SSH Profiles")
                            .icon("server")
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_drawer(ActiveDrawer::SshProfiles, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("empty-ws-sftp", "SFTP Browser")
                            .icon("folder-open")
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.set_active_view(ActiveView::Sftp, cx);
                                });
                            }),
                    )
                    .into_any_element();

                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(empty_state(
                        "terminal",
                        "No Active Terminals",
                        "Open a local terminal, connect via SSH, or browse remote files.",
                        Some(actions),
                    ))
                    .into_any_element()
            }
        };

        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .child(content)
    }
}

fn render_tab_status_view(
    panel_id: &str,
    tab: &Tab,
    cx: &gpui::App,
) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
    let ws = workspace_store(cx);
    let pid = panel_id.to_string();
    let tid = tab.id.clone();

    match &tab.status {
        TabStatus::Connecting => {
            let pid_c = pid.clone();
            let tid_c = tid.clone();
            let ws_c = ws.clone();
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .child(
                    div()
                        .w_full()
                        .max_w(px(420.0))
                        .p_6()
                        .rounded_xl()
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .p_3()
                                .rounded_full()
                                .bg(c.accent_bg)
                                .child(icon("plug-zap", 22.0, c.accent)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_primary)
                                .child(format!("Connecting to {}...", tab.title)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c.text_muted)
                                .child("Establishing terminal session..."),
                        )
                        .child(
                            Button::new(SharedString::from(format!("tab-cancel-{tid_c}")), "Cancel")
                                .ghost()
                                .icon("x")
                                .on_click(move |_, cx| {
                                    ws_c.update(cx, |w, cx| w.close_tab(&pid_c, &tid_c, cx));
                                }),
                        ),
                )
                .into_any_element()
        }
        TabStatus::Error(err) => {
            let pid_r = pid.clone();
            let tid_r = tid.clone();
            let ws_r = ws.clone();
            let pid_c = pid.clone();
            let tid_c = tid.clone();
            let ws_c = ws.clone();
            let ssh_pid = tab.ssh_profile_id.clone();

            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .child(
                    div()
                        .w_full()
                        .max_w(px(460.0))
                        .p_6()
                        .rounded_xl()
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .p_2p5()
                                        .rounded_full()
                                        .bg(p.danger_bg_strong)
                                        .child(icon("triangle-alert", 20.0, p.danger_icon)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c.text_primary)
                                                .child("Connection Failed"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(c.text_muted)
                                                .truncate()
                                                .child(tab.title.clone()),
                                        ),
                                ),
                        )
                        .child(alert_box(AlertKind::Error, err.clone()))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new(
                                        SharedString::from(format!("tab-close-err-{tid_c}")),
                                        "Close Tab",
                                    )
                                    .ghost()
                                    .icon("x")
                                    .on_click(move |_, cx| {
                                        ws_c.update(cx, |w, cx| w.close_tab(&pid_c, &tid_c, cx));
                                    }),
                                )
                                .when_some(ssh_pid, |el, spid| {
                                    el.child(
                                        Button::new(
                                            SharedString::from(format!("tab-edit-err-{tid}")),
                                            "Edit Profile",
                                        )
                                        .icon("pencil")
                                        .on_click(move |_, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_ssh_profile_editor(Some(spid.clone()), cx);
                                            });
                                        }),
                                    )
                                })
                                .child(
                                    Button::new(
                                        SharedString::from(format!("tab-reconn-err-{tid_r}")),
                                        "Reconnect",
                                    )
                                    .primary()
                                    .icon("refresh-cw")
                                    .on_click(move |_, cx| {
                                        ws_r.update(cx, |w, cx| {
                                            w.reconnect_tab(&pid_r, &tid_r, cx);
                                        });
                                    }),
                                ),
                        ),
                )
                .into_any_element()
        }
        TabStatus::Disconnected(reason) => {
            let pid_r = pid.clone();
            let tid_r = tid.clone();
            let ws_r = ws.clone();
            let pid_c = pid.clone();
            let tid_c = tid.clone();
            let ws_c = ws.clone();
            let ssh_pid = tab.ssh_profile_id.clone();

            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .child(
                    div()
                        .w_full()
                        .max_w(px(440.0))
                        .p_6()
                        .rounded_xl()
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .p_3()
                                .rounded_full()
                                .bg(p.amber_bg)
                                .child(icon("unplug", 22.0, p.amber_text)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_primary)
                                .child("Session Disconnected"),
                        )
                        .when_some(reason.clone(), |el, r| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child(r),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .pt_1()
                                .child(
                                    Button::new(
                                        SharedString::from(format!("tab-close-disc-{tid_c}")),
                                        "Close Tab",
                                    )
                                    .ghost()
                                    .icon("x")
                                    .on_click(move |_, cx| {
                                        ws_c.update(cx, |w, cx| w.close_tab(&pid_c, &tid_c, cx));
                                    }),
                                )
                                .when_some(ssh_pid, |el, spid| {
                                    el.child(
                                        Button::new(
                                            SharedString::from(format!("tab-edit-disc-{tid}")),
                                            "Edit Profile",
                                        )
                                        .icon("pencil")
                                        .on_click(move |_, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_ssh_profile_editor(Some(spid.clone()), cx);
                                            });
                                        }),
                                    )
                                })
                                .child(
                                    Button::new(
                                        SharedString::from(format!("tab-reconn-disc-{tid_r}")),
                                        "Reconnect",
                                    )
                                    .primary()
                                    .icon("refresh-cw")
                                    .on_click(move |_, cx| {
                                        ws_r.update(cx, |w, cx| {
                                            w.reconnect_tab(&pid_r, &tid_r, cx);
                                        });
                                    }),
                                ),
                        ),
                )
                .into_any_element()
        }
        TabStatus::Connected => div().into_any_element(),
    }
}

fn render_disconnected_banner(
    panel_id: &str,
    tab_id: &str,
    reason: Option<&str>,
    cx: &gpui::App,
) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
    let ws_r = workspace_store(cx);
    let ws_c = ws_r.clone();
    let pid_r = panel_id.to_string();
    let tid_r = tab_id.to_string();
    let pid_c = panel_id.to_string();
    let tid_c = tab_id.to_string();

    let msg = match reason {
        Some(r) if !r.is_empty() => format!("Session disconnected: {r}"),
        _ => "Session disconnected".to_string(),
    };

    div()
        .absolute()
        .bottom_4()
        .left_4()
        .right_4()
        .px_3p5()
        .py_2p5()
        .rounded_lg()
        .bg(c.bg_secondary)
        .border_1()
        .border_color(c.border_strong)
        .shadow_lg()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(icon("unplug", 15.0, p.amber_text))
                .child(
                    div()
                        .text_xs()
                        .text_color(c.text_primary)
                        .truncate()
                        .child(msg),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new(
                        SharedString::from(format!("banner-close-{tid_c}")),
                        "Close Tab",
                    )
                    .ghost()
                    .on_click(move |_, cx| {
                        ws_c.update(cx, |w, cx| w.close_tab(&pid_c, &tid_c, cx));
                    }),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("banner-reconn-{tid_r}")),
                        "Reconnect",
                    )
                    .primary()
                    .icon("refresh-cw")
                    .on_click(move |_, cx| {
                        ws_r.update(cx, |w, cx| w.reconnect_tab(&pid_r, &tid_r, cx));
                    }),
                ),
        )
}
