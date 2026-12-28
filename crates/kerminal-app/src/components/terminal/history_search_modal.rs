// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::Theme;
use crate::ui::{icon, Badge, Button, Modal, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable,
    FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::history::{CommandHistoryEntry, SearchHistoryRequest};
use kerminal_core::models::terminal::WriteTerminalRequest;
use std::time::Duration;

/// Modal for searching shell command history (`Ctrl+H`) with 300ms debounce,
/// click-to-execute, copy, and `.txt`/`.json` export.
pub struct HistorySearchModal {
    search_input: Entity<TextInput>,
    results: Vec<CommandHistoryEntry>,
    total_count: usize,
    selected_idx: usize,
    loading: bool,
    error: Option<String>,
    search_gen: u64,
}

impl HistorySearchModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let view_weak = cx.weak_entity();
        let search_input = cx.new(|cx| {
            TextInput::new("Search shell history...", cx)
                .with_left_icon("search")
                .with_on_event(move |action, _window, cx| {
                    let _ = view_weak.update(cx, |this, cx| match action {
                        TextInputAction::Changed => this.schedule_search(false, cx),
                        TextInputAction::ArrowUp => {
                            if this.selected_idx > 0 {
                                this.selected_idx -= 1;
                                cx.notify();
                            }
                        }
                        TextInputAction::ArrowDown => {
                            if this.selected_idx + 1 < this.results.len() {
                                this.selected_idx += 1;
                                cx.notify();
                            }
                        }
                        TextInputAction::Submit(_) => {
                            if let Some(entry) = this.results.get(this.selected_idx).cloned() {
                                this.execute_command(entry.command, cx);
                            }
                        }
                        TextInputAction::Escape => {
                            app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                        }
                    });
                })
        });

        let mut modal = Self {
            search_input,
            results: Vec::new(),
            total_count: 0,
            selected_idx: 0,
            loading: true,
            error: None,
            search_gen: 0,
        };
        modal.schedule_search(true, cx);
        modal
    }

    fn schedule_search(&mut self, immediate: bool, cx: &mut Context<Self>) {
        self.search_gen = self.search_gen.wrapping_add(1);
        let current_gen = self.search_gen;
        let query = self.search_input.read(cx).value().to_string();

        let store = app_store(cx).read(cx);
        let Some(terminal_id) = store.active_terminal_id.clone() else {
            self.loading = false;
            self.error = Some("No active terminal selected".to_string());
            cx.notify();
            return;
        };
        let app_state = store.app_state.clone();
        let tokio_rt = store.tokio_rt.clone();

        self.loading = true;
        self.error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            if !immediate {
                cx.background_executor().timer(Duration::from_millis(300)).await;
            }
            let known_hosts = get_default_known_hosts_path();
            let req = SearchHistoryRequest {
                terminal_id,
                query,
                limit: Some(150),
            };

            let res = tokio_rt
                .spawn(async move {
                    app_state
                        .history_manager
                        .search_history(req, known_hosts)
                        .await
                })
                .await;

            let _ = this.update(cx, |modal, cx| {
                if modal.search_gen != current_gen {
                    return;
                }
                modal.loading = false;
                match res {
                    Ok(Ok(resp)) => {
                        modal.total_count = resp.total_count;
                        modal.results = resp.entries;
                        modal.selected_idx = 0;
                        modal.error = None;
                    }
                    Ok(Err(e)) => {
                        modal.error = Some(e.to_string());
                    }
                    Err(e) => {
                        modal.error = Some(format!("Task error: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn execute_command(&self, command: String, cx: &mut Context<Self>) {
        let store = app_store(cx);
        let (terminal_id, manager, tokio_rt) = {
            let s = store.read(cx);
            (
                s.active_terminal_id.clone(),
                s.app_state.terminal_manager.clone(),
                s.tokio_rt.clone(),
            )
        };

        if let Some(tid) = terminal_id {
            let guard_enabled = store.read(cx).settings.security_protection_enabled;
            let dangerous = guard_enabled
                && crate::security::split_lines_inclusive(&command)
                    .any(|l| crate::security::detect_dangerous_command(l).is_some());
            // Dangerous commands are only inserted at the prompt (never auto-executed).
            let payload = if dangerous {
                command.trim_end_matches(['\r', '\n']).replace(['\r', '\n'], " ")
            } else {
                format!("{command}\n")
            };
            tokio_rt.spawn(async move {
                let _ = manager
                    .write_to_terminal(WriteTerminalRequest {
                        terminal_id: tid,
                        data: payload,
                    })
                    .await;
            });
            if dangerous {
                store.update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Warning,
                        "Dangerous command inserted but not executed. Review and press Enter.",
                        cx,
                    );
                });
            }
            store.update(cx, |s, cx| s.close_modal(cx));
        }
    }

    fn export_history(&self, as_json: bool, cx: &mut Context<Self>) {
        let ext = if as_json { "json" } else { "txt" };
        let count = self.results.len();
        let content = if as_json {
            serde_json::to_string_pretty(&self.results).unwrap_or_else(|_| "[]".to_string())
        } else {
            self.results
                .iter()
                .map(|e| e.command.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };

        let (store, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (app_store(cx), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                tokio::task::spawn_blocking(move || {
                    let path = rfd::FileDialog::new()
                        .set_file_name(format!("kerminal-history.{ext}"))
                        .add_filter(ext.to_uppercase(), &[ext])
                        .save_file()?;
                    Some((
                        path.clone(),
                        std::fs::write(&path, content).map_err(|e| e.to_string()),
                    ))
                })
                .await
                .ok()
                .flatten()
            },
            move |_this, maybe, cx| {
                let Some((path, res)) = maybe else {
                    return;
                };
                match res {
                    Ok(_) => store.update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Success,
                            format!("Exported {count} commands to {}", path.display()),
                            cx,
                        );
                    }),
                    Err(err) => store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Export failed: {err}"), cx);
                    }),
                }
            },
        );
    }
}

impl Focusable for HistorySearchModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search_input.read(cx).focus_handle(cx)
    }
}

impl Render for HistorySearchModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let mut list = div()
            .id("history-results-scroll")
            .max_h(px(360.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();

        if self.loading && self.results.is_empty() {
            list = list.child(
                div()
                    .py_8()
                    .text_center()
                    .text_xs()
                    .text_color(c.text_muted)
                    .child("Loading shell history..."),
            );
        } else if let Some(err) = &self.error {
            list = list.child(
                div()
                    .py_6()
                    .text_center()
                    .text_xs()
                    .text_color(gpui::rgb(0xf87171))
                    .child(err.clone()),
            );
        } else if self.results.is_empty() {
            list = list.child(
                div()
                    .py_8()
                    .text_center()
                    .text_xs()
                    .text_color(c.text_muted)
                    .child("No matching commands found."),
            );
        } else {
            for (idx, entry) in self.results.iter().enumerate() {
                let is_selected = idx == self.selected_idx;
                let cmd_exec = entry.command.clone();
                let cmd_copy = entry.command.clone();
                let ts_label = entry
                    .timestamp
                    .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_default();

                list = list.child(
                    div()
                        .id(("history-item", idx))
                        .px_3()
                        .py_2()
                        .rounded_lg()
                        .border_1()
                        .border_color(if is_selected {
                            c.accent_border
                        } else {
                            c.border_subtle
                        })
                        .bg(if is_selected {
                            c.accent_bg
                        } else {
                            c.bg_tertiary
                        })
                        .hover(|s| s.bg(c.border_subtle))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.execute_command(cmd_exec.clone(), cx);
                            }),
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
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c.text_primary)
                                        .truncate()
                                        .child(entry.command.clone()),
                                )
                                .when(!ts_label.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_dim)
                                            .child(ts_label),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .id(("history-copy", idx))
                                .p_1p5()
                                .rounded_md()
                                .hover(|s| s.bg(c.border_subtle))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        cmd_copy.clone(),
                                    ));
                                    app_store(cx).update(cx, |s, cx| {
                                        s.push_toast(
                                            ToastKind::Success,
                                            "Command copied to clipboard",
                                            cx,
                                        );
                                    });
                                    cx.stop_propagation();
                                })
                                .child(icon("copy", 13.0, c.text_muted)),
                        ),
                );
            }
        }

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.search_input.clone())
            .child(list);

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Badge::new(format!("{} matches", self.total_count))),
            )
            .child({
                let entity_txt = cx.entity().clone();
                let entity_json = cx.entity().clone();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("history-export-txt", "Export .txt")
                            .on_click(move |_, cx| {
                                entity_txt.update(cx, |this, cx| this.export_history(false, cx));
                            }),
                    )
                    .child(
                        Button::new("history-export-json", "Export .json")
                            .on_click(move |_, cx| {
                                entity_json.update(cx, |this, cx| this.export_history(true, cx));
                            }),
                    )
            });

        Modal::new("Command History Search", px(640.0), px(580.0), body)
            .icon("history")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
            .into_any_element()
    }
}
