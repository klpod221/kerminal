// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::types::{
    format_file_size, format_permissions, format_timestamp, icon_for_entry,
    sort_and_filter_entries, BrowserEntry, PaneEndpoint, PaneSide, SortField, SortOrder,
};
use super::{SftpBrowserView, SftpOverlay};
use crate::theme::ui_tokens::*;
use crate::ui::{
    context_menu_store, empty_state, icon, Button, ContextMenuItem, TextInput, TextInputAction,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AnyElement, AppContext, Context, ExternalPaths, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

#[derive(Clone)]
struct DraggedSftpItems {
    source_side: PaneSide,
    paths: Vec<String>,
    label: String,
    is_dir: bool,
}

struct DraggedSftpGhost {
    label: String,
    is_dir: bool,
}

impl Render for DraggedSftpGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2p5()
            .py_1()
            .rounded_md()
            .bg(rgba(GHOST_BG))
            .border_1()
            .border_color(rgba(BORDER_ACCENT_ACTIVE_RGBA))
            .shadow_md()
            .flex()
            .items_center()
            .gap_1p5()
            .child(icon(
                if self.is_dir { "folder" } else { "file" },
                13.0,
                rgb(BLUE_400),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(self.label.clone()),
            )
    }
}

fn render_checkbox(checked: bool) -> impl IntoElement {
    div()
        .w(px(13.0))
        .h(px(13.0))
        .rounded(px(3.0))
        .flex_shrink_0()
        .border_1()
        .border_color(if checked {
            rgb(BLUE_400)
        } else {
            rgba(0x71717a88)
        })
        .bg(if checked {
            rgba(BLUE_500_20)
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| el.child(icon("check", 9.0, rgb(BLUE_400))))
}

impl SftpBrowserView {
    pub(super) fn render_pane(&self, side: PaneSide, cx: &mut Context<Self>) -> AnyElement {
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
                .text_color(rgb(TEXT_MUTED))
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
                            .text_color(rgb(TEXT_MUTED))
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
            rgba(BORDER_ACCENT_ACTIVE_RGBA)
        } else {
            rgb(BORDER_GRAY_800).into()
        };

        div()
            .id(SharedString::from(format!("sftp-{prefix}-pane")))
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_md()
            .overflow_hidden()
            .bg(rgb(BG_PRIMARY))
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
                        .border_color(rgba(BORDER_ACCENT_ACTIVE_RGBA))
                        .bg(rgba(DROP_ZONE_BG))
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
            .drag_over::<ExternalPaths>(|style, _, _, _| {
                style
                    .border_color(rgba(BORDER_ACCENT_ACTIVE_RGBA))
                    .bg(rgba(DROP_ZONE_BG))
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
                        .bg(rgb(BG_SECONDARY))
                        .border_b_1()
                        .border_color(rgb(BORDER_GRAY_800))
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

    fn render_endpoint_row(&self, side: PaneSide, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let pane = self.pane(side);
        let prefix = side.prefix();
        let ep = &pane.endpoint;
        let is_connected = ep.is_connected();
        let is_remote = ep.is_remote();

        let (icon_name, icon_color, label, subtitle) = match ep {
            PaneEndpoint::Local => ("laptop", BLUE_400, "Local".to_string(), None),
            PaneEndpoint::Remote {
                profile_id,
                profile_name,
                ..
            } => {
                let sub = self
                    .profiles
                    .iter()
                    .find(|p| &p.base.id == profile_id)
                    .map(|p| format!("{}@{}:{}", p.username, p.host, p.port));
                ("server", SUCCESS_TEXT, profile_name.clone(), sub)
            }
            PaneEndpoint::Disconnected => {
                ("server", TEXT_MUTED, "Select host...".to_string(), None)
            }
        };

        let ent_sel = entity.clone();
        let ent_disc = entity;

        div()
            .h(px(36.0))
            .px_2()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .id(SharedString::from(format!(
                        "sftp-{prefix}-endpoint-selector"
                    )))
                    .flex_1()
                    .min_w_0()
                    .h(px(26.0))
                    .px_2()
                    .rounded_md()
                    .bg(rgb(BG_PRIMARY))
                    .border_1()
                    .border_color(if pane.host_picker_open {
                        rgba(BORDER_ACCENT_ACTIVE_RGBA)
                    } else {
                        rgb(BORDER_GRAY_800).into()
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        ent_sel.update(cx, |this, cx| {
                            this.active_side = side;
                            let next = !this.pane(side).host_picker_open;
                            this.pane_mut(side).host_picker_open = next;
                            this.pane_mut(side).history_open = false;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(icon(icon_name, 13.0, rgb(icon_color)))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_connected {
                                        rgb(TEXT_PRIMARY)
                                    } else {
                                        rgb(TEXT_MUTED)
                                    })
                                    .truncate()
                                    .child(label),
                            )
                            .when_some(subtitle, |el, sub| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .truncate()
                                        .child(sub),
                                )
                            }),
                    )
                    .child(icon("chevron-down", 12.0, rgb(TEXT_DIM))),
            )
            .when(is_remote, |el| {
                el.child(
                    Button::icon_only(
                        SharedString::from(format!("sftp-{prefix}-disconnect")),
                        "unplug",
                    )
                    .on_click(move |_, cx| {
                        ent_disc.update(cx, |this, cx| {
                            this.disconnect_pane(side, cx);
                        });
                    }),
                )
            })
    }

    fn render_path_row(&self, side: PaneSide, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let pane = self.pane(side);
        let prefix = side.prefix();
        let proto = pane.endpoint.protocol_prefix();
        let is_connected = pane.endpoint.is_connected();

        let ent_go = entity.clone();
        let ent_home = entity.clone();
        let ent_hist = entity;

        div()
            .h(px(34.0))
            .px_2()
            .bg(rgb(BG_PRIMARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .gap_1p5()
            .when(!proto.is_empty(), |el| {
                el.child(
                    div()
                        .pl_0p5()
                        .text_xs()
                        .text_color(rgb(TEXT_DIM))
                        .flex_shrink_0()
                        .child(proto),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(pane.path_input.clone()),
            )
            .child(
                Button::icon_only(
                    SharedString::from(format!("sftp-{prefix}-go")),
                    "arrow-right",
                )
                .on_click(move |_, cx| {
                    if !is_connected {
                        return;
                    }
                    ent_go.update(cx, |this, cx| {
                        let target = this.pane(side).path_input.read(cx).value().to_string();
                        this.load_pane_dir(side, target, cx);
                    });
                }),
            )
            .child(
                Button::icon_only(SharedString::from(format!("sftp-{prefix}-home")), "folder")
                    .on_click(move |_, cx| {
                        ent_home.update(cx, |this, cx| this.navigate_home(side, cx));
                    }),
            )
            .child(
                Button::icon_only(
                    SharedString::from(format!("sftp-{prefix}-history")),
                    "chevron-down",
                )
                .active(pane.history_open)
                .on_click(move |_, cx| {
                    ent_hist.update(cx, |this, cx| {
                        let next = !this.pane(side).history_open;
                        this.pane_mut(side).history_open = next;
                        this.pane_mut(side).host_picker_open = false;
                        cx.notify();
                    });
                }),
            )
    }

    fn render_action_row(
        &self,
        side: PaneSide,
        total_count: usize,
        selected_count: usize,
        opposite_connected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entity = cx.entity().clone();
        let pane = self.pane(side);
        let prefix = side.prefix();
        let is_connected = pane.endpoint.is_connected();
        let is_remote = pane.endpoint.is_remote();
        let show_hidden = pane.show_hidden;
        let show_filter = pane.show_filter;
        let has_local_remote_pair = self.local_remote_pair().is_some();

        let tx_icon = match side {
            PaneSide::Left => "arrow-right",
            PaneSide::Right => "arrow-left",
        };
        let can_transfer = is_connected && opposite_connected && selected_count > 0;
        let can_delete = is_connected && selected_count > 0;

        let ent_up = entity.clone();
        let ent_ref = entity.clone();
        let ent_hid = entity.clone();
        let ent_mkdir = entity.clone();
        let ent_del = entity.clone();
        let ent_tx = entity.clone();
        let ent_filter = entity.clone();
        let ent_menu = entity;

        let item_label = if selected_count > 0 {
            format!("{selected_count}/{total_count} selected")
        } else {
            format!("{total_count} items")
        };

        div()
            .h(px(30.0))
            .px_2()
            .bg(rgb(BG_PRIMARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-up")),
                            "arrow-up",
                        )
                        .on_click(move |_, cx| {
                            ent_up.update(cx, |this, cx| this.navigate_up(side, cx));
                        }),
                    )
                    .child(
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-refresh")),
                            "refresh-cw",
                        )
                        .on_click(move |_, cx| {
                            ent_ref.update(cx, |this, cx| this.reload_pane(side, cx));
                        }),
                    )
                    .child(
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-hidden")),
                            if show_hidden { "eye" } else { "eye-off" },
                        )
                        .active(show_hidden)
                        .on_click(move |_, cx| {
                            ent_hid.update(cx, |this, cx| {
                                this.pane_mut(side).show_hidden = !this.pane(side).show_hidden;
                                cx.notify();
                            });
                        }),
                    )
                    .child(div().mx_1().w(px(1.0)).h(px(14.0)).bg(rgb(BORDER_GRAY_800)))
                    .child(
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-mkdir")),
                            "folder-plus",
                        )
                        .on_click(move |_, cx| {
                            ent_mkdir.update(cx, |this, cx| this.open_create_folder(side, cx));
                        }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("sftp-{prefix}-delete")))
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded_sm()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!can_delete, |el| el.opacity(0.45))
                            .when(can_delete, |el| {
                                el.cursor_pointer().hover(|s| s.bg(rgba(DANGER_BG_HOVER)))
                            })
                            .child(icon(
                                "trash-2",
                                13.0,
                                if can_delete {
                                    rgb(ROSE_TEXT)
                                } else {
                                    rgb(TEXT_DIM)
                                },
                            ))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if !can_delete {
                                    return;
                                }
                                ent_del.update(cx, |this, cx| {
                                    let paths: Vec<String> =
                                        this.pane(side).selected.iter().cloned().collect();
                                    if !paths.is_empty() {
                                        this.overlay = SftpOverlay::DeleteConfirm { side, paths };
                                        cx.notify();
                                    }
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .child(div().mx_1().w(px(1.0)).h(px(14.0)).bg(rgb(BORDER_GRAY_800)))
                    .child(
                        div().when(!can_transfer, |el| el.opacity(0.4)).child(
                            Button::icon_only(
                                SharedString::from(format!("sftp-{prefix}-transfer-btn")),
                                tx_icon,
                            )
                            .on_click(move |_, cx| {
                                if !can_transfer {
                                    return;
                                }
                                ent_tx.update(cx, |this, cx| {
                                    let paths: Vec<String> =
                                        this.pane(side).selected.iter().cloned().collect();
                                    this.transfer_paths(side, paths, cx);
                                });
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(if selected_count > 0 {
                                rgb(BLUE_400)
                            } else {
                                rgb(TEXT_DIM)
                            })
                            .child(item_label),
                    )
                    .child(
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-filter-toggle")),
                            "search",
                        )
                        .active(show_filter)
                        .on_click(move |_, cx| {
                            ent_filter.update(cx, |this, cx| {
                                let next = !this.pane(side).show_filter;
                                this.pane_mut(side).show_filter = next;
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("sftp-{prefix}-more-menu")))
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded_sm()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .child(icon("menu", 13.0, rgb(TEXT_DIM)))
                            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                                let pos = event.position;
                                let ent_for_menu = ent_menu.clone();
                                let mut items = Vec::new();
                                if is_remote {
                                    let e = ent_for_menu.clone();
                                    items.push(
                                        ContextMenuItem::new(
                                            "sftp-menu-search-remote",
                                            "Search Remote Files...",
                                            move |_, cx| {
                                                e.update(cx, |this, cx| {
                                                    this.open_search_dialog(side, cx);
                                                });
                                            },
                                        )
                                        .icon("search"),
                                    );
                                }
                                if has_local_remote_pair {
                                    let e = ent_for_menu.clone();
                                    items.push(
                                        ContextMenuItem::new(
                                            "sftp-menu-compare",
                                            "Compare & Sync...",
                                            move |_, cx| {
                                                e.update(cx, |this, cx| {
                                                    this.open_compare_dialog(cx);
                                                });
                                            },
                                        )
                                        .icon("git-compare"),
                                    );
                                }
                                {
                                    let e = ent_for_menu.clone();
                                    items.push(
                                        ContextMenuItem::new(
                                            "sftp-menu-hidden",
                                            if show_hidden {
                                                "Hide Dotfiles"
                                            } else {
                                                "Show Dotfiles"
                                            },
                                            move |_, cx| {
                                                e.update(cx, |this, cx| {
                                                    this.pane_mut(side).show_hidden =
                                                        !this.pane(side).show_hidden;
                                                    cx.notify();
                                                });
                                            },
                                        )
                                        .icon(if show_hidden { "eye-off" } else { "eye" }),
                                    );
                                }
                                {
                                    let e = ent_for_menu;
                                    items.push(
                                        ContextMenuItem::new(
                                            "sftp-menu-refresh",
                                            "Refresh",
                                            move |_, cx| {
                                                e.update(cx, |this, cx| {
                                                    this.reload_pane(side, cx);
                                                });
                                            },
                                        )
                                        .icon("refresh-cw"),
                                    );
                                }
                                context_menu_store(cx).update(cx, |m, cx| {
                                    m.show(pos, items, cx);
                                });
                                cx.stop_propagation();
                            }),
                    ),
            )
    }

    fn render_host_picker_dropdown(&self, side: PaneSide, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().clone();
        let prefix = side.prefix();
        let query = self
            .pane(side)
            .host_search_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let is_local_active = self.pane(side).endpoint.is_local();

        let filtered_profiles: Vec<_> = self
            .profiles
            .iter()
            .filter(|p| {
                if query.is_empty() {
                    return true;
                }
                p.display_name().to_lowercase().contains(&query)
                    || p.host.to_lowercase().contains(&query)
                    || p.username.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        let ent_local = entity.clone();
        let ent_close = entity.clone();

        let host_search_input = self.pane(side).host_search_input.clone();

        div()
            .id(SharedString::from(format!("sftp-{prefix}-host-dropdown")))
            .occlude()
            .absolute()
            .top(px(36.0))
            .left(px(8.0))
            .w(px(300.0))
            .max_h(px(340.0))
            .rounded_md()
            .bg(rgb(BG_SECONDARY))
            .border_1()
            .border_color(rgb(BORDER_GRAY_800))
            .shadow_lg()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .p_1p5()
                    .border_b_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .child(host_search_input),
            )
            .child(
                div()
                    .id(SharedString::from(format!(
                        "sftp-{prefix}-host-dropdown-list"
                    )))
                    .flex_1()
                    .min_h_0()
                    .max_h(px(280.0))
                    .overflow_y_scroll()
                    .p_1()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .id(SharedString::from(format!("sftp-{prefix}-hp-local")))
                            .px_2()
                            .py_1p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .bg(if is_local_active {
                                rgba(BLUE_500_20)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon("laptop", 13.0, rgb(BLUE_400)))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Local"),
                                    ),
                            )
                            .when(is_local_active, |el| {
                                el.child(icon("check", 12.0, rgb(BLUE_400)))
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                ent_local.update(cx, |this, cx| {
                                    this.switch_pane_to_local(side, cx);
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_GRAY_800)))
                    .when(filtered_profiles.is_empty(), |el| {
                        el.child(
                            div()
                                .px_2()
                                .py_2()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child("No matching SSH hosts"),
                        )
                    })
                    .children(filtered_profiles.into_iter().enumerate().map(|(idx, p)| {
                        let pid = p.base.id.clone();
                        let name = p.display_name();
                        let subtitle = format!("{}@{}:{}", p.username, p.host, p.port);
                        let is_selected = matches!(
                            &self.pane(side).endpoint,
                            PaneEndpoint::Remote { profile_id, .. } if profile_id == &pid
                        );
                        let ent_p = entity.clone();
                        div()
                            .id(SharedString::from(format!("sftp-{prefix}-hp-{idx}")))
                            .px_2()
                            .py_1p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .bg(if is_selected {
                                rgba(BLUE_500_20)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon("server", 13.0, rgb(SUCCESS_TEXT)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .truncate()
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_DIM))
                                                    .truncate()
                                                    .child(subtitle),
                                            ),
                                    ),
                            )
                            .when(is_selected, |el| {
                                el.child(icon("check", 12.0, rgb(BLUE_400)))
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let pid = pid.clone();
                                ent_p.update(cx, |this, cx| {
                                    this.connect_pane_profile(side, pid, cx);
                                });
                                cx.stop_propagation();
                            })
                    }))
                    .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_GRAY_800)))
                    .child(
                        div()
                            .id(SharedString::from(format!("sftp-{prefix}-hp-close")))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .text_center()
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)).text_color(rgb(TEXT_PRIMARY)))
                            .child("Close")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                ent_close.update(cx, |this, cx| {
                                    this.pane_mut(side).host_picker_open = false;
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_history_dropdown(&self, side: PaneSide, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().clone();
        let prefix = side.prefix();
        let history = self.pane(side).path_history.clone();

        div()
            .id(SharedString::from(format!(
                "sftp-{prefix}-history-dropdown"
            )))
            .occlude()
            .absolute()
            .top(px(70.0))
            .left(px(8.0))
            .right(px(8.0))
            .max_h(px(240.0))
            .rounded_md()
            .bg(rgb(BG_SECONDARY))
            .border_1()
            .border_color(rgb(BORDER_GRAY_800))
            .shadow_lg()
            .overflow_y_scroll()
            .p_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .when(history.is_empty(), |el| {
                el.child(
                    div()
                        .px_2()
                        .py_2()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("No recent paths"),
                )
            })
            .children(history.into_iter().enumerate().map(|(idx, path)| {
                let ent_h = entity.clone();
                let p_show = path.clone();
                div()
                    .id(SharedString::from(format!("sftp-{prefix}-hist-{idx}")))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(rgb(TEXT_SECONDARY))
                    .truncate()
                    .hover(|s| s.bg(rgb(SURFACE_HOVER)).text_color(rgb(TEXT_PRIMARY)))
                    .child(p_show)
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let p = path.clone();
                        ent_h.update(cx, |this, cx| {
                            this.load_pane_dir(side, p, cx);
                        });
                        cx.stop_propagation();
                    })
            }))
            .into_any_element()
    }

    fn render_sort_header(
        &self,
        side: PaneSide,
        active_field: SortField,
        order: SortOrder,
        all_selected: bool,
        visible_entries: &[BrowserEntry],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let prefix = side.prefix();
        let ent_all = cx.entity().clone();
        let visible_paths: Vec<String> = visible_entries.iter().map(|e| e.path.clone()).collect();

        let col_btn =
            |id_suffix: &'static str, label: &'static str, field: SortField, width: Option<f32>| {
                let ent = cx.entity().clone();
                let is_active = active_field == field;
                let arrow = if is_active {
                    if order == SortOrder::Asc {
                        " ↑"
                    } else {
                        " ↓"
                    }
                } else {
                    ""
                };
                let el = div()
                    .id(SharedString::from(format!(
                        "sftp-{prefix}-sort-{id_suffix}"
                    )))
                    .cursor_pointer()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_active {
                        rgb(TEXT_PRIMARY)
                    } else {
                        rgb(TEXT_DIM)
                    })
                    .hover(|s| s.text_color(rgb(TEXT_PRIMARY)))
                    .child(format!("{label}{arrow}"))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        ent.update(cx, |this, cx| {
                            let slot = &mut this.pane_mut(side).sort;
                            if slot.0 == field {
                                slot.1 = slot.1.toggle();
                            } else {
                                *slot = (field, SortOrder::Asc);
                            }
                            cx.notify();
                        });
                    });

                match width {
                    Some(w) => el.w(px(w)).text_right().into_any_element(),
                    None => el.flex_1().min_w_0().into_any_element(),
                }
            };

        div()
            .h(px(26.0))
            .px_2p5()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .gap_2p5()
            .child(
                div()
                    .id(SharedString::from(format!("sftp-{prefix}-select-all")))
                    .cursor_pointer()
                    .child(render_checkbox(all_selected))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let paths = visible_paths.clone();
                        ent_all.update(cx, |this, cx| {
                            let set = &mut this.pane_mut(side).selected;
                            if all_selected {
                                set.clear();
                            } else {
                                set.clear();
                                for p in paths {
                                    set.insert(p);
                                }
                            }
                            cx.notify();
                        });
                    }),
            )
            .child(col_btn("name", "Name", SortField::Name, None))
            .child(
                div()
                    .w(px(86.0))
                    .text_right()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(TEXT_DIM))
                    .child("Permissions"),
            )
            .child(col_btn("size", "Size", SortField::Size, Some(72.0)))
            .child(col_btn("mod", "Time", SortField::Modified, Some(92.0)))
    }

    fn render_parent_row(&self, side: PaneSide, cx: &mut Context<Self>) -> impl IntoElement {
        let prefix = side.prefix();
        let ent = cx.entity().clone();
        div()
            .id(SharedString::from(format!("sftp-{prefix}-parent-row")))
            .h(px(28.0))
            .px_2p5()
            .flex()
            .items_center()
            .gap_2p5()
            .cursor_pointer()
            .border_b_1()
            .border_color(rgba(ZINC_800_70))
            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
            .child(div().w(px(13.0)).flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon("folder", 14.0, rgb(BLUE_400)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(".."),
                    ),
            )
            .child(
                div()
                    .w(px(86.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child("—"),
            )
            .child(
                div()
                    .w(px(72.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child("—"),
            )
            .child(
                div()
                    .w(px(92.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child("—"),
            )
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                ent.update(cx, |this, cx| this.navigate_up(side, cx));
            })
    }

    fn render_entry_row(
        &self,
        side: PaneSide,
        idx: usize,
        entry: &BrowserEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let prefix = side.prefix();
        let selected_set = &self.pane(side).selected;
        let is_selected = selected_set.contains(&entry.path);
        let (icon_name, icon_col) = icon_for_entry(entry);
        let size_str = if entry.is_directory() {
            String::new()
        } else {
            format_file_size(entry.size)
        };
        let mod_str = format_timestamp(entry.modified);
        let perm_str = format_permissions(entry.permissions);

        let drag_paths: Vec<String> = if is_selected && selected_set.len() > 1 {
            selected_set.iter().cloned().collect()
        } else {
            vec![entry.path.clone()]
        };
        let drag_label = if drag_paths.len() > 1 {
            format!("{} items", drag_paths.len())
        } else {
            entry.name.clone()
        };
        let drag_payload = DraggedSftpItems {
            source_side: side,
            paths: drag_paths,
            label: drag_label,
            is_dir: entry.is_directory(),
        };

        let ent_chk = cx.entity().clone();
        let ent_left = cx.entity().clone();
        let ent_right = cx.entity().clone();
        let entry_path_chk = entry.path.clone();
        let entry_left = entry.clone();
        let entry_right = entry.clone();

        div()
            .id(SharedString::from(format!("sftp-{prefix}-row-{idx}")))
            .h(px(28.0))
            .px_2p5()
            .flex()
            .items_center()
            .gap_2p5()
            .cursor_pointer()
            .border_b_1()
            .border_color(rgba(ZINC_800_70))
            .bg(if is_selected {
                rgba(BLUE_500_20)
            } else {
                rgb(BG_PRIMARY)
            })
            .hover(|s| {
                if is_selected {
                    s.bg(rgba(BLUE_500_20))
                } else {
                    s.bg(rgb(SURFACE_HOVER))
                }
            })
            .on_drag(drag_payload, |dragged, _, _, cx| {
                cx.new(|_| DraggedSftpGhost {
                    label: dragged.label.clone(),
                    is_dir: dragged.is_dir,
                })
            })
            .child(
                div()
                    .id(SharedString::from(format!("sftp-{prefix}-chk-{idx}")))
                    .child(render_checkbox(is_selected))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let path = entry_path_chk.clone();
                        ent_chk.update(cx, |this, cx| {
                            this.active_side = side;
                            let set = &mut this.pane_mut(side).selected;
                            if !set.remove(&path) {
                                set.insert(path);
                            }
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(icon_name, 14.0, rgb(icon_col)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(if is_selected {
                                rgb(TEXT_PRIMARY)
                            } else {
                                rgb(TEXT_SECONDARY)
                            })
                            .child(if let Some(target) = &entry.symlink_target {
                                format!("{} → {target}", entry.name)
                            } else {
                                entry.name.clone()
                            }),
                    ),
            )
            .child(
                div()
                    .w(px(86.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child(perm_str),
            )
            .child(
                div()
                    .w(px(72.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .truncate()
                    .child(size_str),
            )
            .child(
                div()
                    .w(px(92.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .truncate()
                    .child(mod_str),
            )
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                let multi = event.modifiers.control || event.modifiers.shift;
                let dbl = event.click_count >= 2;
                let e = entry_left.clone();
                ent_left.update(cx, |this, cx| {
                    this.active_side = side;
                    if dbl {
                        this.open_entry(side, &e, cx);
                        return;
                    }
                    let set = &mut this.pane_mut(side).selected;
                    if multi {
                        if !set.remove(&e.path) {
                            set.insert(e.path);
                        }
                    } else {
                        set.clear();
                        set.insert(e.path);
                    }
                    cx.notify();
                });
            })
            .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                let pos = event.position;
                let e = entry_right.clone();
                ent_right.update(cx, |this, cx| {
                    this.active_side = side;
                    let set = &mut this.pane_mut(side).selected;
                    if !set.contains(&e.path) {
                        set.clear();
                        set.insert(e.path.clone());
                        cx.notify();
                    }
                    this.show_entry_context_menu(side, e, pos, cx);
                });
                cx.stop_propagation();
            })
    }

    fn show_entry_context_menu(
        &self,
        side: PaneSide,
        entry: BrowserEntry,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let ent = cx.entity().clone();
        let src_ep = &self.pane(side).endpoint;
        let dst_ep = &self.pane(side.opposite()).endpoint;
        let mut items = Vec::new();

        let e_open = entry.clone();
        let ent_open = ent.clone();
        items.push(
            ContextMenuItem::new(
                "sftp-ctx-open",
                if entry.is_directory() {
                    "Open Folder"
                } else {
                    "Edit File"
                },
                move |_, cx| {
                    let e = e_open.clone();
                    ent_open.update(cx, |this, cx| this.open_entry(side, &e, cx));
                },
            )
            .icon(if entry.is_directory() {
                "folder-open"
            } else {
                "file-code"
            }),
        );

        let selected_paths: Vec<String> = self.pane(side).selected.iter().cloned().collect();
        let tx_paths = if selected_paths.is_empty() {
            vec![entry.path.clone()]
        } else {
            selected_paths.clone()
        };

        if src_ep.is_connected() && dst_ep.is_connected() {
            let ent_tx = ent.clone();
            let dst_label = dst_ep.display_label();
            let (label, icon_n) = match (src_ep, dst_ep) {
                (PaneEndpoint::Local, PaneEndpoint::Remote { .. }) => {
                    (format!("Upload to {dst_label}"), "upload")
                }
                (PaneEndpoint::Remote { .. }, PaneEndpoint::Local) => {
                    (format!("Download to {dst_label}"), "download")
                }
                _ => (format!("Copy to {dst_label}"), "arrow-right"),
            };
            items.push(
                ContextMenuItem::new("sftp-ctx-transfer", label, move |_, cx| {
                    let paths = tx_paths.clone();
                    ent_tx.update(cx, |this, cx| {
                        this.transfer_paths(side, paths, cx);
                    });
                })
                .icon(icon_n),
            );
        }

        let e_ren = entry.clone();
        let ent_ren = ent.clone();
        items.push(
            ContextMenuItem::new("sftp-ctx-rename", "Rename", move |_, cx| {
                let e = e_ren.clone();
                ent_ren.update(cx, |this, cx| this.open_rename(side, e, cx));
            })
            .icon("pencil")
            .divider_before(),
        );

        if src_ep.is_remote() {
            let e_chmod = entry.clone();
            let ent_chmod = ent.clone();
            items.push(
                ContextMenuItem::new("sftp-ctx-chmod", "Permissions (chmod)", move |_, cx| {
                    let e = e_chmod.clone();
                    ent_chmod.update(cx, |this, cx| this.open_chmod(side, e, cx));
                })
                .icon("shield"),
            );
        }

        let del_paths = if selected_paths.is_empty() {
            vec![entry.path.clone()]
        } else {
            selected_paths
        };
        let ent_del = ent.clone();
        items.push(
            ContextMenuItem::new("sftp-ctx-delete", "Delete", move |_, cx| {
                let paths = del_paths.clone();
                ent_del.update(cx, |this, cx| {
                    this.overlay = SftpOverlay::DeleteConfirm { side, paths };
                    cx.notify();
                });
            })
            .icon("trash-2")
            .danger(true)
            .divider_before(),
        );

        context_menu_store(cx).update(cx, |m, cx| m.show(position, items, cx));
    }

    pub(super) fn open_create_folder(&mut self, side: PaneSide, cx: &mut Context<Self>) {
        if !self.pane(side).endpoint.is_connected() {
            return;
        }
        let ent = cx.entity().clone();
        let input = cx.new(|cx| {
            TextInput::new("New folder name", cx).with_on_event(move |action, _, cx| match action {
                TextInputAction::Submit(name) => {
                    ent.update(cx, |this, cx| this.create_folder(side, name, cx));
                }
                TextInputAction::Escape => {
                    ent.update(cx, |this, cx| {
                        this.overlay = SftpOverlay::None;
                        cx.notify();
                    });
                }
                _ => {}
            })
        });
        self.overlay = SftpOverlay::CreateFolder { side, input };
        cx.notify();
    }

    pub(super) fn open_rename(
        &mut self,
        side: PaneSide,
        entry: BrowserEntry,
        cx: &mut Context<Self>,
    ) {
        let old_path = entry.path.clone();
        let old_for_cb = old_path.clone();
        let ent = cx.entity().clone();
        let initial_name = entry.name.clone();
        let input = cx.new(|cx| {
            let mut t =
                TextInput::new("New name", cx).with_on_event(move |action, _, cx| match action {
                    TextInputAction::Submit(name) => {
                        let old = old_for_cb.clone();
                        ent.update(cx, |this, cx| this.rename_entry(side, old, name, cx));
                    }
                    TextInputAction::Escape => {
                        ent.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }
                    _ => {}
                });
            t.set_value(initial_name, cx);
            t
        });
        self.overlay = SftpOverlay::Rename {
            side,
            old_path,
            input,
        };
        cx.notify();
    }

    pub(super) fn open_chmod(
        &mut self,
        side: PaneSide,
        entry: BrowserEntry,
        cx: &mut Context<Self>,
    ) {
        let path = entry.path.clone();
        let path_for_cb = path.clone();
        let ent = cx.entity().clone();
        let initial_mode = format!("{:o}", entry.permissions & 0o777);
        let mode_input = cx.new(|cx| {
            let mut t =
                TextInput::new("e.g. 755", cx).with_on_event(move |action, _, cx| match action {
                    TextInputAction::Submit(m) => {
                        let p = path_for_cb.clone();
                        ent.update(cx, |this, cx| this.chmod_entry(side, p, m, cx));
                    }
                    TextInputAction::Escape => {
                        ent.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }
                    _ => {}
                });
            t.set_value(initial_mode, cx);
            t
        });
        self.overlay = SftpOverlay::Chmod {
            side,
            path,
            mode_input,
        };
        cx.notify();
    }
}
