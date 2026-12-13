// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveView, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Drawer, DrawerPosition};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, ClipboardItem, Context, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use std::path::PathBuf;
use std::time::SystemTime;

/// Default directory where session recordings (`.cast` / `.log`) and exports are saved.
pub fn recordings_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
        .join("com.klpod221.kerminal")
        .join("recordings")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolsTab {
    Recordings,
    Commands,
}

struct RecordingEntry {
    name: String,
    ext: String,
    path: PathBuf,
    size_bytes: u64,
    modified_label: String,
    modified_ts: SystemTime,
}

fn list_saved_files() -> Vec<RecordingEntry> {
    let dir = recordings_dir();
    let Ok(read_dir) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let ext = match path.extension().and_then(|e| e.to_str()) {
            Some("cast") => "cast",
            Some("log") => "log",
            _ => continue,
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified_ts = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let modified_label = chrono::DateTime::<chrono::Local>::from(modified_ts)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        entries.push(RecordingEntry {
            name,
            ext: ext.to_string(),
            path,
            size_bytes: meta.len(),
            modified_label,
            modified_ts,
        });
    }
    entries.sort_by(|a, b| b.modified_ts.cmp(&a.modified_ts));
    entries
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Non-blocking right-side drawer displaying active recordings (to focus/stop),
/// saved `.cast`/`.log` files with inline delete confirmation, and OSC 133 command blocks.
pub struct TerminalToolsDrawer {
    focus_handle: FocusHandle,
    active_tab: ToolsTab,
    entries: Vec<RecordingEntry>,
    pending_delete: Option<PathBuf>,
}

impl TerminalToolsDrawer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            active_tab: ToolsTab::Recordings,
            entries: list_saved_files(),
            pending_delete: None,
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.entries = list_saved_files();
        if let Some(pending) = &self.pending_delete {
            if !pending.exists() {
                self.pending_delete = None;
            }
        }
        cx.notify();
    }
}

impl Focusable for TerminalToolsDrawer {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TerminalToolsDrawer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open_terms = workspace_store(cx).read(cx).open_terminals(cx);
        let active_recordings: Vec<_> = open_terms
            .iter()
            .filter(|t| t.is_recording)
            .cloned()
            .collect();
        let recording_count = active_recordings.len();
        let active_blocks = open_terms
            .iter()
            .find(|t| t.is_active)
            .map(|t| t.view.read(cx).completed_command_blocks(30))
            .unwrap_or_default();
        let block_count = active_blocks.len();

        let self_entity = cx.entity().clone();
        let active_tab = self.active_tab;

        let tab_bar = div()
            .flex()
            .items_center()
            .gap_1()
            .p_1()
            .rounded_md()
            .bg(rgb(BG_PRIMARY))
            .border_1()
            .border_color(rgb(BORDER_GRAY_800))
            .child({
                let ent = self_entity.clone();
                let is_sel = active_tab == ToolsTab::Recordings;
                div()
                    .id("tools-tab-recordings")
                    .flex_1()
                    .py_1()
                    .px_2()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if is_sel {
                        rgb(BG_TERTIARY)
                    } else {
                        rgb(BG_PRIMARY)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .child(icon(
                        "video",
                        12.0,
                        rgb(if is_sel { TEXT_PRIMARY } else { TEXT_DIM }),
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(if is_sel { TEXT_PRIMARY } else { TEXT_MUTED }))
                            .child("Recordings"),
                    )
                    .when(recording_count > 0, |el| {
                        el.child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(rgb(DANGER_SOLID)),
                        )
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        ent.update(cx, |this, cx| {
                            this.active_tab = ToolsTab::Recordings;
                            this.pending_delete = None;
                            this.refresh(cx);
                        });
                        cx.stop_propagation();
                    })
            })
            .child({
                let ent = self_entity.clone();
                let is_sel = active_tab == ToolsTab::Commands;
                div()
                    .id("tools-tab-commands")
                    .flex_1()
                    .py_1()
                    .px_2()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if is_sel {
                        rgb(BG_TERTIARY)
                    } else {
                        rgb(BG_PRIMARY)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .child(icon(
                        "terminal",
                        12.0,
                        rgb(if is_sel { TEXT_PRIMARY } else { TEXT_DIM }),
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(if is_sel { TEXT_PRIMARY } else { TEXT_MUTED }))
                            .child(if block_count > 0 {
                                format!("Commands ({block_count})")
                            } else {
                                "Commands".to_string()
                            }),
                    )
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        ent.update(cx, |this, cx| {
                            this.active_tab = ToolsTab::Commands;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
            });

        let content = match active_tab {
            ToolsTab::Recordings => {
                let ent_refresh = self_entity.clone();
                let dir = recordings_dir();
                let dir_label = dir.display().to_string();

                let saved_list = if self.entries.is_empty() {
                    div()
                        .py_8()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1p5()
                        .child(icon("video", 22.0, rgb(TEXT_DIM)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child("No saved recordings yet"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child("Right-click a terminal to start recording or export scrollback."),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(self.entries.iter().enumerate().map(|(idx, entry)| {
                            let is_confirming =
                                self.pending_delete.as_ref() == Some(&entry.path);
                            let path_copy = entry.path.clone();
                            let path_open = entry.path.clone();
                            let path_arm = entry.path.clone();
                            let path_del = entry.path.clone();
                            let name_del = entry.name.clone();
                            let is_cast = entry.ext == "cast";
                            let ent_arm = self_entity.clone();
                            let ent_cancel = self_entity.clone();
                            let ent_del = self_entity.clone();
                            let meta_line = format!(
                                "{}  •  {}",
                                format_size(entry.size_bytes),
                                entry.modified_label
                            );

                            div()
                                .id(SharedString::from(format!("tools-file-{idx}")))
                                .px_2p5()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(BG_PRIMARY))
                                .border_1()
                                .border_color(if is_confirming {
                                    rgba(DANGER_BORDER)
                                } else {
                                    rgb(BORDER_GRAY_800)
                                })
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(rgb(BG_TERTIARY))
                                                .border_1()
                                                .border_color(rgb(BORDER_GRAY_800))
                                                .text_xs()
                                                .text_color(rgb(if is_cast {
                                                    ACCENT_BLUE
                                                } else {
                                                    TEXT_MUTED
                                                }))
                                                .child(format!(".{}", entry.ext)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .truncate()
                                                .child(entry.name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_DIM))
                                                .truncate()
                                                .child(meta_line),
                                        )
                                        .child(if is_confirming {
                                            div()
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "tools-del-cancel-{idx}"
                                                        )))
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_sm()
                                                        .bg(rgb(BG_TERTIARY))
                                                        .border_1()
                                                        .border_color(rgb(BORDER_GRAY_800))
                                                        .text_xs()
                                                        .text_color(rgb(TEXT_MUTED))
                                                        .cursor_pointer()
                                                        .child("Cancel")
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                ent_cancel.update(cx, |this, cx| {
                                                                    this.pending_delete = None;
                                                                    cx.notify();
                                                                });
                                                                cx.stop_propagation();
                                                            },
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "tools-del-confirm-{idx}"
                                                        )))
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_sm()
                                                        .bg(rgba(DANGER_BG))
                                                        .border_1()
                                                        .border_color(rgba(DANGER_BORDER))
                                                        .text_xs()
                                                        .text_color(rgb(ROSE_TEXT))
                                                        .cursor_pointer()
                                                        .child("Delete")
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                match std::fs::remove_file(
                                                                    &path_del,
                                                                ) {
                                                                    Ok(()) => {
                                                                        app_store(cx).update(
                                                                            cx,
                                                                            |s, cx| {
                                                                                s.push_toast(
                                                                                    ToastKind::Info,
                                                                                    format!("Deleted {name_del}"),
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        );
                                                                    }
                                                                    Err(e) => {
                                                                        app_store(cx).update(
                                                                            cx,
                                                                            |s, cx| {
                                                                                s.push_toast(
                                                                                    ToastKind::Error,
                                                                                    format!("Failed to delete: {e}"),
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        );
                                                                    }
                                                                }
                                                                ent_del.update(cx, |this, cx| {
                                                                    this.pending_delete = None;
                                                                    this.refresh(cx);
                                                                });
                                                                cx.stop_propagation();
                                                            },
                                                        ),
                                                )
                                                .into_any_element()
                                        } else {
                                            div()
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "tools-copy-{idx}"
                                                        )))
                                                        .p_1()
                                                        .rounded_sm()
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                                        .child(icon("copy", 12.0, rgb(TEXT_MUTED)))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                let text = if is_cast {
                                                                    format!(
                                                                        "asciinema play '{}'",
                                                                        path_copy.display()
                                                                    )
                                                                } else {
                                                                    path_copy.display().to_string()
                                                                };
                                                                let toast = if is_cast {
                                                                    "Copied asciinema play command"
                                                                } else {
                                                                    "Copied file path"
                                                                };
                                                                cx.write_to_clipboard(
                                                                    ClipboardItem::new_string(text),
                                                                );
                                                                app_store(cx).update(cx, |s, cx| {
                                                                    s.push_toast(
                                                                        ToastKind::Success,
                                                                        toast,
                                                                        cx,
                                                                    );
                                                                });
                                                                cx.stop_propagation();
                                                            },
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "tools-open-{idx}"
                                                        )))
                                                        .p_1()
                                                        .rounded_sm()
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                                        .child(icon(
                                                            if is_cast { "play" } else { "file-text" },
                                                            12.0,
                                                            rgb(TEXT_MUTED),
                                                        ))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                let _ = open::that(&path_open);
                                                                cx.stop_propagation();
                                                            },
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "tools-arm-del-{idx}"
                                                        )))
                                                        .p_1()
                                                        .rounded_sm()
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                                        .child(icon(
                                                            "trash-2",
                                                            12.0,
                                                            rgb(ROSE_TEXT),
                                                        ))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                ent_arm.update(cx, |this, cx| {
                                                                    this.pending_delete =
                                                                        Some(path_arm.clone());
                                                                    cx.notify();
                                                                });
                                                                cx.stop_propagation();
                                                            },
                                                        ),
                                                )
                                                .into_any_element()
                                        }),
                                )
                        }))
                        .into_any_element()
                };

                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .when(recording_count > 0, |el| {
                        let ent_section = self_entity.clone();
                        el.child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child(format!("ACTIVE RECORDINGS ({recording_count})")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .children(active_recordings.into_iter().enumerate().map(
                                    |(idx, term)| {
                                        let ent_stop = ent_section.clone();
                                        let view_stop = term.view.clone();
                                        let title_stop = term.title.clone();
                                        let panel_id = term.panel_id.clone();
                                        let tab_id = term.tab_id.clone();
                                        let is_active = term.is_active;
                                        let elapsed =
                                            term.recording_elapsed_secs.map(format_duration);
                                        let fmt_label = term
                                            .recording_format
                                            .map(|f| f.label())
                                            .unwrap_or(".cast");
                                        let rec_text = match elapsed {
                                            Some(dur) => format!("● {dur} {fmt_label}"),
                                            None => format!("● REC {fmt_label}"),
                                        };

                                        div()
                                            .id(SharedString::from(format!("tools-active-rec-{idx}")))
                                            .px_2p5()
                                            .py_2()
                                            .rounded_md()
                                            .bg(rgb(BG_PRIMARY))
                                            .border_1()
                                            .border_color(rgba(DANGER_BORDER))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(TEXT_PRIMARY))
                                                            .truncate()
                                                            .child(term.title),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(ROSE_TEXT))
                                                            .child(rec_text),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .when(!is_active, |el| {
                                                        el.child(
                                                            div()
                                                                .id(SharedString::from(format!(
                                                                    "tools-focus-{idx}"
                                                                )))
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_sm()
                                                                .bg(rgb(BG_TERTIARY))
                                                                .border_1()
                                                                .border_color(rgb(BORDER_GRAY_800))
                                                                .hover(|s| {
                                                                    s.bg(rgb(SURFACE_HOVER))
                                                                })
                                                                .text_xs()
                                                                .text_color(rgb(TEXT_MUTED))
                                                                .cursor_pointer()
                                                                .child("Focus")
                                                                .on_mouse_down(
                                                                    MouseButton::Left,
                                                                    move |_, _, cx| {
                                                                        workspace_store(cx).update(
                                                                            cx,
                                                                            |w, cx| {
                                                                                w.select_tab(
                                                                                    &panel_id,
                                                                                    &tab_id,
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        );
                                                                        app_store(cx).update(
                                                                            cx,
                                                                            |s, cx| {
                                                                                s.set_active_view(
                                                                                    ActiveView::Workspace,
                                                                                    cx,
                                                                                );
                                                                            },
                                                                        );
                                                                        cx.stop_propagation();
                                                                    },
                                                                ),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "tools-stop-{idx}"
                                                            )))
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_sm()
                                                            .bg(rgba(DANGER_BG))
                                                            .border_1()
                                                            .border_color(rgba(DANGER_BORDER))
                                                            .hover(|s| s.bg(rgba(DANGER_BG_HOVER)))
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .cursor_pointer()
                                                            .child(icon(
                                                                "square",
                                                                10.0,
                                                                rgb(ROSE_TEXT),
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(rgb(ROSE_TEXT))
                                                                    .child("Stop"),
                                                            )
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    view_stop.update(
                                                                        cx,
                                                                        |v, cx| {
                                                                            v.toggle_recording_with_label(
                                                                                Some(&title_stop),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    ent_stop.update(
                                                                        cx,
                                                                        |this, cx| this.refresh(cx),
                                                                    );
                                                                    cx.stop_propagation();
                                                                },
                                                            ),
                                                    ),
                                            )
                                    },
                                )),
                        )
                        .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_GRAY_800)))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("SAVED FILES ({})", self.entries.len())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("tools-open-folder")
                                            .p_1()
                                            .rounded_sm()
                                            .bg(rgb(BG_PRIMARY))
                                            .border_1()
                                            .border_color(rgb(BORDER_GRAY_800))
                                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                            .cursor_pointer()
                                            .child(icon("folder-open", 12.0, rgb(TEXT_MUTED)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = std::fs::create_dir_all(&dir);
                                                let _ = open::that(&dir);
                                                cx.stop_propagation();
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("tools-refresh")
                                            .p_1()
                                            .rounded_sm()
                                            .bg(rgb(BG_PRIMARY))
                                            .border_1()
                                            .border_color(rgb(BORDER_GRAY_800))
                                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                            .cursor_pointer()
                                            .child(icon("refresh-cw", 12.0, rgb(TEXT_MUTED)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                ent_refresh.update(cx, |this, cx| this.refresh(cx));
                                                cx.stop_propagation();
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .truncate()
                            .child(dir_label),
                    )
                    .child(
                        div()
                            .id("tools-files-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(saved_list),
                    )
                    .into_any_element()
            }
            ToolsTab::Commands => {
                if active_blocks.is_empty() {
                    div()
                        .py_10()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .child(icon("terminal", 24.0, rgb(TEXT_DIM)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child("No completed OSC 133 command blocks"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child("Enable shell integration (OSC 133) in your shell to browse commands, exit codes, and copy output. Shortcuts: Ctrl+Shift+Up/Down/L."),
                        )
                        .into_any_element()
                } else {
                    div()
                        .id("tools-cmd-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(active_blocks.into_iter().enumerate().map(|(idx, block)| {
                            let output = block.output.clone();
                            let code = block.exit_code;
                            let code_label = code
                                .map(|c| format!("exit {c}"))
                                .unwrap_or_else(|| "done".to_string());
                            let code_color = match code {
                                Some(0) => SUCCESS_TEXT,
                                Some(_) => ROSE_TEXT,
                                None => TEXT_DIM,
                            };
                            let preview = if block.preview.is_empty() {
                                format!("Command #{}", block.index)
                            } else {
                                block.preview
                            };
                            let has_output = !output.is_empty();

                            div()
                                .id(SharedString::from(format!("tools-cmd-{idx}")))
                                .px_2p5()
                                .py_2()
                                .rounded_md()
                                .bg(rgb(BG_PRIMARY))
                                .border_1()
                                .border_color(rgb(BORDER_GRAY_800))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .truncate()
                                                .child(preview),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_xs()
                                                .text_color(rgb(code_color))
                                                .child(code_label),
                                        ),
                                )
                                .when(has_output, |el| {
                                    let out_copy = output.clone();
                                    el.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_DIM))
                                                    .truncate()
                                                    .child(
                                                        output
                                                            .lines()
                                                            .next()
                                                            .unwrap_or("")
                                                            .to_string(),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "tools-cmd-copy-{idx}"
                                                    )))
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .bg(rgb(BG_TERTIARY))
                                                    .border_1()
                                                    .border_color(rgb(BORDER_GRAY_800))
                                                    .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .cursor_pointer()
                                                    .child(icon("copy", 10.0, rgb(TEXT_MUTED)))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(TEXT_SECONDARY))
                                                            .child("Copy"),
                                                    )
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            cx.write_to_clipboard(
                                                                ClipboardItem::new_string(
                                                                    out_copy.clone(),
                                                                ),
                                                            );
                                                            app_store(cx).update(cx, |s, cx| {
                                                                s.push_toast(
                                                                    ToastKind::Success,
                                                                    "Copied command output",
                                                                    cx,
                                                                );
                                                            });
                                                            cx.stop_propagation();
                                                        },
                                                    ),
                                            ),
                                    )
                                })
                        }))
                        .into_any_element()
                }
            }
        };

        let body = div()
            .p_3()
            .h_full()
            .flex()
            .flex_col()
            .gap_2p5()
            .track_focus(&self.focus_handle)
            .on_key_down(|ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key.as_str() == "escape" {
                    app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
                    cx.stop_propagation();
                }
            })
            .child(tab_bar)
            .child(content);

        Drawer::new("Terminal Tools", body)
            .position(DrawerPosition::Right)
            .width(px(400.0))
            .icon("video")
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
            })
            .into_any_element()
    }
}
