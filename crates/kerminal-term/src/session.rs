// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::images::{
    decode_iterm2_inline, decode_sixel_inline, DecodedInlineImage, ImageStreamScanner,
    InlineImageOutcome, InlineImageStore, KittyDecoder, PlacedImage, StreamChunk,
};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{viewport_to_point, Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use gpui::{Pixels, SharedString, ShapedLine, TextRun, Window};
use parking_lot::Mutex;
use std::collections::HashMap;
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

#[derive(Hash, PartialEq, Eq)]
struct ShapedRunKey {
    text: String,
    fg_bits: [u32; 4],
    flags: u8,
    force_width_bits: u32,
}

#[derive(Default)]
struct ShapedRunCache {
    font_family: SharedString,
    font_size_bits: u32,
    entries: HashMap<ShapedRunKey, Arc<ShapedLine>>,
}

/// Owns the `alacritty_terminal::Term` state machine and `vte::ansi::Processor` for one terminal session.
pub struct TerminalSession {
    term: Arc<FairMutex<Term<EventProxy>>>,
    processor: Mutex<Processor>,
    image_scanner: Mutex<ImageStreamScanner>,
    kitty_decoder: Mutex<KittyDecoder>,
    images: Mutex<InlineImageStore>,
    pty_write_cb: PtyWriteCallback,
    cell_size: Mutex<(f32, f32)>,
    shaped_cache: Mutex<ShapedRunCache>,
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
            pty_write_cb: pty_write_cb.clone(),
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
            image_scanner: Mutex::new(ImageStreamScanner::new()),
            kitty_decoder: Mutex::new(KittyDecoder::default()),
            images: Mutex::new(InlineImageStore::default()),
            pty_write_cb,
            cell_size: Mutex::new((8.0, 16.0)),
            shaped_cache: Mutex::new(ShapedRunCache::default()),
            wakeup_tx,
            cols: AtomicU16::new(cols.max(2)),
            rows: AtomicU16::new(rows.max(1)),
        })
    }

    /// Updates the cell dimensions (in pixels) used to convert inline image heights into terminal rows.
    pub fn set_cell_size(&self, cell_width: f32, line_height: f32) {
        *self.cell_size.lock() = (cell_width.max(1.0), line_height.max(1.0));
    }

    /// Returns a cached `ShapedLine` for the given terminal run, avoiding redundant
    /// DirectWrite/FreeType shaping calls on unchanged terminal lines.
    pub fn get_or_shape_run(
        &self,
        font_family: &SharedString,
        font_size: Pixels,
        force_width: Option<Pixels>,
        text: &str,
        run: &TextRun,
        window: &Window,
    ) -> Arc<ShapedLine> {
        let font_size_bits = f32::from(font_size).to_bits();
        let force_width_bits = force_width.map(|w| f32::from(w).to_bits()).unwrap_or(u32::MAX);
        let flags = ((run.font.weight.0 > 500.0) as u8)
            | (((run.font.style == gpui::FontStyle::Italic) as u8) << 1)
            | ((run.underline.is_some() as u8) << 2)
            | ((run.strikethrough.is_some() as u8) << 3);
        let fg_bits = [
            run.color.h.to_bits(),
            run.color.s.to_bits(),
            run.color.l.to_bits(),
            run.color.a.to_bits(),
        ];
        let key = ShapedRunKey {
            text: text.to_string(),
            fg_bits,
            flags,
            force_width_bits,
        };

        {
            let mut cache = self.shaped_cache.lock();
            if cache.font_family != *font_family || cache.font_size_bits != font_size_bits {
                cache.font_family = font_family.clone();
                cache.font_size_bits = font_size_bits;
                cache.entries.clear();
            } else if let Some(hit) = cache.entries.get(&key) {
                return hit.clone();
            }
        }

        let shaped = Arc::new(window.text_system().shape_line(
            SharedString::from(text.to_string()),
            font_size,
            std::slice::from_ref(run),
            force_width,
        ));

        let mut cache = self.shaped_cache.lock();
        if cache.font_family == *font_family && cache.font_size_bits == font_size_bits {
            if cache.entries.len() >= 4096 {
                cache.entries.clear();
            }
            cache.entries.insert(key, shaped.clone());
        }
        shaped
    }

    /// Returns a snapshot of placed inline images for rendering.
    pub fn image_placements(&self) -> Vec<PlacedImage> {
        self.images.lock().placements().to_vec()
    }

    fn place_and_advance(
        &self,
        term: &mut Term<EventProxy>,
        processor: &mut Processor,
        image: DecodedInlineImage,
        kitty_id: Option<u32>,
    ) {
        let (col, line_index) = {
            let pt = term.grid().cursor.point;
            (pt.column.0, pt.line.0 as i64)
        };
        let (cell_w, cell_h) = *self.cell_size.lock();
        let term_cols = self.cols.load(Ordering::Relaxed).max(1) as f32;
        let max_w = (term_cols - col as f32).max(1.0) * cell_w;
        let scaled_h = if image.width_px as f32 > max_w {
            image.height_px as f32 * (max_w / image.width_px as f32)
        } else {
            image.height_px as f32
        };
        let rows_needed = image
            .rows
            .map(|r| r as usize)
            .unwrap_or_else(|| (scaled_h / cell_h).ceil().max(1.0) as usize)
            .min(self.rows.load(Ordering::Relaxed).max(1) as usize);

        {
            let mut images = self.images.lock();
            if let Some(id) = kitty_id {
                images.cache_kitty(id, &image);
            }
            images.place(image, col, line_index, kitty_id);
        }

        let old_history = term.grid().history_size();
        for _ in 0..rows_needed {
            processor.advance(term, b"\r\n");
        }
        let scrolled = term.grid().history_size().saturating_sub(old_history);
        if scrolled > 0 {
            self.images.lock().scroll_up(scrolled);
        }
    }

    /// Parses incoming PTY/SSH bytes on the caller thread and triggers a coalesced UI wakeup.
    pub fn advance_bytes(&self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let mut scanner = self.image_scanner.lock();
        let mut processor = self.processor.lock();
        let mut term = self.term.lock();

        scanner.scan(data, |chunk| match chunk {
            StreamChunk::Text(bytes) => {
                let old_history = term.grid().history_size();
                processor.advance(&mut *term, bytes);
                let scrolled = term.grid().history_size().saturating_sub(old_history);
                if scrolled > 0 {
                    self.images.lock().scroll_up(scrolled);
                }
            }
            StreamChunk::Sixel(payload) => {
                if let Some(img) = decode_sixel_inline(&payload) {
                    self.place_and_advance(&mut *term, &mut processor, img, None);
                }
            }
            StreamChunk::ITerm2(payload) => {
                if let Some(img) = decode_iterm2_inline(&payload) {
                    self.place_and_advance(&mut *term, &mut processor, img, None);
                }
            }
            StreamChunk::Kitty(payload) => {
                let (outcome, response) = self.kitty_decoder.lock().process(&payload);
                if let Some(resp) = response {
                    (self.pty_write_cb)(resp);
                }
                match outcome {
                    InlineImageOutcome::Place { image, kitty_id } => {
                        self.place_and_advance(&mut *term, &mut processor, image, kitty_id);
                    }
                    InlineImageOutcome::CacheOnly { kitty_id, image } => {
                        self.images.lock().cache_kitty(kitty_id, &image);
                    }
                    InlineImageOutcome::PlaceCached {
                        kitty_id,
                        cols,
                        rows,
                    } => {
                        let (col, line_index) = {
                            let pt = term.grid().cursor.point;
                            (pt.column.0, pt.line.0 as i64)
                        };
                        let placed = self
                            .images
                            .lock()
                            .place_cached_kitty(kitty_id, col, line_index, cols, rows);
                        if let Some((_w, h)) = placed {
                            let (_, cell_h) = *self.cell_size.lock();
                            let rows_needed = rows
                                .map(|r| r as usize)
                                .unwrap_or_else(|| (h as f32 / cell_h).ceil().max(1.0) as usize)
                                .min(self.rows.load(Ordering::Relaxed).max(1) as usize);
                            let old_history = term.grid().history_size();
                            for _ in 0..rows_needed {
                                processor.advance(&mut *term, b"\r\n");
                            }
                            let scrolled = term.grid().history_size().saturating_sub(old_history);
                            if scrolled > 0 {
                                self.images.lock().scroll_up(scrolled);
                            }
                        }
                    }
                    InlineImageOutcome::DeleteAll => {
                        self.images.lock().delete_all();
                    }
                    InlineImageOutcome::DeleteById(id) => {
                        self.images.lock().delete_by_id(id);
                    }
                    InlineImageOutcome::None => {}
                }
            }
        });

        drop(term);
        drop(processor);
        drop(scanner);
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
