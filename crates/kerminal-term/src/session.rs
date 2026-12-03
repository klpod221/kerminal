// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{viewport_to_point, Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Arc;

/// Callback invoked when `alacritty_terminal` generates a response (e.g. DA1/DSR/CPR)
/// that must be written back to the PTY/SSH stream.
pub type PtyWriteCallback = Arc<dyn Fn(String) + Send + Sync>;

/// Terminal grid dimensions passed to `alacritty_terminal::Term`.
#[derive(Debug, Clone, Copy)]
pub struct TermSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

/// Bridges `alacritty_terminal` events (`PtyWrite`, `Wakeup`) to Kerminal's PTY writer and GPUI redraw loop.
#[derive(Clone)]
pub struct EventProxy {
    wakeup_tx: async_channel::Sender<()>,
    pty_write_cb: PtyWriteCallback,
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::PtyWrite(text) => (self.pty_write_cb)(text),
            Event::Wakeup => {
                let _ = self.wakeup_tx.try_send(());
            }
            _ => {}
        }
    }
}

/// Owns the `alacritty_terminal::Term` state machine and `vte::ansi::Processor` for one terminal session.
pub struct TerminalSession {
    term: Arc<FairMutex<Term<EventProxy>>>,
    processor: Mutex<Processor>,
    wakeup_tx: async_channel::Sender<()>,
    cols: AtomicU16,
    rows: AtomicU16,
}

impl TerminalSession {
    /// Creates a new `TerminalSession` with initial grid dimensions `cols x rows`.
    pub fn new(
        cols: u16,
        rows: u16,
        wakeup_tx: async_channel::Sender<()>,
        pty_write_cb: PtyWriteCallback,
    ) -> Arc<Self> {
        let proxy = EventProxy {
            wakeup_tx: wakeup_tx.clone(),
            pty_write_cb,
        };
        let size = TermSize {
            cols: cols.max(2) as usize,
            rows: rows.max(1) as usize,
        };
        let config = Config {
            scrolling_history: 10_000,
            ..Config::default()
        };
        let term = Term::new(config, &size, proxy);

        Arc::new(Self {
            term: Arc::new(FairMutex::new(term)),
            processor: Mutex::new(Processor::new()),
            wakeup_tx,
            cols: AtomicU16::new(cols.max(2)),
            rows: AtomicU16::new(rows.max(1)),
        })
    }

    /// Parses incoming PTY/SSH bytes on the caller thread and triggers a coalesced UI wakeup.
    pub fn advance_bytes(&self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let mut processor = self.processor.lock();
        let mut term = self.term.lock();
        processor.advance(&mut *term, data);
        drop(term);
        drop(processor);
        let _ = self.wakeup_tx.try_send(());
    }

    /// Resizes the terminal grid if `cols` or `rows` changed. Returns `true` when resized.
    pub fn resize(&self, cols: u16, rows: u16) -> bool {
        let cols = cols.max(2);
        let rows = rows.max(1);
        let prev_cols = self.cols.load(Ordering::Relaxed);
        let prev_rows = self.rows.load(Ordering::Relaxed);
        if prev_cols == cols && prev_rows == rows {
            return false;
        }

        self.cols.store(cols, Ordering::Relaxed);
        self.rows.store(rows, Ordering::Relaxed);

        let mut term = self.term.lock();
        term.resize(TermSize {
            cols: cols as usize,
            rows: rows as usize,
        });
        true
    }

    /// Scrolls the terminal viewport by `delta` lines (positive = up into history, negative = down).
    pub fn scroll_display(&self, delta: i32) {
        if delta == 0 {
            return;
        }
        let mut term = self.term.lock();
        term.scroll_display(Scroll::Delta(delta));
        drop(term);
        let _ = self.wakeup_tx.try_send(());
    }

    /// Scrolls the terminal viewport back to the live bottom line.
    pub fn scroll_to_bottom(&self) {
        let mut term = self.term.lock();
        term.scroll_display(Scroll::Bottom);
        drop(term);
        let _ = self.wakeup_tx.try_send(());
    }

    /// Returns the current `TermMode` flags (e.g., `APP_CURSOR`, `BRACKETED_PASTE`).
    pub fn mode(&self) -> TermMode {
        *self.term.lock().mode()
    }

    /// Returns current `(cols, rows)`.
    pub fn dimensions(&self) -> (u16, u16) {
        (
            self.cols.load(Ordering::Relaxed),
            self.rows.load(Ordering::Relaxed),
        )
    }

    /// Provides locked read access to the underlying `Term` for rendering.
    pub fn with_term<R>(&self, f: impl FnOnce(&Term<EventProxy>) -> R) -> R {
        let term = self.term.lock();
        f(&term)
    }

    /// Starts a new text selection at the given viewport coordinates.
    pub fn start_selection(&self, viewport_row: usize, col: usize, side: Side, ty: SelectionType) {
        let mut term = self.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(viewport_row, Column(col)));
        term.selection = Some(Selection::new(ty, point, side));
        drop(term);
        let _ = self.wakeup_tx.try_send(());
    }

    /// Extends the active text selection to the given viewport coordinates.
    pub fn update_selection(&self, viewport_row: usize, col: usize, side: Side) {
        let mut term = self.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(viewport_row, Column(col)));
        if let Some(sel) = term.selection.as_mut() {
            sel.update(point, side);
        }
        drop(term);
        let _ = self.wakeup_tx.try_send(());
    }

    /// Clears the active text selection.
    pub fn clear_selection(&self) {
        let mut term = self.term.lock();
        if term.selection.take().is_some() {
            drop(term);
            let _ = self.wakeup_tx.try_send(());
        }
    }

    /// Returns the currently selected text, if any.
    pub fn selection_to_string(&self) -> Option<String> {
        let term = self.term.lock();
        term.selection_to_string().filter(|s| !s.is_empty())
    }

    /// Extracts the plain text of a single viewport row for URL detection.
    pub fn line_text_at(&self, viewport_row: usize) -> String {
        let term = self.term.lock();
        let cols = term.columns();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(viewport_row, Column(0)));
        let grid_row = &term.grid()[point.line];
        let mut out = String::with_capacity(cols);
        for col in 0..cols {
            let c = grid_row[Column(col)].c;
            out.push(if c == '\0' { ' ' } else { c });
        }
        out
    }
}
