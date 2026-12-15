// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::runtime::TokioRuntime;
use crate::security::{detect_dangerous_command, CommandLineBuffer};
use crate::state::{app_store, PendingDangerousCommand, ToastKind};
use crate::terminal::copy_mode::CopyModeState;
use crate::terminal::element::GridMetrics;
use crate::terminal::session::TerminalSession;
use crate::workspace::workspace_store;
use alacritty_terminal::term::TermMode;
use gpui::prelude::FluentBuilder;
use gpui::{
    Bounds, ClipboardItem, Context, FocusHandle, Focusable, Pixels,
};
use kerminal_core::models::terminal::WriteTerminalRequest;
use kerminal_core::services::terminal::TerminalManager;
use parking_lot::Mutex;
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
    pub(super) focus_handle: FocusHandle,
    pub(super) terminal_id: String,
    pub(super) panel_id: String,
    pub(super) session: Arc<TerminalSession>,
    pub(super) terminal_manager: Arc<TerminalManager>,
    pub(super) tokio_rt: Arc<TokioRuntime>,
    pub(super) marked_text: Option<String>,
    pub(super) cursor_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    pub(super) grid_metrics: Arc<Mutex<GridMetrics>>,
    pub(super) is_selecting: bool,
    pub(super) hovered_link: Option<(Vec<(usize, usize, usize)>, String)>,
    pub(super) line_buffer: CommandLineBuffer,
    pub(super) write_tx: async_channel::Sender<(Vec<String>, String)>,
    pub(super) copy_mode: CopyModeState,
    pub(super) highlight_keywords: bool,
    pub(super) recording_started_at: Option<std::time::Instant>,
    pub(super) quick_select_matches: Vec<crate::terminal::quick_select::QuickSelectMatch>,
    pub(super) standalone: bool,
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

    pub(super) fn write_to_pty(&self, data: String) {
        if data.is_empty() {
            return;
        }
        let _ = self.write_tx.try_send((vec![self.terminal_id.clone()], data));
    }

    pub(super) fn write_to_targets(&self, targets: Vec<String>, data: String) {
        if data.is_empty() || targets.is_empty() {
            return;
        }
        let _ = self.write_tx.try_send((targets, data));
    }

    pub(super) fn send_user_input(&mut self, data: String, cx: &mut Context<Self>) {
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

    pub(super) fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn copy_selection_to_clipboard(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.session.selection_to_string() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Success, "Copied selection to clipboard", cx);
            });
        }
    }

    pub(super) fn handle_copy_mode_key(&mut self, ks: &gpui::Keystroke, cx: &mut Context<Self>) {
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

}

mod input;
mod render;
