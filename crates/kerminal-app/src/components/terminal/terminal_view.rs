// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::runtime::TokioRuntime;
use crate::security::{detect_dangerous_command, CommandLineBuffer};
use crate::state::{app_store, PendingDangerousCommand, ToastKind};
use crate::terminal::element::{GridMetrics, TerminalElement};
use crate::terminal::input::keystroke_to_escape;
use crate::terminal::links::find_url_at_col;
use crate::terminal::mouse::{encode_mouse_event, MouseButtonKind, MouseEventKind};
use crate::terminal::session::TerminalSession;
use crate::workspace::workspace_store;
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::TermMode;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, ScrollDelta,
    ScrollWheelEvent, SharedString, Styled, UTF16Selection, Window,
};
use kerminal_core::models::terminal::{ResizeTerminalRequest, WriteTerminalRequest};
use kerminal_core::services::terminal::TerminalManager;
use parking_lot::Mutex;
use std::ops::Range;
use std::sync::Arc;

/// Standalone terminal pane component observing `AppStore` for live theme/font/zoom updates.
pub struct TerminalView {
    focus_handle: FocusHandle,
    terminal_id: String,
    panel_id: String,
    session: Arc<TerminalSession>,
    terminal_manager: Arc<TerminalManager>,
    tokio_rt: Arc<TokioRuntime>,
    marked_text: Option<String>,
    cursor_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    grid_metrics: Arc<Mutex<GridMetrics>>,
    is_selecting: bool,
    hovered_link: Option<(usize, usize, usize, String)>,
    line_buffer: CommandLineBuffer,
    write_tx: async_channel::Sender<(Vec<String>, String)>,
}

impl TerminalView {
    pub fn new(
        terminal_id: String,
        panel_id: String,
        session: Arc<TerminalSession>,
        terminal_manager: Arc<TerminalManager>,
        tokio_rt: Arc<TokioRuntime>,
        wakeup_rx: async_channel::Receiver<()>,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();

        // Observe AppStore for live theme/font/zoom changes
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        // Coalesced terminal redraw loop: render immediately on wakeup, pace bursts at ~120fps,
        // and always render any trailing wakeup that arrived during the pacing interval
        // (prevents dropped/delayed tail frames on Windows where timer resolution is ~15.6ms).
        cx.spawn(async move |this, cx| {
            while wakeup_rx.recv().await.is_ok() {
                loop {
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(8))
                        .await;
                    let mut had_pending = false;
                    while wakeup_rx.try_recv().is_ok() {
                        had_pending = true;
                    }
                    if !had_pending {
                        break;
                    }
                }
            }
        })
        .detach();

        // Single FIFO input writer task so rapid keystrokes never race or reorder across spawns
        let (write_tx, write_rx) = async_channel::unbounded::<(Vec<String>, String)>();
        let writer_manager = terminal_manager.clone();
        tokio_rt.spawn(async move {
            while let Ok((targets, data)) = write_rx.recv().await {
                for terminal_id in targets {
                    let _ = writer_manager
                        .write_to_terminal(WriteTerminalRequest {
                            terminal_id,
                            data: data.clone(),
                        })
                        .await;
                }
            }
        });

        Self {
            focus_handle,
            terminal_id,
            panel_id,
            session,
            terminal_manager,
            tokio_rt,
            marked_text: None,
            cursor_bounds: Arc::new(Mutex::new(None)),
            grid_metrics: Arc::new(Mutex::new(GridMetrics::default())),
            is_selecting: false,
            hovered_link: None,
            line_buffer: CommandLineBuffer::new(),
            write_tx,
        }
    }

    pub fn set_panel_id(&mut self, panel_id: String) {
        self.panel_id = panel_id;
    }

    fn write_to_pty(&self, data: String) {
        if data.is_empty() {
            return;
        }
        let _ = self.write_tx.try_send((vec![self.terminal_id.clone()], data));
    }

    fn write_to_targets(&self, targets: Vec<String>, data: String) {
        if data.is_empty() || targets.is_empty() {
            return;
        }
        let _ = self.write_tx.try_send((targets, data));
    }

    fn send_user_input(&mut self, data: String, cx: &mut Context<Self>) {
        if data.is_empty() {
            return;
        }
        let guard_enabled = app_store(cx)
            .read(cx)
            .settings
            .security_protection_enabled;
        let targets = workspace_store(cx)
            .read(cx)
            .resolve_broadcast_targets(&self.terminal_id);

        if guard_enabled {
            // Inspect multi-line input line by line so a benign first line cannot hide a
            // dangerous later one. Nothing containing a newline is flushed before confirmation.
            let mut safe_out = String::new();
            for seg in crate::security::dangerous_commands::split_lines_inclusive(&data) {
                if let Some(cmd) = self.line_buffer.push_input(seg) {
                    if let Some(pattern) = detect_dangerous_command(&cmd) {
                        safe_out.push_str(seg.trim_end_matches(['\r', '\n']));
                        if !safe_out.is_empty() {
                            self.write_to_targets(targets.clone(), safe_out);
                        }
                        self.line_buffer.clear();
                        let tid = self.terminal_id.clone();
                        app_store(cx).update(cx, |s, cx| {
                            s.trigger_dangerous_command(
                                PendingDangerousCommand {
                                    terminal_id: tid,
                                    command: cmd,
                                    pattern,
                                    affected_terminals: targets,
                                },
                                cx,
                            );
                        });
                        return;
                    }
                    self.line_buffer.clear();
                }
                safe_out.push_str(seg);
            }
            self.write_to_targets(targets, safe_out);
            return;
        } else {
            self.line_buffer.clear();
        }

        self.write_to_targets(targets, data);
    }

    fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let Some(text) = item.text() else {
            return;
        };
        if text.is_empty() {
            return;
        }

        self.session.scroll_to_bottom();
        let bracketed_paste = self.session.mode().contains(TermMode::BRACKETED_PASTE);
        if text.contains('\n') || text.contains('\r') {
            let targets = workspace_store(cx)
                .read(cx)
                .resolve_broadcast_targets(&self.terminal_id);
            app_store(cx).update(cx, |s, cx| {
                s.open_multiline_paste_modal(
                    crate::state::PendingMultilinePaste {
                        text,
                        bracketed_paste,
                        targets,
                    },
                    cx,
                );
            });
            return;
        }
        let payload = if bracketed_paste {
            format!("\x1b[200~{text}\x1b[201~")
        } else {
            text
        };
        self.send_user_input(payload, cx);
    }

    fn copy_selection_to_clipboard(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.session.selection_to_string() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Success, "Copied selection to clipboard", cx);
            });
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;

        if ks.modifiers.control && ks.modifiers.shift {
            match ks.key.as_str() {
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
                    if let Some(output) = self.session.last_command_output() {
                        cx.write_to_clipboard(ClipboardItem::new_string(output));
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "Copied last command output", cx);
                        });
                    } else {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Info, "No completed command output found", cx);
                        });
                    }
                    cx.stop_propagation();
                    return;
                }
                "z" | "Z" => {
                    workspace_store(cx).update(cx, |w, cx| w.toggle_zoom_active_panel(cx));
                    cx.stop_propagation();
                    return;
                }
                "r" | "R" => {
                    if self.session.is_recording() {
                        if let Some(path) = self.session.stop_recording() {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(
                                    ToastKind::Success,
                                    format!("Saved recording: {}", path.display()),
                                    cx,
                                );
                            });
                        }
                    } else {
                        let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
                        let path = dirs::data_dir()
                            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
                            .join("com.klpod221.kerminal")
                            .join("recordings")
                            .join(format!("kerminal-{ts}.cast"));
                        match self.session.start_recording(path.clone()) {
                            Ok(()) => {
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(
                                        ToastKind::Info,
                                        format!("Recording to {}", path.display()),
                                        cx,
                                    );
                                });
                            }
                            Err(e) => {
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(
                                        ToastKind::Error,
                                        format!("Failed to start recording: {e}"),
                                        cx,
                                    );
                                });
                            }
                        }
                    }
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "space" => {
                    let matches = self.session.quick_select_matches(26);
                    if matches.is_empty() {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Info, "No Quick Select items visible", cx);
                        });
                    } else {
                        app_store(cx).update(cx, |s, cx| {
                            s.open_quick_select_modal(matches, cx);
                        });
                    }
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

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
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
                    event.modifiers.shift,
                    event.modifiers.alt,
                    event.modifiers.control,
                    mode,
                ) {
                    self.write_to_pty(seq);
                    return;
                }
            }
        }

        match event.button {
            MouseButton::Left => {
                if event.modifiers.control {
                    if let Some((_, _, _, url)) = &self.hovered_link {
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
            _ => {}
        }
    }

    fn on_mouse_move(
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
                event.modifiers.shift,
                event.modifiers.alt,
                event.modifiers.control,
                mode,
            ) {
                self.write_to_pty(seq);
                return;
            }
        }

        let next_link = if event.modifiers.control {
            let line = self.session.line_text_at(row);
            find_url_at_col(&line, col).map(|u| (row, u.start_col, u.end_col, u.url))
        } else {
            None
        };

        if next_link != self.hovered_link {
            self.hovered_link = next_link;
            cx.notify();
        }
    }

    fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.is_selecting = false;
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
                event.modifiers.shift,
                event.modifiers.alt,
                event.modifiers.control,
                mode,
            ) {
                self.write_to_pty(seq);
            }
        }
    }

    fn on_scroll_wheel(
        &mut self,
        event: &ScrollWheelEvent,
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
                event.modifiers.shift,
                event.modifiers.alt,
                event.modifiers.control,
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

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_text = None;
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        if !new_text.is_empty() {
            self.session.scroll_to_bottom();
            self.session.clear_selection();
            self.send_user_input(new_text.to_string(), cx);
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

impl Render for TerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx).read(cx);
        let palette = store.settings.palette.clone();
        let font_family = SharedString::from(store.settings.font_family.clone());
        let font_size = px(store.settings.effective_font_size());

        let entity = cx.entity().clone();
        let manager = self.terminal_manager.clone();
        let tokio_rt = self.tokio_rt.clone();
        let tid = self.terminal_id.clone();

        let on_resize: Arc<dyn Fn(u16, u16)> = Arc::new(move |new_cols, new_rows| {
            let m = manager.clone();
            let id = tid.clone();
            tokio_rt.spawn(async move {
                let _ = m
                    .resize_terminal(ResizeTerminalRequest {
                        terminal_id: id,
                        cols: new_cols,
                        rows: new_rows,
                    })
                    .await;
            });
        });

        let preedit_badge = self
            .marked_text
            .as_ref()
            .map(|t| format!("IME: {t}"))
            .unwrap_or_default();

        let hovered_span = self
            .hovered_link
            .as_ref()
            .map(|(r, s, e, _)| (*r, *s, *e));

        let cursor_style = if hovered_span.is_some() {
            CursorStyle::PointingHand
        } else {
            CursorStyle::IBeam
        };

        let is_recording = self.session.is_recording();

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.background)
            .when(is_recording, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .right(px(12.0))
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .bg(gpui::rgba(0xef444433))
                        .border_1()
                        .border_color(gpui::rgba(0xef444488))
                        .text_xs()
                        .text_color(rgb(0xf87171))
                        .child("● REC"),
                )
            })
            .when(!preedit_badge.is_empty(), |el| {
                el.child(
                    div()
                        .px_2()
                        .py_0p5()
                        .bg(rgb(0x1e293b))
                        .text_xs()
                        .text_color(rgb(0x74c7ec))
                        .child(preedit_badge),
                )
            })
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .p_2()
                    .overflow_hidden()
                    .cursor(cursor_style)
                    .track_focus(&self.focus_handle)
                    .key_context("Terminal")
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_scroll_wheel(cx.listener(Self::on_scroll_wheel))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_mouse_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::on_mouse_up))
                    .child(TerminalElement::new(
                        self.session.clone(),
                        palette,
                        font_family,
                        font_size,
                        self.focus_handle.clone(),
                        entity,
                        on_resize,
                        self.cursor_bounds.clone(),
                        self.grid_metrics.clone(),
                        hovered_span,
                    )),
            )
    }
}
