// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::terminal::input::keystroke_to_escape;
use crate::terminal::mouse::{encode_mouse_event, MouseButtonKind, MouseEventKind, MouseModifiers};
use crate::workspace::workspace_store;
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::TermMode;
use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollDelta,
    ScrollEvent, UTF16Selection, Window,
};
use std::ops::Range;

use super::TerminalView;

impl TerminalView {
    pub(super) fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;

        if !self.quick_select_matches.is_empty() {
            let key = ks.key.as_str();
            if key == "escape" {
                self.quick_select_matches.clear();
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if key.len() == 1 {
                let ch = key.chars().next().unwrap_or_default();
                if let Some(m) = self
                    .quick_select_matches
                    .iter()
                    .find(|m| m.hint.eq_ignore_ascii_case(&ch))
                {
                    let text = m.text.clone();
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, format!("Copied: {text}"), cx);
                    });
                }
            }
            self.quick_select_matches.clear();
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if self.copy_mode.is_active() {
            self.handle_copy_mode_key(ks, cx);
            cx.stop_propagation();
            return;
        }

        if ks.modifiers.control && ks.modifiers.shift {
            match ks.key.as_str() {
                "x" | "X" => {
                    self.toggle_vi_copy_mode(cx);
                    cx.stop_propagation();
                    return;
                }
                "h" | "H" => {
                    self.toggle_keyword_highlighting(cx);
                    cx.stop_propagation();
                    return;
                }
                "v" | "V" => {
                    self.paste_from_clipboard(cx);
                    cx.stop_propagation();
                    return;
                }
                "c" | "C" => {
                    self.copy_selection_to_clipboard(cx);
                    cx.stop_propagation();
                    return;
                }
                "up" => {
                    self.session.jump_to_prev_prompt();
                    cx.stop_propagation();
                    return;
                }
                "down" => {
                    self.session.jump_to_next_prompt();
                    cx.stop_propagation();
                    return;
                }
                "l" | "L" => {
                    self.copy_last_command_output(cx);
                    cx.stop_propagation();
                    return;
                }
                "z" | "Z" => {
                    workspace_store(cx).update(cx, |w, cx| w.toggle_zoom_active_panel(cx));
                    cx.stop_propagation();
                    return;
                }
                "r" | "R" => {
                    self.toggle_recording(cx);
                    cx.stop_propagation();
                    return;
                }
                "space" => {
                    self.open_quick_select(cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        if ks.modifiers.shift {
            match ks.key.as_str() {
                "pageup" => {
                    let delta = (self.session.dimensions().1 as i32 / 2).max(1);
                    self.session.scroll_display(delta);
                    cx.stop_propagation();
                    return;
                }
                "pagedown" => {
                    let delta = (self.session.dimensions().1 as i32 / 2).max(1);
                    self.session.scroll_display(-delta);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        let mode = self.session.mode();
        if let Some(seq) = keystroke_to_escape(ks, mode) {
            self.session.scroll_to_bottom();
            self.session.clear_selection();
            self.send_user_input(seq, cx);
            cx.stop_propagation();
        }
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if !self.standalone {
            let pid = self.panel_id.clone();
            workspace_store(cx).update(cx, |w, cx| {
                w.set_active_panel(&pid, cx);
            });
            let tid = self.terminal_id.clone();
            app_store(cx).update(cx, |s, cx| {
                if s.active_terminal_id.as_deref() != Some(&tid) {
                    s.set_active_terminal_id(Some(tid), cx);
                }
            });
        }

        if !self.quick_select_matches.is_empty() && event.button == MouseButton::Left {
            self.quick_select_matches.clear();
            cx.notify();
        }

        let metrics = *self.grid_metrics.lock();
        let (row, col, side) = metrics.pixel_to_cell(event.position);
        let mode = self.session.mode();

        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            let btn = match event.button {
                MouseButton::Left => Some(MouseButtonKind::Left),
                MouseButton::Middle => Some(MouseButtonKind::Middle),
                MouseButton::Right => Some(MouseButtonKind::Right),
                _ => None,
            };
            if let Some(button) = btn {
                if let Some(seq) = encode_mouse_event(
                    button,
                    MouseEventKind::Press,
                    col + 1,
                    row + 1,
                    MouseModifiers {
                        shift: event.modifiers.shift,
                        alt: event.modifiers.alt,
                        ctrl: event.modifiers.control,
                    },
                    mode,
                ) {
                    self.write_to_pty(seq);
                    return;
                }
            }
        }

        match event.button {
            MouseButton::Left => {
                if event.modifiers.control || event.modifiers.platform {
                    if let Some((_, url)) = &self.hovered_link {
                        let _ = open::that(url);
                        return;
                    }
                }
                let sel_ty = match event.click_count {
                    2 => SelectionType::Semantic,
                    n if n >= 3 => SelectionType::Lines,
                    _ => SelectionType::Simple,
                };
                self.is_selecting = true;
                self.session.start_selection(row, col, side, sel_ty);
                cx.notify();
            }
            MouseButton::Middle => {
                self.paste_from_clipboard(cx);
            }
            MouseButton::Right => {
                if app_store(cx).read(cx).right_click_paste {
                    self.paste_from_clipboard(cx);
                    cx.stop_propagation();
                    return;
                }
                use crate::ui::{context_menu_store, ContextMenuItem};

                let has_selection = self.session.selection_to_string().is_some();
                let is_rec = self.session.is_recording();
                let hl_on = self.highlight_keywords;
                let vi_on = self.copy_mode.is_active();
                let e_copy = cx.entity().clone();
                let e_paste = cx.entity().clone();
                let e_qs = cx.entity().clone();
                let e_vi = cx.entity().clone();
                let e_last = cx.entity().clone();
                let e_hl = cx.entity().clone();
                let e_rec = cx.entity().clone();
                let store_rec = app_store(cx);

                let mut items = Vec::new();
                if let Some(url) = self
                    .hovered_link
                    .as_ref()
                    .map(|(_, u)| u.clone())
                    .or_else(|| self.session.find_wrapped_url_at(row, col).map(|(_, u)| u))
                {
                    let url_open = url.clone();
                    let url_copy = url;
                    items.push(
                        ContextMenuItem::new("term-open-link", "Open Link", move |_, _| {
                            let _ = open::that(&url_open);
                        })
                        .icon("external-link"),
                    );
                    items.push(
                        ContextMenuItem::new("term-copy-link", "Copy Link", move |_, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(url_copy.clone()));
                        })
                        .icon("copy"),
                    );
                }
                if has_selection {
                    let mut copy_item =
                        ContextMenuItem::new("term-copy", "Copy", move |_, cx| {
                            e_copy.update(cx, |v, cx| v.copy_selection_to_clipboard(cx));
                        })
                        .icon("copy")
                        .shortcut("Ctrl+Shift+C");
                    if !items.is_empty() {
                        copy_item = copy_item.divider_before();
                    }
                    items.push(copy_item);
                }
                let mut paste_item =
                    ContextMenuItem::new("term-paste", "Paste", move |_, cx| {
                        e_paste.update(cx, |v, cx| v.paste_from_clipboard(cx));
                    })
                    .icon("file-text")
                    .shortcut("Ctrl+Shift+V");
                if !has_selection && !items.is_empty() {
                    paste_item = paste_item.divider_before();
                }
                items.push(paste_item);
                items.push(
                    ContextMenuItem::new("term-qs", "Quick Select", move |_, cx| {
                        e_qs.update(cx, |v, cx| v.open_quick_select(cx));
                    })
                    .icon("search")
                    .shortcut("Ctrl+Shift+Space")
                    .divider_before(),
                );
                items.push(
                    ContextMenuItem::new(
                        "term-vi",
                        if vi_on {
                            "Exit Vi Copy Mode"
                        } else {
                            "Vi Copy Mode"
                        },
                        move |_, cx| {
                            e_vi.update(cx, |v, cx| v.toggle_vi_copy_mode(cx));
                        },
                    )
                    .icon("terminal")
                    .shortcut("Ctrl+Shift+X"),
                );
                items.push(
                    ContextMenuItem::new("term-last-out", "Copy Last Output", move |_, cx| {
                        e_last.update(cx, |v, cx| v.copy_last_command_output(cx));
                    })
                    .icon("copy")
                    .shortcut("Ctrl+Shift+L"),
                );
                items.push(
                    ContextMenuItem::new(
                        "term-hl",
                        "Keyword Highlighting",
                        move |_, cx| {
                            e_hl.update(cx, |v, cx| v.toggle_keyword_highlighting(cx));
                        },
                    )
                    .icon(if hl_on { "check" } else { "circle" })
                    .shortcut("Ctrl+Shift+H"),
                );
                let e_rec_log = e_rec.clone();
                let e_export = e_rec.clone();
                if is_rec {
                    items.push(
                        ContextMenuItem::new("term-rec-stop", "Stop Recording", move |_, cx| {
                            e_rec.update(cx, |v, cx| v.toggle_recording(cx));
                        })
                        .icon("square")
                        .shortcut("Ctrl+Shift+R")
                        .danger(true)
                        .divider_before(),
                    );
                } else {
                    items.push(
                        ContextMenuItem::new(
                            "term-rec-cast",
                            "Record Terminal (.cast)",
                            move |_, cx| {
                                e_rec.update(cx, |v, cx| v.toggle_recording(cx));
                            },
                        )
                        .icon("video")
                        .shortcut("Ctrl+Shift+R")
                        .divider_before(),
                    );
                    items.push(
                        ContextMenuItem::new(
                            "term-rec-log",
                            "Record Plain Text (.log)",
                            move |_, cx| {
                                let label = workspace_store(cx)
                                    .read(cx)
                                    .tab_title_by_backend(&e_rec_log.read(cx).terminal_id);
                                e_rec_log.update(cx, |v, cx| {
                                    v.toggle_recording_with_format(
                                        label.as_deref(),
                                        crate::terminal::asciicast::RecordingFormat::PlainText,
                                        cx,
                                    );
                                });
                            },
                        )
                        .icon("file-text"),
                    );
                }
                items.push(
                    ContextMenuItem::new(
                        "term-export-log",
                        "Export Scrollback (.log)",
                        move |_, cx| {
                            let label = workspace_store(cx)
                                .read(cx)
                                .tab_title_by_backend(&e_export.read(cx).terminal_id);
                            e_export.update(cx, |v, cx| {
                                let _ = v.export_scrollback_to_file(label.as_deref(), cx);
                            });
                        },
                    )
                    .icon("download"),
                );
                items.push(
                    ContextMenuItem::new("term-rec-list", "Terminal Tools...", move |_, cx| {
                        store_rec.update(cx, |s, cx| {
                            s.open_drawer(crate::state::ActiveDrawer::TerminalTools, cx);
                        });
                    })
                    .icon("folder-open"),
                );

                context_menu_store(cx).update(cx, |menu, cx| {
                    menu.show(event.position, items, cx);
                });
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let metrics = *self.grid_metrics.lock();
        let (row, col, side) = metrics.pixel_to_cell(event.position);

        if self.is_selecting {
            if event.position.y < metrics.bounds.origin.y {
                self.session.scroll_display(1);
            } else if event.position.y > metrics.bounds.bottom() {
                self.session.scroll_display(-1);
            }
            self.session.update_selection(row, col, side);
            cx.notify();
            return;
        }

        let mode = self.session.mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            let kind = if event.pressed_button.is_some() {
                MouseEventKind::Drag
            } else {
                MouseEventKind::Motion
            };
            let btn = match event.pressed_button {
                Some(MouseButton::Middle) => MouseButtonKind::Middle,
                Some(MouseButton::Right) => MouseButtonKind::Right,
                Some(MouseButton::Left) => MouseButtonKind::Left,
                _ => MouseButtonKind::Release,
            };
            if let Some(seq) = encode_mouse_event(
                btn,
                kind,
                col + 1,
                row + 1,
                MouseModifiers {
                    shift: event.modifiers.shift,
                    alt: event.modifiers.alt,
                    ctrl: event.modifiers.control,
                },
                mode,
            ) {
                self.write_to_pty(seq);
                return;
            }
        }

        let next_link = if event.modifiers.control || event.modifiers.platform {
            self.session.find_wrapped_url_at(row, col)
        } else {
            None
        };

        if next_link != self.hovered_link {
            self.hovered_link = next_link;
            cx.notify();
        }
    }

    pub(super) fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.is_selecting = false;
            if event.button == MouseButton::Left
                && app_store(cx).read(cx).copy_on_select
            {
                let metrics = *self.grid_metrics.lock();
                let (row, col, side) = metrics.pixel_to_cell(event.position);
                self.session.update_selection(row, col, side);
                if let Some(text) = self.session.selection_to_string() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
        }
        let mode = self.session.mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            let metrics = *self.grid_metrics.lock();
            let (row, col, _) = metrics.pixel_to_cell(event.position);
            let btn = match event.button {
                MouseButton::Left => MouseButtonKind::Left,
                MouseButton::Middle => MouseButtonKind::Middle,
                MouseButton::Right => MouseButtonKind::Right,
                _ => MouseButtonKind::Release,
            };
            if let Some(seq) = encode_mouse_event(
                btn,
                MouseEventKind::Release,
                col + 1,
                row + 1,
                MouseModifiers {
                    shift: event.modifiers.shift,
                    alt: event.modifiers.alt,
                    ctrl: event.modifiers.control,
                },
                mode,
            ) {
                self.write_to_pty(seq);
            }
        }
    }

    pub(super) fn on_scroll_wheel(
        &mut self,
        event: &ScrollEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        let lines = match event.delta {
            ScrollDelta::Lines(point) => point.y.round() as i32,
            ScrollDelta::Pixels(point) => (f32::from(point.y) / 18.0).round() as i32,
        };
        if lines == 0 {
            return;
        }

        let mode = self.session.mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            let metrics = *self.grid_metrics.lock();
            let (row, col, _) = metrics.pixel_to_cell(event.position);
            let btn = if lines > 0 {
                MouseButtonKind::WheelUp
            } else {
                MouseButtonKind::WheelDown
            };
            if let Some(seq) = encode_mouse_event(
                btn,
                MouseEventKind::Press,
                col + 1,
                row + 1,
                MouseModifiers {
                    shift: event.modifiers.shift,
                    alt: event.modifiers.alt,
                    ctrl: event.modifiers.control,
                },
                mode,
            ) {
                self.write_to_pty(seq);
                return;
            }
        }

        self.session.scroll_display(lines * 3);
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        self.marked_text.clone()
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        None
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_text.as_ref().map(|t| 0..t.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_text.take().is_some() {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_marked = self.marked_text.take().is_some();
        if !new_text.is_empty() {
            self.session.scroll_to_bottom();
            self.session.clear_selection();
            self.send_user_input(new_text.to_string(), cx);
        } else if had_marked {
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = if new_text.is_empty() {
            None
        } else {
            Some(new_text.to_string())
        };
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        *self.cursor_bounds.lock()
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

