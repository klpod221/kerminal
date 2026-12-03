// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::types::{
    format_file_size, format_permissions, format_timestamp, icon_for_entry,
    sort_and_filter_entries, BrowserEntry, PaneSide, SortField, SortOrder,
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

impl SftpBrowserView {
    pub(super) fn render_pane(&self, side: PaneSide, cx: &mut Context<Self>) -> AnyElement {
        let entity = cx.entity().clone();
        let (title, icon_name, is_remote_disconnected) = match side {
            PaneSide::Local => ("Local", "laptop", false),
            PaneSide::Remote => ("Remote", "server", self.session_id.is_none()),
        };

        let (path_input, filter_input, (sort_field, sort_order), show_hidden, loading, error) =
            match side {
                PaneSide::Local => (
                    self.local_path_input.clone(),
                    self.local_filter_input.clone(),
                    self.local_sort,
                    self.local_show_hidden,
                    self.local_loading,
                    self.local_error.clone(),
                ),
                PaneSide::Remote => (
                    self.remote_path_input.clone(),
                    self.remote_filter_input.clone(),
                    self.remote_sort,
                    self.remote_show_hidden,
                    self.remote_loading,
                    self.remote_error.clone(),
                ),
            };

        let prefix = match side {
            PaneSide::Local => "local",
            PaneSide::Remote => "remote",
        };

        let query = filter_input.read(cx).value().to_string();
        let raw_entries = match side {
            PaneSide::Local => &self.local_entries,
            PaneSide::Remote => &self.remote_entries,
        };
        let visible_entries =
            sort_and_filter_entries(raw_entries, &query, show_hidden, sort_field, sort_order);

        let selected_set = match side {
            PaneSide::Local => &self.local_selected,
            PaneSide::Remote => &self.remote_selected,
        };
        let total_count = visible_entries.len();
        let selected_count = selected_set.len();

        let header = div()
            .h(px(36.0))
            .px_2p5()
            .bg(rgb(BG_SECONDARY))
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
                    .gap_1p5()
                    .child(icon(icon_name, 14.0, rgb(BLUE_400)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(title),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child({
                        let ent = entity.clone();
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-up")),
                            "arrow-up",
                        )
                        .on_click(move |_, cx| {
                            ent.update(cx, |this, cx| this.navigate_up(side, cx));
                        })
                    })
                    .child({
                        let ent = entity.clone();
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-refresh")),
                            "refresh-cw",
                        )
                        .on_click(move |_, cx| {
                            ent.update(cx, |this, cx| match side {
                                PaneSide::Local => {
                                    let p = this.local_path.clone();
                                    this.load_local_dir(p, cx);
                                }
                                PaneSide::Remote => {
                                    let p = this.remote_path.clone();
                                    this.load_remote_dir(p, cx);
                                }
                            });
                        })
                    })
                    .child({
                        let ent = entity.clone();
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-mkdir")),
                            "folder-plus",
                        )
                        .on_click(move |_, cx| {
                            ent.update(cx, |this, cx| this.open_create_folder(side, cx));
                        })
                    })
                    .child({
                        let ent = entity.clone();
                        Button::icon_only(
                            SharedString::from(format!("sftp-{prefix}-hidden")),
                            if show_hidden { "eye" } else { "eye-off" },
                        )
                        .active(show_hidden)
                        .on_click(move |_, cx| {
                            ent.update(cx, |this, cx| {
                                match side {
                                    PaneSide::Local => this.local_show_hidden = !this.local_show_hidden,
                                    PaneSide::Remote => {
                                        this.remote_show_hidden = !this.remote_show_hidden
                                    }
                                }
                                cx.notify();
                            });
                        })
                    }),
            );

        let path_and_filter = div()
            .px_2p5()
            .py_1p5()
            .bg(rgb(BG_PRIMARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex().flex_1().min_w_0().child(path_input))
            .child(div().flex().w(px(130.0)).flex_shrink_0().child(filter_input));

        let current_path = match side {
            PaneSide::Local => self.local_path.as_str(),
            PaneSide::Remote => self.remote_path.as_str(),
        };
        let show_parent_row = current_path != "/";

        let table_header = self.render_sort_header(side, sort_field, sort_order, cx);

        let body: AnyElement = if is_remote_disconnected {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "server",
                    if self.connecting {
                        "Connecting to SFTP..."
                    } else {
                        "Remote Disconnected"
                    },
                    "Select an SSH profile in the toolbar above and click Connect.",
                    None,
                ))
                .into_any_element()
        } else if let Some(err) = error {
            div()
                .flex_1()
                .p_4()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state("triangle-alert", "Failed to load directory", err, None))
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
                .children(visible_entries.iter().enumerate().map(|(idx, entry)| {
                    self.render_entry_row(side, idx, entry, cx)
                }))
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

        let footer = div()
            .h(px(26.0))
            .px_2p5()
            .bg(rgb(BG_SECONDARY))
            .border_t_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .justify_between()
            .text_xs()
            .text_color(rgb(TEXT_DIM))
            .child(format!("{total_count} item(s)"))
            .when(selected_count > 0, |el| {
                el.child(
                    div()
                        .text_color(rgb(BLUE_400))
                        .child(format!("{selected_count} selected")),
                )
            });

        let ent_drop_internal = entity.clone();
        let ent_drop_ext = entity;

        div()
            .id(SharedString::from(format!("sftp-{prefix}-pane")))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .border_2()
            .border_color(rgba(0x00000000))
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
                ent_drop_internal.update(cx, |this, cx| match side {
                    PaneSide::Remote => this.upload_paths(paths, cx),
                    PaneSide::Local => this.download_paths(paths, cx),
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
                ent_drop_ext.update(cx, |this, cx| match side {
                    PaneSide::Remote => this.upload_paths(paths, cx),
                    PaneSide::Local => this.copy_external_to_local(paths, cx),
                });
            })
            .child(header)
            .child(path_and_filter)
            .child(table_header)
            .child(body)
            .child(footer)
            .into_any_element()
    }

    fn render_sort_header(
        &self,
        side: PaneSide,
        active_field: SortField,
        order: SortOrder,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let prefix = match side {
            PaneSide::Local => "local",
            PaneSide::Remote => "remote",
        };

        let col_btn = |id_suffix: &'static str,
                       label: &'static str,
                       field: SortField,
                       width: Option<f32>| {
            let ent = cx.entity().clone();
            let is_active = active_field == field;
            let arrow = if is_active {
                if order == SortOrder::Asc {
                    " ▲"
                } else {
                    " ▼"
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
                        let slot = match side {
                            PaneSide::Local => &mut this.local_sort,
                            PaneSide::Remote => &mut this.remote_sort,
                        };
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
            .h(px(28.0))
            .px_3()
            .bg(rgb(BG_PRIMARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .gap_3()
            .child(col_btn("name", "Name", SortField::Name, None))
            .child(col_btn("size", "Size", SortField::Size, Some(76.0)))
            .child(col_btn("mod", "Modified", SortField::Modified, Some(136.0)))
            .child(
                div()
                    .w(px(82.0))
                    .text_right()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(TEXT_DIM))
                    .child("Perms"),
            )
    }

    fn render_parent_row(&self, side: PaneSide, cx: &mut Context<Self>) -> impl IntoElement {
        let prefix = match side {
            PaneSide::Local => "local",
            PaneSide::Remote => "remote",
        };
        let ent = cx.entity().clone();
        div()
            .id(SharedString::from(format!("sftp-{prefix}-parent-row")))
            .h(px(30.0))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .border_b_1()
            .border_color(rgba(ZINC_800_70))
            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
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
            .child(div().w(px(76.0)).text_right().text_xs().text_color(rgb(TEXT_DIM)).child("—"))
            .child(div().w(px(136.0)).text_right().text_xs().text_color(rgb(TEXT_DIM)).child("—"))
            .child(div().w(px(82.0)).text_right().text_xs().text_color(rgb(TEXT_DIM)).child("—"))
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
        let prefix = match side {
            PaneSide::Local => "local",
            PaneSide::Remote => "remote",
        };
        let selected_set = match side {
            PaneSide::Local => &self.local_selected,
            PaneSide::Remote => &self.remote_selected,
        };
        let is_selected = selected_set.contains(&entry.path);
        let (icon_name, icon_col) = icon_for_entry(entry);
        let size_str = if entry.is_directory() {
            "—".to_string()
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

        let ent_left = cx.entity().clone();
        let ent_right = cx.entity().clone();
        let entry_left = entry.clone();
        let entry_right = entry.clone();

        div()
            .id(SharedString::from(format!("sftp-{prefix}-row-{idx}")))
            .h(px(30.0))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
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
                    .w(px(76.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .truncate()
                    .child(size_str),
            )
            .child(
                div()
                    .w(px(136.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .truncate()
                    .child(mod_str),
            )
            .child(
                div()
                    .w(px(82.0))
                    .text_right()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child(perm_str),
            )
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                let multi = event.modifiers.control || event.modifiers.shift;
                let dbl = event.click_count >= 2;
                let e = entry_left.clone();
                ent_left.update(cx, |this, cx| {
                    if dbl {
                        this.open_entry(side, &e, cx);
                        return;
                    }
                    let set = match side {
                        PaneSide::Local => &mut this.local_selected,
                        PaneSide::Remote => &mut this.remote_selected,
                    };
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
                    let set = match side {
                        PaneSide::Local => &mut this.local_selected,
                        PaneSide::Remote => &mut this.remote_selected,
                    };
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
        let connected = self.session_id.is_some();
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

        let selected_paths: Vec<String> = match side {
            PaneSide::Local => self.local_selected.iter().cloned().collect(),
            PaneSide::Remote => self.remote_selected.iter().cloned().collect(),
        };
        let tx_paths = if selected_paths.is_empty() {
            vec![entry.path.clone()]
        } else {
            selected_paths.clone()
        };

        if connected {
            let ent_tx = ent.clone();
            let (label, icon_n) = match side {
                PaneSide::Local => ("Upload to Remote", "upload"),
                PaneSide::Remote => ("Download to Local", "download"),
            };
            items.push(
                ContextMenuItem::new("sftp-ctx-transfer", label, move |_, cx| {
                    let paths = tx_paths.clone();
                    ent_tx.update(cx, |this, cx| match side {
                        PaneSide::Local => this.upload_paths(paths, cx),
                        PaneSide::Remote => this.download_paths(paths, cx),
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

        if side == PaneSide::Remote {
            let e_chmod = entry.clone();
            let ent_chmod = ent.clone();
            items.push(
                ContextMenuItem::new("sftp-ctx-chmod", "Permissions (chmod)", move |_, cx| {
                    let e = e_chmod.clone();
                    ent_chmod.update(cx, |this, cx| this.open_chmod(e, cx));
                })
                .icon("shield"),
            );
        }

        let selected_paths: Vec<String> = match side {
            PaneSide::Local => self.local_selected.iter().cloned().collect(),
            PaneSide::Remote => self.remote_selected.iter().cloned().collect(),
        };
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
        if side == PaneSide::Remote && self.session_id.is_none() {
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

    pub(super) fn open_rename(&mut self, side: PaneSide, entry: BrowserEntry, cx: &mut Context<Self>) {
        let old_path = entry.path.clone();
        let old_path_sub = old_path.clone();
        let ent = cx.entity().clone();
        let input = cx.new(|cx| {
            let mut t = TextInput::new("New name", cx).with_on_event(move |action, _, cx| {
                match action {
                    TextInputAction::Submit(name) => {
                        let op = old_path_sub.clone();
                        ent.update(cx, |this, cx| this.rename_entry(side, op, name, cx));
                    }
                    TextInputAction::Escape => {
                        ent.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }
                    _ => {}
                }
            });
            t.set_value(entry.name, cx);
            t
        });
        self.overlay = SftpOverlay::Rename {
            side,
            old_path,
            input,
        };
        cx.notify();
    }

    pub(super) fn open_chmod(&mut self, entry: BrowserEntry, cx: &mut Context<Self>) {
        let path = entry.path.clone();
        let path_sub = path.clone();
        let octal = format!("{:o}", entry.permissions & 0o777);
        let ent = cx.entity().clone();
        let mode_input = cx.new(|cx| {
            let mut t = TextInput::new("e.g. 755", cx).with_on_event(move |action, _, cx| {
                match action {
                    TextInputAction::Submit(mode) => {
                        let p = path_sub.clone();
                        ent.update(cx, |this, cx| this.chmod_entry(p, mode, cx));
                    }
                    TextInputAction::Escape => {
                        ent.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }
                    _ => {}
                }
            });
            t.set_value(octal, cx);
            t
        });
        self.overlay = SftpOverlay::Chmod { path, mode_input };
        cx.notify();
    }
}
