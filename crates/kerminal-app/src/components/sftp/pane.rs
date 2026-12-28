// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::types::{
    sort_and_filter_entries, PaneSide,
};
use super::{SftpBrowserView, SftpOverlay};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{
    empty_state, icon, Button,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, ExternalPaths,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

#[derive(Clone)]
pub(super) struct DraggedSftpItems {
    source_side: PaneSide,
    paths: Vec<String>,
    label: String,
    is_dir: bool,
}

pub(super) struct DraggedSftpGhost {
    label: String,
    is_dir: bool,
}

impl Render for DraggedSftpGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        div()
            .px_2p5()
            .py_1()
            .rounded_md()
            .bg(p.ghost_bg)
            .border_1()
            .border_color(c.accent_border)
            .shadow_md()
            .flex()
            .items_center()
            .gap_1p5()
            .child(icon(
                if self.is_dir { "folder" } else { "file" },
                13.0,
                c.accent,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_primary)
                    .child(self.label.clone()),
            )
    }
}

pub(super) fn render_checkbox(checked: bool, accent: gpui::Rgba, accent_bg: gpui::Rgba) -> impl IntoElement {
    div()
        .w(px(13.0))
        .h(px(13.0))
        .rounded(px(3.0))
        .flex_shrink_0()
        .border_1()
        .border_color(if checked {
            accent
        } else {
            gpui::rgba(0x71717a88)
        })
        .bg(if checked {
            accent_bg
        } else {
            gpui::rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| el.child(icon("check", 9.0, accent)))
}

impl SftpBrowserView {
    pub(super) fn render_pane(&self, side: PaneSide, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let entity = cx.entity().clone();
        let pane = self.pane(side);
        let opposite = self.pane(side.opposite());
        let prefix = side.prefix();
        let is_active = self.active_side == side;
        let is_connected = pane.endpoint.is_connected();
        let opposite_connected = opposite.endpoint.is_connected();

        let (sort_field, sort_order) = pane.sort;
        let show_hidden = pane.show_hidden;
        let show_filter = pane.show_filter;
        let host_picker_open = pane.host_picker_open;
        let history_open = pane.history_open;
        let loading = pane.loading;
        let connecting = pane.connecting;
        let error = pane.error.clone();

        let query = pane.filter_input.read(cx).value().to_string();
        let visible_entries =
            sort_and_filter_entries(&pane.entries, &query, show_hidden, sort_field, sort_order);
        let total_count = visible_entries.len();
        let selected_count = pane.selected.len();
        let all_selected = total_count > 0
            && visible_entries
                .iter()
                .all(|e| pane.selected.contains(&e.path));

        let endpoint_row = self.render_endpoint_row(side, cx);
        let path_row = self.render_path_row(side, cx);
        let action_row =
            self.render_action_row(side, total_count, selected_count, opposite_connected, cx);
        let table_header = self.render_sort_header(
            side,
            sort_field,
            sort_order,
            all_selected,
            &visible_entries,
            cx,
        );

        let show_parent_row = is_connected && pane.path != "/";

        let body: AnyElement = if connecting {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "server",
                    "Connecting...",
                    "Establishing SFTP session with the selected host.",
                    None,
                ))
                .into_any_element()
        } else if !is_connected {
            let ent_local = entity.clone();
            let ent_pick = entity.clone();
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .p_4()
                .child(empty_state(
                    "server",
                    "No Host Selected",
                    "Pick Local or search for an SSH host in the top bar.",
                    None,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new(
                                SharedString::from(format!("sftp-{prefix}-pick-local")),
                                "Local",
                            )
                            .icon("laptop")
                            .on_click(move |_, cx| {
                                ent_local.update(cx, |this, cx| {
                                    this.switch_pane_to_local(side, cx);
                                });
                            }),
                        )
                        .child(
                            Button::new(
                                SharedString::from(format!("sftp-{prefix}-pick-host")),
                                "Search hosts",
                            )
                            .primary()
                            .icon("search")
                            .on_click(move |_, cx| {
                                ent_pick.update(cx, |this, cx| {
                                    this.pane_mut(side).host_picker_open = true;
                                    this.pane_mut(side).history_open = false;
                                    cx.notify();
                                });
                            }),
                        ),
                )
                .into_any_element()
        } else if let Some(err) = error {
            div()
                .flex_1()
                .p_4()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "triangle-alert",
                    "Failed to load directory",
                    err,
                    None,
                ))
                .into_any_element()
        } else if loading && visible_entries.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(c.text_muted)
                .child("Loading...")
                .into_any_element()
        } else if visible_entries.is_empty() && !show_parent_row {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "folder-open",
                    "Empty Directory",
                    if query.trim().is_empty() {
                        "No files or folders in this directory."
                    } else {
                        "No items match your filter."
                    },
                    None,
                ))
                .into_any_element()
        } else {
            div()
                .id(SharedString::from(format!("sftp-{prefix}-scroll")))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(show_parent_row, |el| {
                    el.child(self.render_parent_row(side, cx))
                })
                .children(
                    visible_entries
                        .iter()
                        .enumerate()
                        .map(|(idx, entry)| self.render_entry_row(side, idx, entry, cx)),
                )
                .when(visible_entries.is_empty(), |el| {
                    el.child(
                        div()
                            .p_6()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child(if query.trim().is_empty() {
                                "Empty directory"
                            } else {
                                "No items match your filter"
                            }),
                    )
                })
                .into_any_element()
        };

        let ent_focus = entity.clone();
        let ent_drop_internal = entity.clone();
        let ent_drop_ext = entity;

        let pane_border = if is_active {
            c.accent_border
        } else {
            c.border_subtle.into()
        };

        div()
            .id(SharedString::from(format!("sftp-{prefix}-pane")))
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_md()
            .overflow_hidden()
            .bg(c.bg_primary)
            .flex()
            .flex_col()
            .border_1()
            .border_color(pane_border)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                ent_focus.update(cx, |this, cx| {
                    let changed = this.active_side != side;
                    this.active_side = side;
                    if changed {
                        cx.notify();
                    }
                });
            })
            .drag_over::<DraggedSftpItems>(move |style, dragged, _, _| {
                if dragged.source_side != side {
                    style
                        .border_color(c.accent_border)
                        .bg(p.drop_zone_bg)
                } else {
                    style
                }
            })
            .on_drop::<DraggedSftpItems>(move |dragged, _, cx| {
                if dragged.source_side == side {
                    return;
                }
                let paths = dragged.paths.clone();
                let source = dragged.source_side;
                ent_drop_internal.update(cx, |this, cx| {
                    this.transfer_paths(source, paths, cx);
                });
            })
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style
                    .border_color(c.accent_border)
                    .bg(p.drop_zone_bg)
            })
            .on_drop::<ExternalPaths>(move |external, _, cx| {
                let paths: Vec<String> = external
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                ent_drop_ext.update(cx, |this, cx| {
                    this.handle_external_drop(side, paths, cx);
                });
            })
            .child(endpoint_row)
            .child(path_row)
            .child(action_row)
            .when(show_filter, |el| {
                el.child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(c.bg_secondary)
                        .border_b_1()
                        .border_color(c.border_subtle)
                        .child(pane.filter_input.clone()),
                )
            })
            .child(table_header)
            .child(body)
            .when(host_picker_open, |el| {
                el.child(self.render_host_picker_dropdown(side, cx))
            })
            .when(history_open, |el| {
                el.child(self.render_history_dropdown(side, cx))
            })
            .into_any_element()
    }

}

mod render;
