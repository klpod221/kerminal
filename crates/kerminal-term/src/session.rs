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

/// Highlighted wrapped URL spans and the full joined URL string.
pub type HoveredLink = (Vec<(usize, usize, usize)>, String);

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

trait ShapedRunLookup {
    fn key_ref(&self) -> (&str, [u32; 4], u8, u32);
}

impl PartialEq for dyn ShapedRunLookup + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.key_ref() == other.key_ref()
    }
}

impl Eq for dyn ShapedRunLookup + '_ {}

impl std::hash::Hash for dyn ShapedRunLookup + '_ {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key_ref().hash(state);
    }
}

#[derive(Hash, PartialEq, Eq)]
struct ShapedRunKey {
    text: String,
    fg_bits: [u32; 4],
    flags: u8,
    force_width_bits: u32,
}

impl ShapedRunLookup for ShapedRunKey {
    fn key_ref(&self) -> (&str, [u32; 4], u8, u32) {
        (&self.text, self.fg_bits, self.flags, self.force_width_bits)
    }
}

impl<'a> std::borrow::Borrow<dyn ShapedRunLookup + 'a> for ShapedRunKey {
    fn borrow(&self) -> &(dyn ShapedRunLookup + 'a) {
        self
    }
}

struct BorrowedShapedRunKey<'a> {
    text: &'a str,
    fg_bits: [u32; 4],
    flags: u8,
    force_width_bits: u32,
}

impl ShapedRunLookup for BorrowedShapedRunKey<'_> {
    fn key_ref(&self) -> (&str, [u32; 4], u8, u32) {
        (self.text, self.fg_bits, self.flags, self.force_width_bits)
    }
}

#[derive(Default)]
struct ShapedRunCache {
    font_family: SharedString,
    font_size_bits: u32,
    cell_metrics: Option<(Pixels, Pixels)>,
    stamp: u64,
    entries: HashMap<ShapedRunKey, (Arc<ShapedLine>, u64)>,
}

/// Owns the `alacritty_terminal::Term` state machine and `vte::ansi::Processor` for one terminal session.
pub struct TerminalSession {
    term: Arc<FairMutex<Term<EventProxy>>>,
    processor: Mutex<Processor>,
    osc_filter: Mutex<crate::osc_filter::OscInputFilter>,
    shell_integration: Mutex<crate::shell_integration::ShellIntegrationTracker>,
    recorder: Mutex<Option<crate::asciicast::AsciicastRecorder>>,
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
            scrolling_history: 5_000,
            ..Config::default()
        };
        let term = Term::new(config, &size, proxy);

        Arc::new(Self {
            term: Arc::new(FairMutex::new(term)),
            processor: Mutex::new(Processor::new()),
            osc_filter: Mutex::new(crate::osc_filter::OscInputFilter::new()),
            shell_integration: Mutex::new(crate::shell_integration::ShellIntegrationTracker::new()),
            recorder: Mutex::new(None),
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

    /// Returns cached `(cell_width, line_height)` for `(font_family, font_size)`, avoiding
    /// repeated font resolution and glyph metric lookups on every `prepaint`.
    pub fn get_or_measure_cell_metrics(
        &self,
        font_family: &SharedString,
        font_size: Pixels,
        window: &Window,
    ) -> (Pixels, Pixels) {
        let font_size_bits = f32::from(font_size).to_bits();
        {
            let cache = self.shaped_cache.lock();
            if cache.font_family == *font_family && cache.font_size_bits == font_size_bits {
                if let Some(metrics) = cache.cell_metrics {
                    return metrics;
                }
            }
        }

        let base_font = gpui::font(font_family.clone());
        let text_system = window.text_system();
        let font_id = text_system.resolve_font(&base_font);

        let cell_width = text_system
            .advance(font_id, font_size, 'm')
            .map(|s| s.width)
            .unwrap_or(gpui::px(8.0))
            .max(gpui::px(6.0));
        let ascent = text_system.ascent(font_id, font_size);
        let descent = text_system.descent(font_id, font_size);
        let font_height = (ascent - descent).abs().max(ascent + descent.abs());
        let line_height = font_height.max(font_size * 1.2).ceil();
        let metrics = (cell_width, line_height);

        let mut cache = self.shaped_cache.lock();
        if cache.font_family != *font_family || cache.font_size_bits != font_size_bits {
            cache.font_family = font_family.clone();
            cache.font_size_bits = font_size_bits;
            cache.stamp = 0;
            cache.entries.clear();
            cache.entries.shrink_to_fit();
        }
        cache.cell_metrics = Some(metrics);
        metrics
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
        let borrowed_key = BorrowedShapedRunKey {
            text,
            fg_bits,
            flags,
            force_width_bits,
        };

        {
            let mut cache = self.shaped_cache.lock();
            if cache.font_family != *font_family || cache.font_size_bits != font_size_bits {
                cache.font_family = font_family.clone();
                cache.font_size_bits = font_size_bits;
                cache.cell_metrics = None;
                cache.stamp = 0;
                cache.entries.clear();
                cache.entries.shrink_to_fit();
            } else {
                cache.stamp = cache.stamp.wrapping_add(1);
                let now_stamp = cache.stamp;
                if let Some((hit, last_used)) =
                    cache.entries.get_mut(&borrowed_key as &dyn ShapedRunLookup)
                {
                    *last_used = now_stamp;
                    return hit.clone();
                }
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
            if cache.entries.len() >= 1536 {
                let cutoff = cache.stamp.saturating_sub(768);
                cache.entries.retain(|_, (_, s)| *s > cutoff);
                if cache.entries.len() >= 1536 {
                    cache.entries.clear();
                    cache.entries.shrink_to_fit();
                }
            }
            let now_stamp = cache.stamp;
            let key = ShapedRunKey {
                text: text.to_string(),
                fg_bits,
                flags,
                force_width_bits,
            };
            cache.entries.insert(key, (shaped.clone(), now_stamp));
        }
        shaped
    }

    /// Returns a snapshot of placed inline images for rendering (hidden on alternate screen).
    pub fn image_placements(&self) -> Vec<PlacedImage> {
        if self.term.lock().mode().contains(TermMode::ALT_SCREEN) {
            return Vec::new();
        }
        self.images.lock().placements().to_vec()
    }

    fn advance_and_track_scroll(
        &self,
        term: &mut Term<EventProxy>,
        processor: &mut Processor,
        bytes: &[u8],
    ) {
        let alt_screen = term.mode().contains(TermMode::ALT_SCREEN);
        let old_history = term.grid().history_size();
        let old_cursor_line = term.grid().cursor.point.line.0.max(0) as usize;
        let screen_lines = term.screen_lines();

        let abs_line = old_history.saturating_add(old_cursor_line);
        self.shell_integration.lock().scan_and_record(bytes, abs_line);

        processor.advance(term, bytes);

        if alt_screen {
            return;
        }
        let new_history = term.grid().history_size();
        let scrolled = if new_history > old_history {
            new_history - old_history
        } else if old_history >= 10_000 {
            let lf = bytes.iter().filter(|&&b| b == b'\n').count();
            (old_cursor_line.saturating_add(lf)).saturating_sub(screen_lines.saturating_sub(1))
        } else {
            0
        };
        if scrolled > 0 {
            self.images.lock().scroll_up(scrolled);
        }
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

        let newlines = vec![b"\r\n"; rows_needed];
        for line in newlines {
            self.advance_and_track_scroll(term, processor, line);
        }
    }

    /// Parses incoming PTY/SSH bytes on the caller thread and triggers a coalesced UI wakeup.
    /// Image decoding and PTY responses are performed outside the `Term` lock.
    pub fn advance_bytes(&self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        if let Some(rec) = self.recorder.lock().as_mut() {
            rec.record_output(data);
        }

        enum ScannedChunk {
            Text(Vec<u8>),
            Sixel(Vec<u8>),
            ITerm2(Vec<u8>),
            Kitty(Vec<u8>),
        }

        enum DecodedAction {
            Text(Vec<u8>),
            Inline(DecodedInlineImage, Option<u32>),
            KittyOutcome(InlineImageOutcome),
        }

        let mut chunks: Vec<ScannedChunk> = Vec::new();
        {
            let mut scanner = self.image_scanner.lock();
            scanner.scan(data, |chunk| match chunk {
                StreamChunk::Text(b) => chunks.push(ScannedChunk::Text(b.to_vec())),
                StreamChunk::Sixel(p) => chunks.push(ScannedChunk::Sixel(p)),
                StreamChunk::ITerm2(p) => chunks.push(ScannedChunk::ITerm2(p)),
                StreamChunk::Kitty(p) => chunks.push(ScannedChunk::Kitty(p)),
            });
        }

        let mut actions: Vec<DecodedAction> = Vec::with_capacity(chunks.len());
        let mut pty_responses: Vec<String> = Vec::new();

        for chunk in chunks {
            match chunk {
                ScannedChunk::Text(b) => actions.push(DecodedAction::Text(b)),
                ScannedChunk::Sixel(payload) => {
                    if let Some(img) = decode_sixel_inline(&payload) {
                        actions.push(DecodedAction::Inline(img, None));
                    }
                }
                ScannedChunk::ITerm2(payload) => {
                    if let Some(img) = decode_iterm2_inline(&payload) {
                        actions.push(DecodedAction::Inline(img, None));
                    }
                }
                ScannedChunk::Kitty(payload) => {
                    let (outcome, response) = self.kitty_decoder.lock().process(&payload);
                    if let Some(resp) = response {
                        pty_responses.push(resp);
                    }
                    actions.push(DecodedAction::KittyOutcome(outcome));
                }
            }
        }

        {
            let mut processor = self.processor.lock();
            let mut term = self.term.lock();
            for action in actions {
                match action {
                    DecodedAction::Text(bytes) => {
                        let filtered = self.osc_filter.lock().advance(&bytes);
                        if !filtered.is_empty() {
                            self.advance_and_track_scroll(&mut term, &mut processor, &filtered);
                        }
                    }
                    DecodedAction::Inline(img, kitty_id) => {
                        self.place_and_advance(&mut term, &mut processor, img, kitty_id);
                    }
                    DecodedAction::KittyOutcome(outcome) => match outcome {
                        InlineImageOutcome::Place { image, kitty_id } => {
                            self.place_and_advance(&mut term, &mut processor, image, kitty_id);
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
                                for _ in 0..rows_needed {
                                    self.advance_and_track_scroll(&mut term, &mut processor, b"\r\n");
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
                    },
                }
            }
        }

        for resp in pty_responses {
            (self.pty_write_cb)(resp);
        }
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
        if viewport_row >= term.screen_lines() {
            return String::new();
        }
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

    /// Finds a URL at `(viewport_row, viewport_col)`, joining soft-wrapped (`WRAPLINE`) rows
    /// so long URLs spanning multiple lines are underlined and opened in full.
    pub fn find_wrapped_url_at(
        &self,
        viewport_row: usize,
        viewport_col: usize,
    ) -> Option<HoveredLink> {
        let term = self.term.lock();
        let screen_lines = term.screen_lines();
        let cols = term.columns();
        if viewport_row >= screen_lines || cols == 0 {
            return None;
        }
        let display_offset = term.grid().display_offset();
        let row_wraps = |r: usize| -> bool {
            let p = viewport_to_point(display_offset, Point::new(r, Column(cols - 1)));
            term.grid()[p.line][Column(cols - 1)]
                .flags
                .contains(alacritty_terminal::term::cell::Flags::WRAPLINE)
        };

        let mut start_row = viewport_row;
        while start_row > 0 && row_wraps(start_row - 1) {
            start_row -= 1;
        }

        let mut full_text = String::new();
        let mut r = start_row;
        loop {
            let p = viewport_to_point(display_offset, Point::new(r, Column(0)));
            let grid_row = &term.grid()[p.line];
            for col in 0..cols {
                let c = grid_row[Column(col)].c;
                full_text.push(if c == '\0' { ' ' } else { c });
            }
            if !row_wraps(r) || r + 1 >= screen_lines {
                break;
            }
            r += 1;
        }

        let logical_col = (viewport_row - start_row) * cols + viewport_col.min(cols - 1);
        let found = crate::links::find_url_at_col(&full_text, logical_col)?;
        if found.end_col <= found.start_col {
            return None;
        }

        let first_r = found.start_col / cols;
        let last_r = (found.end_col - 1) / cols;
        let mut spans = Vec::with_capacity(last_r - first_r + 1);
        for r_off in first_r..=last_r {
            let row = start_row + r_off;
            if row >= screen_lines {
                break;
            }
            let row_base = r_off * cols;
            let row_start = found.start_col.saturating_sub(row_base);
            let row_end = (found.end_col - row_base).min(cols);
            if row_end > row_start {
                spans.push((row, row_start, row_end));
            }
        }
        if spans.is_empty() {
            None
        } else {
            Some((spans, found.url))
        }
    }

    /// Scrolls the viewport to the previous OSC 133 prompt line, if any.
    pub fn jump_to_prev_prompt(&self) -> bool {
        let mut term = self.term.lock();
        let history = term.grid().history_size();
        let display_offset = term.grid().display_offset();
        let top_abs = history.saturating_sub(display_offset);
        let Some(target_abs) = self.shell_integration.lock().prev_prompt_line(top_abs) else {
            return false;
        };
        let desired_offset = history.saturating_sub(target_abs);
        let delta = desired_offset as i32 - display_offset as i32;
        if delta != 0 {
            term.scroll_display(Scroll::Delta(delta));
            drop(term);
            let _ = self.wakeup_tx.try_send(());
        }
        true
    }

    /// Scrolls the viewport to the next OSC 133 prompt line, if any.
    pub fn jump_to_next_prompt(&self) -> bool {
        let mut term = self.term.lock();
        let history = term.grid().history_size();
        let display_offset = term.grid().display_offset();
        let top_abs = history.saturating_sub(display_offset);
        let Some(target_abs) = self.shell_integration.lock().next_prompt_line(top_abs) else {
            return false;
        };
        let desired_offset = history.saturating_sub(target_abs);
        let delta = desired_offset as i32 - display_offset as i32;
        if delta != 0 {
            term.scroll_display(Scroll::Delta(delta));
            drop(term);
            let _ = self.wakeup_tx.try_send(());
        }
        true
    }

    /// Starts recording terminal output to an Asciicast v2 (`.cast`) file.
    pub fn start_recording(&self, path: std::path::PathBuf) -> std::io::Result<()> {
        self.start_recording_with_format(path, crate::asciicast::RecordingFormat::Asciicast)
    }

    /// Starts recording terminal output using the specified format (`.cast` or `.log`).
    pub fn start_recording_with_format(
        &self,
        path: std::path::PathBuf,
        format: crate::asciicast::RecordingFormat,
    ) -> std::io::Result<()> {
        let cols = self.cols.load(Ordering::Relaxed);
        let rows = self.rows.load(Ordering::Relaxed);
        let rec = crate::asciicast::AsciicastRecorder::start_with_format(path, cols, rows, format)?;
        *self.recorder.lock() = Some(rec);
        Ok(())
    }

    /// Stops recording (if active), flushes the file, and returns its path.
    pub fn stop_recording(&self) -> Option<std::path::PathBuf> {
        self.recorder.lock().take().map(|r| r.finish())
    }

    /// Returns whether session recording is currently active.
    pub fn is_recording(&self) -> bool {
        self.recorder.lock().is_some()
    }

    /// Returns the active recording format, if currently recording.
    pub fn recording_format(&self) -> Option<crate::asciicast::RecordingFormat> {
        self.recorder.lock().as_ref().map(|r| r.format())
    }

    /// Returns deduplicated Quick Select tokens visible in the current viewport.
    pub fn quick_select_matches(&self, limit: usize) -> Vec<String> {
        let rows = self.dimensions().1;
        let lines: Vec<String> = (0..rows as usize).map(|r| self.line_text_at(r)).collect();
        crate::quick_select::extract_quick_select_matches(&lines, limit)
    }

    /// Returns located Quick Select matches with viewport coordinates and A–Z hints.
    pub fn quick_select_located_matches(
        &self,
        limit: usize,
    ) -> Vec<crate::quick_select::QuickSelectMatch> {
        let rows = self.dimensions().1;
        let lines: Vec<String> = (0..rows as usize).map(|r| self.line_text_at(r)).collect();
        crate::quick_select::find_quick_select_matches(&lines, limit)
    }

    /// Exports the full scrollback buffer + active screen as plain text.
    pub fn export_scrollback_text(&self) -> String {
        let term = self.term.lock();
        let history = term.grid().history_size() as i32;
        let max_line = term.screen_lines().saturating_sub(1) as i32;
        let cols = term.columns();
        let mut lines = Vec::with_capacity((history + max_line + 1).max(0) as usize);
        for line_idx in -history..=max_line {
            let grid_row = &term.grid()[alacritty_terminal::index::Line(line_idx)];
            let mut row = String::with_capacity(cols);
            for col in 0..cols {
                let c = grid_row[Column(col)].c;
                row.push(if c == '\0' { ' ' } else { c });
            }
            lines.push(row.trim_end().to_string());
        }
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines.join("\n")
    }

    /// Returns the most recent `limit` completed OSC 133 command blocks, newest first.
    pub fn completed_command_blocks(&self, limit: usize) -> Vec<CommandBlockSummary> {
        let blocks: Vec<_> = self.shell_integration.lock().blocks().iter().cloned().collect();
        let term = self.term.lock();
        let history = term.grid().history_size() as i32;
        let max_line = term.screen_lines().saturating_sub(1) as i32;
        let cols = term.columns();

        let read_abs_line = |abs: usize| -> String {
            let line_idx = (abs as i32 - history).clamp(-history, max_line);
            let grid_row = &term.grid()[alacritty_terminal::index::Line(line_idx)];
            let mut row = String::with_capacity(cols);
            for col in 0..cols {
                let c = grid_row[Column(col)].c;
                row.push(if c == '\0' { ' ' } else { c });
            }
            row.trim_end().to_string()
        };

        let mut out = Vec::new();
        for (idx, block) in blocks.into_iter().enumerate().rev() {
            let (Some(start_abs), Some(end_abs)) =
                (block.output_start_abs_line, block.output_end_abs_line)
            else {
                continue;
            };
            if start_abs > end_abs {
                continue;
            }
            let preview = read_abs_line(block.prompt_abs_line);
            let mut lines = Vec::new();
            for abs in start_abs..=end_abs {
                lines.push(read_abs_line(abs));
            }
            let output = lines.join("\n").trim().to_string();
            out.push(CommandBlockSummary {
                index: idx + 1,
                exit_code: block.exit_code,
                preview,
                output,
            });
            if out.len() >= limit {
                break;
            }
        }
        out
    }

    /// Extracts text from the most recent completed OSC 133 command output block.
    pub fn last_command_output(&self) -> Option<String> {
        let (start_abs, end_abs) = self.shell_integration.lock().last_output_range()?;
        let term = self.term.lock();
        let history = term.grid().history_size() as i32;
        let cols = term.columns();
        let max_line = term.screen_lines().saturating_sub(1) as i32;
        let mut lines = Vec::new();
        for abs in start_abs..=end_abs {
            let line_idx = (abs as i32 - history).clamp(-(history), max_line);
            let grid_row = &term.grid()[alacritty_terminal::index::Line(line_idx)];
            let mut row = String::with_capacity(cols);
            for col in 0..cols {
                let c = grid_row[Column(col)].c;
                row.push(if c == '\0' { ' ' } else { c });
            }
            lines.push(row.trim_end().to_string());
        }
        let text = lines.join("\n").trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
}

#[derive(Debug, Clone)]
pub struct CommandBlockSummary {
    pub index: usize,
    pub exit_code: Option<i32>,
    pub preview: String,
    pub output: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_text_at_out_of_bounds_returns_empty() {
        let (tx, _rx) = async_channel::unbounded();
        let session = TerminalSession::new(80, 24, tx, Arc::new(|_| {}));
        assert_eq!(session.line_text_at(24), "");
        assert_eq!(session.line_text_at(999), "");
    }

    #[test]
    fn find_wrapped_url_at_spans_multiple_wrapped_rows() {
        let (tx, _rx) = async_channel::unbounded();
        let session = TerminalSession::new(40, 10, tx, Arc::new(|_| {}));
        let url = "https://claude.ai/oauth/authorize?z=u2WTyGJwhAkbVfSe8SnNHLfHyAyY4zrTh2m3MNYGRUs";
        session.advance_bytes(url.as_bytes());

        let (spans_r0, found_r0) = session.find_wrapped_url_at(0, 10).expect("row 0 url");
        assert_eq!(found_r0, url);
        assert!(spans_r0.len() >= 2);
        assert_eq!(spans_r0[0], (0, 0, 40));

        let (spans_r1, found_r1) = session.find_wrapped_url_at(1, 5).expect("row 1 url");
        assert_eq!(found_r1, url);
        assert_eq!(spans_r1, spans_r0);
    }
}
