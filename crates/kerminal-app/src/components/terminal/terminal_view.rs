// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::runtime::TokioRuntime;
use crate::security::{detect_dangerous_command, CommandLineBuffer};
use crate::state::{app_store, PendingDangerousCommand, ToastKind};
use crate::terminal::copy_mode::CopyModeState;
use crate::terminal::element::{GridMetrics, TerminalElement};
use crate::terminal::input::keystroke_to_escape;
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

fn sanitize_filename_part(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    let truncated: String = trimmed.chars().take(32).collect();
    let final_slug = truncated.trim_end_matches('-');
    if final_slug.is_empty() {
        "terminal".to_string()
    } else {
        final_slug.to_string()
    }
}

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
    hovered_link: Option<(Vec<(usize, usize, usize)>, String)>,
    line_buffer: CommandLineBuffer,
    write_tx: async_channel::Sender<(Vec<String>, String)>,
    copy_mode: CopyModeState,
    highlight_keywords: bool,
    recording_started_at: Option<std::time::Instant>,
    quick_select_matches: Vec<crate::terminal::quick_select::QuickSelectMatch>,
    standalone: bool,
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
            copy_mode: CopyModeState::new(),
            highlight_keywords: true,
            recording_started_at: None,
            quick_select_matches: Vec::new(),
            standalone: false,
        }
    }

    pub fn with_standalone(mut self, standalone: bool) -> Self {
        self.standalone = standalone;
        self
    }

    pub fn selected_text(&self) -> Option<String> {
        self.session.selection_to_string()
    }

    pub fn last_command_output(&self) -> Option<String> {
        self.session.last_command_output()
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

    fn handle_copy_mode_key(&mut self, ks: &gpui::Keystroke, cx: &mut Context<Self>) {
        let (cols, rows) = self.session.dimensions();
        let rows = rows as usize;
        let cols = cols as usize;
        let key = ks.key.as_str();

        if ks.modifiers.control {
            match key {
                "u" | "U" => self.copy_mode.move_up((rows / 2).max(1)),
                "d" | "D" => self.copy_mode.move_down((rows / 2).max(1), rows),
                _ => {}
            }
            cx.notify();
            return;
        }

        match key {
            "escape" | "q" => self.copy_mode.exit(),
            "h" | "left" => self.copy_mode.move_left(),
            "l" | "right" => self.copy_mode.move_right(cols),
            "k" | "up" => self.copy_mode.move_up(1),
            "j" | "down" => self.copy_mode.move_down(1, rows),
            "0" | "home" => self.copy_mode.move_line_start(),
            "$" | "end" => self.copy_mode.move_line_end(cols),
            "g" => {
                if ks.modifiers.shift {
                    self.copy_mode.move_bottom(rows);
                } else {
                    self.copy_mode.move_top();
                }
            }
            "G" => self.copy_mode.move_bottom(rows),
            "w" | "W" => {
                let line = self.session.line_text_at(self.copy_mode.row);
                self.copy_mode.move_word_forward(&line, cols);
            }
            "b" | "B" => {
                let line = self.session.line_text_at(self.copy_mode.row);
                self.copy_mode.move_word_backward(&line);
            }
            "v" => {
                if ks.modifiers.shift {
                    self.copy_mode.toggle_line_visual();
                } else {
                    self.copy_mode.toggle_visual();
                }
            }
            "V" => self.copy_mode.toggle_line_visual(),
            "y" | "Y" | "enter" => {
                let lines: Vec<String> = (0..rows).map(|r| self.session.line_text_at(r)).collect();
                let yanked = self.copy_mode.extract_yank(&lines, cols);
                self.copy_mode.exit();
                if !yanked.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(yanked));
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Yanked to clipboard", cx);
                    });
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn is_recording(&self) -> bool {
        self.session.is_recording()
    }

    pub fn recording_format(&self) -> Option<crate::terminal::asciicast::RecordingFormat> {
        self.session.recording_format()
    }

    pub fn recording_elapsed_secs(&self) -> Option<u64> {
        self.recording_started_at.map(|t| t.elapsed().as_secs())
    }

    pub fn completed_command_blocks(
        &self,
        limit: usize,
    ) -> Vec<crate::terminal::session::CommandBlockSummary> {
        self.session.completed_command_blocks(limit)
    }

    pub fn export_scrollback_to_file(
        &self,
        label: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Option<std::path::PathBuf> {
        let display_label = label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("terminal");
        let slug = sanitize_filename_part(display_label);
        let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        let filename = format!("{slug}-export-{ts}.log");
        let dir = crate::components::terminal::recordings_dir();
        let path = dir.join(&filename);
        let text = self.session.export_scrollback_text();
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Error,
                    format!("Failed to export scrollback: {e}"),
                    cx,
                );
            });
            return None;
        }
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(
                ToastKind::Success,
                format!("Exported scrollback: {filename}"),
                cx,
            );
        });
        Some(path)
    }

    pub fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let label = workspace_store(cx)
            .read(cx)
            .tab_title_by_backend(&self.terminal_id);
        self.toggle_recording_with_label(label.as_deref(), cx);
    }

    pub fn toggle_recording_with_label(&mut self, label: Option<&str>, cx: &mut Context<Self>) {
        self.toggle_recording_with_format(
            label,
            crate::terminal::asciicast::RecordingFormat::Asciicast,
            cx,
        );
    }

    pub fn toggle_recording_with_format(
        &mut self,
        label: Option<&str>,
        format: crate::terminal::asciicast::RecordingFormat,
        cx: &mut Context<Self>,
    ) {
        let display_label = label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("terminal");

        if self.session.is_recording() {
            self.recording_started_at = None;
            if let Some(path) = self.session.stop_recording() {
                let filename = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.display().to_string());
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Success,
                        format!("Saved recording: {filename}"),
                        cx,
                    );
                });
            }
        } else {
            let slug = sanitize_filename_part(display_label);
            let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
            let ext = format.extension();
            let filename = format!("{slug}-{ts}.{ext}");
            let path = crate::components::terminal::recordings_dir().join(&filename);
            match self.session.start_recording_with_format(path, format) {
                Ok(()) => {
                    self.recording_started_at = Some(std::time::Instant::now());
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Info,
                            format!("Recording '{display_label}' → {filename}"),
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
        workspace_store(cx).update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    pub fn toggle_vi_copy_mode(&mut self, cx: &mut Context<Self>) {
        if self.copy_mode.is_active() {
            self.copy_mode.exit();
        } else {
            let (cols, rows) = self.session.dimensions();
            let cur_row = rows.saturating_sub(1) as usize;
            self.copy_mode
                .enter(cur_row, 0, rows as usize, cols as usize);
        }
        cx.notify();
    }

    pub fn toggle_keyword_highlighting(&mut self, cx: &mut Context<Self>) {
        self.highlight_keywords = !self.highlight_keywords;
        let enabled = self.highlight_keywords;
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(
                ToastKind::Info,
                if enabled {
                    "Keyword highlighting enabled"
                } else {
                    "Keyword highlighting disabled"
                },
                cx,
            );
        });
        cx.notify();
    }

    pub fn open_quick_select(&mut self, cx: &mut Context<Self>) {
        let matches = self.session.quick_select_located_matches(26);
        if matches.is_empty() {
            self.quick_select_matches.clear();
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Info, "No Quick Select items visible", cx);
            });
        } else {
            self.quick_select_matches = matches;
        }
        cx.notify();
    }

    pub fn copy_last_command_output(&mut self, cx: &mut Context<Self>) {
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
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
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

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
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
                if has_selection {
                    items.push(
                        ContextMenuItem::new("term-copy", "Copy", move |_, cx| {
                            e_copy.update(cx, |v, cx| v.copy_selection_to_clipboard(cx));
                        })
                        .icon("copy")
                        .shortcut("Ctrl+Shift+C"),
                    );
                }
                items.push(
                    ContextMenuItem::new("term-paste", "Paste", move |_, cx| {
                        e_paste.update(cx, |v, cx| v.paste_from_clipboard(cx));
                    })
                    .icon("file-text")
                    .shortcut("Ctrl+Shift+V"),
                );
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
            self.session.find_wrapped_url_at(row, col)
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

        let hovered_span = self
            .hovered_link
            .as_ref()
            .map(|(spans, _)| spans.clone())
            .unwrap_or_default();

        let cursor_style = if !hovered_span.is_empty() {
            CursorStyle::PointingHand
        } else {
            CursorStyle::IBeam
        };

        let is_recording = self.session.is_recording();
        let vi_active = self.copy_mode.is_active();
        let vi_mode_label = self.copy_mode.mode_label();
        let vi_cursor = self.copy_mode.cursor();
        let vi_cols = self.session.dimensions().0 as usize;
        let vi_selection = self.copy_mode.selection_bounds(vi_cols);
        let highlight_keywords = self.highlight_keywords;
        let qs_matches = self.quick_select_matches.clone();
        let qs_active = !qs_matches.is_empty();
        let metrics = *self.grid_metrics.lock();

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.background)
            .when(qs_active, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .right(if is_recording { px(118.0) } else { px(12.0) })
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(gpui::rgba(crate::theme::ui_tokens::BLUE_500_20))
                        .border_1()
                        .border_color(gpui::rgba(crate::theme::ui_tokens::BLUE_500_40))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .text_color(rgb(crate::theme::ui_tokens::ACCENT_BLUE))
                                .child("QUICK SELECT"),
                        )
                        .child(
                            div()
                                .text_color(rgb(crate::theme::ui_tokens::TEXT_MUTED))
                                .child("A–Z · click · Esc"),
                        ),
                )
            })
            .when(vi_active, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .right(if is_recording { px(118.0) } else { px(12.0) })
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(gpui::rgba(0xf59e0b33))
                        .border_1()
                        .border_color(gpui::rgba(0xf59e0b88))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(div().text_color(rgb(0xfbbf24)).child(vi_mode_label))
                        .child(
                            div()
                                .text_color(rgb(crate::theme::ui_tokens::TEXT_MUTED))
                                .child("hjkl · w/b · v/V · y · Esc"),
                        ),
                )
            })
            .when(is_recording, |el| {
                el.child(
                    div()
                        .id("terminal-rec-pill")
                        .absolute()
                        .top(px(8.0))
                        .right(px(12.0))
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(gpui::rgba(crate::theme::ui_tokens::DANGER_BG))
                        .border_1()
                        .border_color(gpui::rgba(crate::theme::ui_tokens::DANGER_BORDER))
                        .hover(|s| s.bg(gpui::rgba(crate::theme::ui_tokens::DANGER_BG_HOVER)))
                        .text_xs()
                        .text_color(rgb(crate::theme::ui_tokens::ROSE_TEXT))
                        .child("● REC  •  Stop")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.toggle_recording(cx);
                                cx.stop_propagation();
                            }),
                        ),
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
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .child(
                                TerminalElement::new(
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
                                )
                                .with_vi_overlay(vi_cursor, vi_selection)
                                .with_keyword_highlighting(highlight_keywords)
                                .with_ime_preedit(self.marked_text.clone()),
                            )
                            .when(qs_active, |el| {
                                el.children(qs_matches.into_iter().enumerate().map(
                                    |(idx, m)| {
                                        let left = metrics.cell_width * (m.start_col as f32);
                                        let top = metrics.line_height * (m.row as f32);
                                        let text = m.text.clone();
                                        let hint = m.hint.to_string();
                                        div()
                                            .id(SharedString::from(format!("qs-hint-{idx}")))
                                            .absolute()
                                            .left(left)
                                            .top(top)
                                            .px_1()
                                            .rounded_sm()
                                            .bg(rgb(crate::theme::ui_tokens::AMBER_TEXT))
                                            .border_1()
                                            .border_color(rgb(crate::theme::ui_tokens::BG_PRIMARY))
                                            .text_xs()
                                            .text_color(rgb(crate::theme::ui_tokens::BG_PRIMARY))
                                            .cursor_pointer()
                                            .shadow_md()
                                            .child(hint)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(text.clone()),
                                                    );
                                                    app_store(cx).update(cx, |s, cx| {
                                                        s.push_toast(
                                                            ToastKind::Success,
                                                            format!("Copied: {text}"),
                                                            cx,
                                                        );
                                                    });
                                                    this.quick_select_matches.clear();
                                                    cx.notify();
                                                    cx.stop_propagation();
                                                }),
                                            )
                                    },
                                ))
                            }),
                    ),
            )
    }
}
