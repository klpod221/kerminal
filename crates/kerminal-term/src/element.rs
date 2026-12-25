// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::colors::{ansi_fg_to_hsla, ansi_to_hsla, TerminalPalette};
use crate::session::TerminalSession;
use alacritty_terminal::index::Side;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use gpui::{
    fill, font, point, px, size, App, Bounds, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, FontStyle, FontWeight, GlobalElementId, Hsla,
    InspectorElementId, LayoutId, Pixels, Point, SharedString, StrikethroughStyle,
    TextRun, UnderlineStyle, Window,
};
use parking_lot::Mutex;
use std::sync::Arc;

/// Pixel-to-cell mapping metrics published by `TerminalElement` during `paint`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GridMetrics {
    pub bounds: Bounds<Pixels>,
    pub cell_width: Pixels,
    pub line_height: Pixels,
    pub cols: u16,
    pub rows: u16,
}

impl GridMetrics {
    /// Converts window coordinates into `(viewport_row, col, side)` clamped to grid bounds.
    pub fn pixel_to_cell(&self, pos: Point<Pixels>) -> (usize, usize, Side) {
        let cw = f32::from(self.cell_width).max(1.0);
        let lh = f32::from(self.line_height).max(1.0);
        let rel_x = (f32::from(pos.x) - f32::from(self.bounds.origin.x)).max(0.0);
        let rel_y = (f32::from(pos.y) - f32::from(self.bounds.origin.y)).max(0.0);

        let max_col = self.cols.saturating_sub(1) as usize;
        let max_row = self.rows.saturating_sub(1) as usize;

        let col_f = rel_x / cw;
        let col = (col_f.floor() as usize).min(max_col);
        let row = ((rel_y / lh).floor() as usize).min(max_row);
        let side = if col_f >= self.cols as f32 || col_f.fract() >= 0.5 {
            Side::Right
        } else {
            Side::Left
        };
        (row, col, side)
    }
}

/// Prepaint state computed during layout/prepaint for `TerminalElement`.
pub struct TerminalPrepaintState {
    cell_width: Pixels,
    line_height: Pixels,
    cols: u16,
    rows: u16,
}

/// Custom GPUI `Element` that renders an `alacritty_terminal::Term` grid using batched quads and positioned runs.
pub struct TerminalElement<V: EntityInputHandler + 'static> {
    session: Arc<TerminalSession>,
    palette: Arc<TerminalPalette>,
    font_family: SharedString,
    font_size: Pixels,
    focus_handle: FocusHandle,
    entity: Entity<V>,
    on_resize: Arc<dyn Fn(u16, u16)>,
    cursor_bounds_out: Arc<Mutex<Option<Bounds<Pixels>>>>,
    grid_metrics_out: Arc<Mutex<GridMetrics>>,
    hovered_link: Vec<(usize, usize, usize)>,
    vi_cursor: Option<(usize, usize)>,
    vi_selection: Option<((usize, usize), (usize, usize))>,
    keyword_highlighting: bool,
    ime_preedit: Option<String>,
}

impl<V: EntityInputHandler + 'static> TerminalElement<V> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session: Arc<TerminalSession>,
        palette: Arc<TerminalPalette>,
        font_family: SharedString,
        font_size: Pixels,
        focus_handle: FocusHandle,
        entity: Entity<V>,
        on_resize: Arc<dyn Fn(u16, u16)>,
        cursor_bounds_out: Arc<Mutex<Option<Bounds<Pixels>>>>,
        grid_metrics_out: Arc<Mutex<GridMetrics>>,
        hovered_link: Vec<(usize, usize, usize)>,
    ) -> Self {
        Self {
            session,
            palette,
            font_family,
            font_size,
            focus_handle,
            entity,
            on_resize,
            cursor_bounds_out,
            grid_metrics_out,
            hovered_link,
            vi_cursor: None,
            vi_selection: None,
            keyword_highlighting: false,
            ime_preedit: None,
        }
    }

    pub fn with_vi_overlay(
        mut self,
        cursor: Option<(usize, usize)>,
        selection: Option<((usize, usize), (usize, usize))>,
    ) -> Self {
        self.vi_cursor = cursor;
        self.vi_selection = selection;
        self
    }

    pub fn with_keyword_highlighting(mut self, enabled: bool) -> Self {
        self.keyword_highlighting = enabled;
        self
    }

    pub fn with_ime_preedit(mut self, preedit: Option<String>) -> Self {
        self.ime_preedit = preedit.filter(|s| !s.is_empty());
        self
    }
}

fn clamp_preedit_x(cursor_x: Pixels, preedit_w: Pixels, bounds: Bounds<Pixels>) -> Pixels {
    let max_x = (bounds.origin.x + bounds.size.width - preedit_w).max(bounds.origin.x);
    cursor_x.min(max_x)
}

#[derive(Clone, Copy, PartialEq)]
struct RunStyle {
    fg: Hsla,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
}

struct PositionedRun {
    start_col: usize,
    text: String,
    run: TextRun,
    force_width: Option<Pixels>,
}

struct RowData {
    bg_spans: Vec<(usize, usize, Hsla)>,
    sel_spans: Vec<(usize, usize)>,
    keyword_spans: Vec<crate::highlight::KeywordSpan>,
    runs: Vec<PositionedRun>,
}

struct Snapshot {
    rows: Vec<RowData>,
    display_offset: i64,
    cursor_col: usize,
    cursor_row: i32,
    cursor_shape: CursorShape,
    cursor_is_wide: bool,
    is_focused_cursor: bool,
}

#[inline]
fn is_pua_or_symbol(ch: char) -> bool {
    ('\u{E000}'..='\u{F8FF}').contains(&ch)
        || ('\u{F0000}'..='\u{FFFFD}').contains(&ch)
        || ('\u{100000}'..='\u{10FFFD}').contains(&ch)
}

/// Monospace TUI drawing symbols (Box Drawing, Block Elements, Braille) that can safely
/// batch into multi-cell `PositionedRun`s with `force_width: Some(cell_width)` instead of
/// shaping each cell individually.
#[inline]
fn is_batchable_tui_symbol(ch: char) -> bool {
    ('\u{2500}'..='\u{259F}').contains(&ch) || ('\u{2800}'..='\u{28FF}').contains(&ch)
}

fn build_text_run(font_family: SharedString, style: RunStyle, byte_len: usize) -> TextRun {
    let mut run_font = font(font_family);
    if style.bold {
        run_font.weight = FontWeight::BOLD;
    }
    if style.italic {
        run_font.style = FontStyle::Italic;
    }
    TextRun {
        len: byte_len,
        font: run_font,
        color: style.fg,
        background_color: None,
        underline: style.underline.then(|| UnderlineStyle {
            thickness: px(1.0),
            color: Some(style.fg),
            wavy: false,
        }),
        strikethrough: style.strikeout.then(|| StrikethroughStyle {
            thickness: px(1.0),
            color: Some(style.fg),
        }),
    }
}

impl<V: EntityInputHandler + 'static> Element for TerminalElement<V> {
    type RequestLayoutState = ();
    type PrepaintState = TerminalPrepaintState;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name("kerminal-terminal-grid".into()))
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = gpui::Style::default();
        style.size.width = gpui::relative(1.0).into();
        style.size.height = gpui::relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let (cell_width, line_height) =
            self.session
                .get_or_measure_cell_metrics(&self.font_family, self.font_size, window);

        let cols = ((bounds.size.width / cell_width).floor() as u16).max(2);
        let rows = ((bounds.size.height / line_height).floor() as u16).max(1);

        if self.session.resize(cols, rows) {
            (self.on_resize)(cols, rows);
        }
        self.session
            .set_cell_size(f32::from(cell_width), f32::from(line_height));

        TerminalPrepaintState {
            cell_width,
            line_height,
            cols,
            rows,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Register IME / text input handler for this terminal bounds.
        window.handle_input(
            &self.focus_handle,
            ElementInputHandler::new(bounds, self.entity.clone()),
            cx,
        );

        let default_bg = self.palette.background;
        let palette = self.palette.clone();
        window.paint_quad(fill(bounds, default_bg));

        let font_family = self.font_family.clone();
        let font_size = self.font_size;
        let cell_width = prepaint.cell_width;
        let line_height = prepaint.line_height;
        let num_rows = prepaint.rows as usize;
        let num_cols = prepaint.cols as usize;

        *self.grid_metrics_out.lock() = GridMetrics {
            bounds,
            cell_width,
            line_height,
            cols: prepaint.cols,
            rows: prepaint.rows,
        };

        let snapshot = self.session.with_term(|term| {
            let run_keyword_hl = self.keyword_highlighting
                && !term
                    .mode()
                    .contains(alacritty_terminal::term::TermMode::ALT_SCREEN);
            let content = term.renderable_content();
            let display_offset = content.display_offset as i32;
            let cursor = content.cursor;
            let selection = content.selection;

            type CellRow = Vec<(usize, char, Option<Vec<char>>, Hsla, Hsla, Flags)>;
            let mut rows_cells: Vec<CellRow> = vec![Vec::new(); num_rows];
            let mut sel_rows: Vec<Vec<usize>> = vec![Vec::new(); num_rows];
            let mut cursor_is_wide = false;

            for cell in content.display_iter {
                let row_idx = cell.point.line.0 + display_offset;
                let col_idx = cell.point.column.0;
                if row_idx < 0 || (row_idx as usize) >= num_rows || col_idx >= num_cols {
                    continue;
                }
                if cell.point == cursor.point && cell.flags.contains(Flags::WIDE_CHAR) {
                    cursor_is_wide = true;
                }
                if let Some(sel) = selection {
                    if sel.contains(cell.point) {
                        sel_rows[row_idx as usize].push(col_idx);
                    }
                }
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER)
                    || cell.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER)
                {
                    continue;
                }

                let mut fg_color = cell.fg;
                let mut bg_color = cell.bg;
                if cell.flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg_color, &mut bg_color);
                }

                let mut fg_hsla = if cell.flags.contains(Flags::HIDDEN) {
                    ansi_to_hsla(bg_color, &palette)
                } else {
                    ansi_fg_to_hsla(fg_color, cell.flags.contains(Flags::BOLD), &palette)
                };
                if cell.flags.contains(Flags::DIM) {
                    fg_hsla.a *= 0.65;
                }

                let bg_hsla = if matches!(bg_color, Color::Named(NamedColor::Background))
                    && !cell.flags.contains(Flags::INVERSE)
                {
                    default_bg
                } else {
                    ansi_to_hsla(bg_color, &palette)
                };

                let zerowidth = cell
                    .zerowidth()
                    .filter(|zw| !zw.is_empty())
                    .map(|zw| zw.to_vec());
                rows_cells[row_idx as usize].push((
                    col_idx,
                    cell.c,
                    zerowidth,
                    fg_hsla,
                    bg_hsla,
                    cell.flags,
                ));
            }

            let mut rows = Vec::with_capacity(num_rows);
            for (row_i, cells) in rows_cells.into_iter().enumerate() {
                let sel_cols = std::mem::take(&mut sel_rows[row_i]);
                let mut sel_spans: Vec<(usize, usize)> = Vec::new();
                for col in sel_cols {
                    if let Some((_, prev_end)) = sel_spans.last_mut() {
                        if *prev_end == col {
                            *prev_end = col + 1;
                            continue;
                        }
                    }
                    sel_spans.push((col, col + 1));
                }

                // Merge adjacent non-default background spans (spanning 2 columns for wide chars)
                let mut bg_spans: Vec<(usize, usize, Hsla)> = Vec::new();
                for &(col, _, _, _, bg, flags) in &cells {
                    if bg == default_bg {
                        continue;
                    }
                    let span_width = if flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
                    let end_col = (col + span_width).min(num_cols);
                    if let Some((_, prev_end, last_bg)) = bg_spans.last_mut() {
                        if *prev_end == col && *last_bg == bg {
                            *prev_end = end_col;
                            continue;
                        }
                    }
                    bg_spans.push((col, end_col, bg));
                }

                // Build positioned runs anchored at exact cell columns
                let mut runs: Vec<PositionedRun> = Vec::new();
                let mut active_start_col = 0usize;
                let mut active_expected_col = 0usize;
                let mut active_text = String::new();
                let mut active_style: Option<RunStyle> = None;

                let flush_active = |runs: &mut Vec<PositionedRun>,
                                    text: &mut String,
                                    style: &mut Option<RunStyle>,
                                    start_col: usize| {
                    if let Some(st) = style.take() {
                        let trimmed_len = text.trim_end_matches(' ').len();
                        text.truncate(trimmed_len);
                        if !text.is_empty() {
                            let run = build_text_run(font_family.clone(), st, text.len());
                            runs.push(PositionedRun {
                                start_col,
                                text: std::mem::take(text),
                                run,
                                force_width: Some(cell_width),
                            });
                        }
                    }
                    text.clear();
                };

                for (col, ch, zerowidth, fg, _, flags) in &cells {
                    let col = *col;
                    let ch = *ch;
                    let flags = *flags;
                    let has_decor = flags.intersects(
                        Flags::UNDERLINE
                            | Flags::DOUBLE_UNDERLINE
                            | Flags::UNDERCURL
                            | Flags::DOTTED_UNDERLINE
                            | Flags::DASHED_UNDERLINE
                            | Flags::STRIKEOUT,
                    );

                    // Coalesce undecorated spaces inside an active run without decorations
                    if (ch == ' ' || ch == '\0') && !has_decor && zerowidth.is_none() {
                        if let Some(st) = active_style {
                            if !st.underline && !st.strikeout && col == active_expected_col {
                                active_text.push(' ');
                                active_expected_col = col + 1;
                                continue;
                            }
                        }
                        flush_active(&mut runs, &mut active_text, &mut active_style, active_start_col);
                        continue;
                    }

                    let cell_char = if ch == '\0' { ' ' } else { ch };
                    let style = RunStyle {
                        fg: *fg,
                        bold: flags.contains(Flags::BOLD),
                        italic: flags.contains(Flags::ITALIC),
                        underline: flags.intersects(
                            Flags::UNDERLINE
                                | Flags::DOUBLE_UNDERLINE
                                | Flags::UNDERCURL
                                | Flags::DOTTED_UNDERLINE
                                | Flags::DASHED_UNDERLINE,
                        ),
                        strikeout: flags.contains(Flags::STRIKEOUT),
                    };

                    // Wide chars, PUA/Nerd Font symbols, non-ASCII (except batchable TUI symbols), or combining-mark cells render individually
                    if flags.contains(Flags::WIDE_CHAR)
                        || is_pua_or_symbol(cell_char)
                        || (!cell_char.is_ascii() && !is_batchable_tui_symbol(cell_char))
                        || zerowidth.is_some()
                    {
                        flush_active(&mut runs, &mut active_text, &mut active_style, active_start_col);
                        let mut single = String::with_capacity(8);
                        single.push(cell_char);
                        if let Some(zw) = zerowidth {
                            for &extra in zw {
                                single.push(extra);
                            }
                        }
                        let run = build_text_run(font_family.clone(), style, single.len());
                        runs.push(PositionedRun {
                            start_col: col,
                            text: single,
                            run,
                            force_width: None,
                        });
                        continue;
                    }

                    if active_style == Some(style) && col == active_expected_col {
                        active_text.push(cell_char);
                        active_expected_col = col + 1;
                    } else {
                        flush_active(&mut runs, &mut active_text, &mut active_style, active_start_col);
                        active_start_col = col;
                        active_expected_col = col + 1;
                        active_style = Some(style);
                        active_text.push(cell_char);
                    }
                }

                flush_active(&mut runs, &mut active_text, &mut active_style, active_start_col);
                let keyword_spans = if run_keyword_hl && !cells.is_empty() {
                    let mut row_chars = vec![' '; num_cols];
                    for &(col, ch, _, _, _, _) in &cells {
                        if col < num_cols && ch != '\0' {
                            row_chars[col] = ch;
                        }
                    }
                    let line_text: String = row_chars.into_iter().collect();
                    crate::highlight::find_keyword_spans(&line_text)
                } else {
                    Vec::new()
                };
                rows.push(RowData {
                    bg_spans,
                    sel_spans,
                    keyword_spans,
                    runs,
                });
            }

            Snapshot {
                rows,
                display_offset: display_offset as i64,
                cursor_col: cursor.point.column.0,
                cursor_row: cursor.point.line.0 + display_offset,
                cursor_shape: cursor.shape,
                cursor_is_wide,
                is_focused_cursor: self.focus_handle.is_focused(window),
            }
        });

        // Paint background quads, selection highlights, link underlines, and positioned text runs
        let mut sel_color = palette.cursor;
        sel_color.a = 0.30;

        for (row_idx, row) in snapshot.rows.iter().enumerate() {
            let y = bounds.origin.y + line_height * (row_idx as f32);

            for &(start_col, end_col, bg) in &row.bg_spans {
                let x = bounds.origin.x + cell_width * (start_col as f32);
                let w = cell_width * ((end_col - start_col) as f32);
                window.paint_quad(fill(
                    Bounds::new(point(x, y), size(w, line_height)),
                    bg,
                ));
            }

            for &(start_col, end_col) in &row.sel_spans {
                let x = bounds.origin.x + cell_width * (start_col as f32);
                let w = cell_width * ((end_col - start_col) as f32);
                window.paint_quad(fill(
                    Bounds::new(point(x, y), size(w, line_height)),
                    sel_color,
                ));
            }

            for span in &row.keyword_spans {
                if span.end_col > span.start_col && span.end_col <= num_cols {
                    let x = bounds.origin.x + cell_width * (span.start_col as f32);
                    let w = cell_width * ((span.end_col - span.start_col) as f32);
                    window.paint_quad(fill(
                        Bounds::new(point(x, y), size(w, line_height)),
                        gpui::rgba(span.bg_rgba),
                    ));
                }
            }

            if let Some(((sr, sc), (er, ec))) = self.vi_selection {
                if row_idx >= sr && row_idx <= er {
                    let c_start = if row_idx == sr { sc } else { 0 };
                    let c_end = (if row_idx == er { ec } else { num_cols.saturating_sub(1) })
                        .min(num_cols.saturating_sub(1));
                    if c_end >= c_start {
                        let x = bounds.origin.x + cell_width * (c_start as f32);
                        let w = cell_width * ((c_end - c_start + 1) as f32);
                        window.paint_quad(fill(
                            Bounds::new(point(x, y), size(w, line_height)),
                            gpui::rgba(0xf59e0b44),
                        ));
                    }
                }
            }

            if let Some((vr, vc)) = self.vi_cursor {
                if vr == row_idx && vc < num_cols {
                    let x = bounds.origin.x + cell_width * (vc as f32);
                    window.paint_quad(fill(
                        Bounds::new(point(x, y), size(cell_width, line_height)),
                        gpui::rgba(0xfbbf2488),
                    ));
                }
            }

            for &(link_row, link_start, link_end) in &self.hovered_link {
                if link_row == row_idx && link_end > link_start {
                    let x = bounds.origin.x + cell_width * (link_start as f32);
                    let w = cell_width * ((link_end - link_start) as f32);
                    window.paint_quad(fill(
                        Bounds::new(point(x, y + line_height - px(2.0)), size(w, px(1.5))),
                        self.palette.accent,
                    ));
                }
            }

            for pr in &row.runs {
                let x = bounds.origin.x + cell_width * (pr.start_col as f32);
                let shaped = self.session.get_or_shape_run(
                    &font_family,
                    font_size,
                    pr.force_width,
                    &pr.text,
                    &pr.run,
                    window,
                );
                let _ = shaped.paint(
                    point(x, y),
                    line_height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }

        // Paint inline images (Sixel, iTerm2 OSC 1337, Kitty Graphics) clipped to terminal bounds
        let placements = self.session.image_placements();
        if !placements.is_empty() {
            let cw = f32::from(cell_width).max(1.0);
            let lh = f32::from(line_height).max(1.0);
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                for placement in placements {
                    let viewport_row = placement.line_index + snapshot.display_offset;
                    let avail_w = ((num_cols.saturating_sub(placement.col)) as f32).max(1.0) * cw;

                    let (w, h) = match (placement.cols, placement.rows) {
                        (Some(c), Some(r)) => ((c as f32 * cw).min(avail_w), r as f32 * lh),
                        (Some(c), None) => {
                            let w = (c as f32 * cw).min(avail_w);
                            let aspect = placement.height_px as f32 / (placement.width_px.max(1) as f32);
                            (w, w * aspect)
                        }
                        (None, Some(r)) => {
                            let h = r as f32 * lh;
                            let aspect = placement.width_px as f32 / (placement.height_px.max(1) as f32);
                            ((h * aspect).min(avail_w), h)
                        }
                        (None, None) => {
                            let nat_w = placement.width_px as f32;
                            let nat_h = placement.height_px as f32;
                            if nat_w > avail_w {
                                (avail_w, nat_h * (avail_w / nat_w))
                            } else {
                                (nat_w, nat_h)
                            }
                        }
                    };

                    let img_rows = (h / lh).ceil() as i64;
                    if viewport_row + img_rows <= 0 || viewport_row >= num_rows as i64 {
                        continue;
                    }

                    let img_x = bounds.origin.x + cell_width * (placement.col as f32);
                    let img_y = bounds.origin.y + line_height * (viewport_row as f32);
                    let img_bounds = Bounds::new(point(img_x, img_y), size(px(w), px(h)));
                    let _ = window.paint_image(
                        img_bounds,
                        img_bounds,
                        gpui::Corners::default(),
                        placement.render_image,
                        0,
                        false,
                    );
                }
            });
        }

        // Paint cursor & update cursor bounds for IME popup
        if snapshot.cursor_row >= 0 && (snapshot.cursor_row as usize) < num_rows {
            let cx_pos = bounds.origin.x + cell_width * (snapshot.cursor_col as f32);
            let cy_pos = bounds.origin.y + line_height * (snapshot.cursor_row as f32);
            let cursor_width = if snapshot.cursor_is_wide {
                cell_width * 2.0
            } else {
                cell_width
            };

            if let Some(ref preedit) = self.ime_preedit {
                let shaped = window.text_system().shape_line(
                    SharedString::from(preedit.clone()),
                    font_size,
                    &[TextRun {
                        len: preedit.len(),
                        font: font(font_family.clone()),
                        color: palette.foreground,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    }],
                    None,
                );
                let preedit_w = shaped.width.max(cell_width);
                let preedit_x = clamp_preedit_x(cx_pos, preedit_w, bounds);
                let preedit_rect =
                    Bounds::new(point(preedit_x, cy_pos), size(preedit_w, line_height));
                *self.cursor_bounds_out.lock() = Some(preedit_rect);

                window.paint_quad(fill(preedit_rect, palette.background));
                let _ = shaped.paint(
                    point(preedit_x, cy_pos),
                    line_height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
                window.paint_quad(fill(
                    Bounds::new(
                        point(preedit_x, cy_pos + line_height - px(2.0)),
                        size(preedit_w, px(1.5)),
                    ),
                    palette.cursor,
                ));
                let caret_x =
                    (preedit_x + preedit_w).min(bounds.origin.x + bounds.size.width - px(1.5));
                window.paint_quad(fill(
                    Bounds::new(point(caret_x, cy_pos), size(px(1.5), line_height)),
                    palette.cursor,
                ));
            } else {
                let cursor_rect =
                    Bounds::new(point(cx_pos, cy_pos), size(cursor_width, line_height));
                *self.cursor_bounds_out.lock() = Some(cursor_rect);

                let cursor_color = palette.cursor;
                match snapshot.cursor_shape {
                    CursorShape::Hidden => {}
                    CursorShape::Beam => {
                        window.paint_quad(fill(
                            Bounds::new(point(cx_pos, cy_pos), size(px(2.0), line_height)),
                            cursor_color,
                        ));
                    }
                    CursorShape::Underline => {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(cx_pos, cy_pos + line_height - px(2.0)),
                                size(cursor_width, px(2.0)),
                            ),
                            cursor_color,
                        ));
                    }
                    CursorShape::Block | CursorShape::HollowBlock => {
                        let mut color = cursor_color;
                        color.a = if snapshot.is_focused_cursor { 0.45 } else { 0.25 };
                        window.paint_quad(fill(cursor_rect, color));
                    }
                }
            }
        } else {
            *self.cursor_bounds_out.lock() = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_to_cell_right_edge_clamps_to_right_side() {
        let metrics = GridMetrics {
            bounds: Bounds::new(point(px(10.0), px(20.0)), size(px(800.0), px(480.0))),
            cell_width: px(10.0),
            line_height: px(20.0),
            cols: 80,
            rows: 24,
        };
        let (row, col, side) = metrics.pixel_to_cell(point(px(810.0), px(25.0)));
        assert_eq!(row, 0);
        assert_eq!(col, 79);
        assert_eq!(side, Side::Right);
    }

    #[test]
    fn clamp_preedit_x_keeps_text_within_terminal_bounds() {
        let bounds = Bounds::new(point(px(10.0), px(20.0)), size(px(200.0), px(100.0)));
        assert_eq!(clamp_preedit_x(px(50.0), px(40.0), bounds), px(50.0));
        assert_eq!(clamp_preedit_x(px(195.0), px(40.0), bounds), px(170.0));
        assert_eq!(clamp_preedit_x(px(195.0), px(250.0), bounds), px(10.0));
    }

    #[test]
    fn tui_symbols_batch_while_diacritics_and_pua_stay_individual() {
        assert!(is_batchable_tui_symbol('─'));
        assert!(is_batchable_tui_symbol('│'));
        assert!(is_batchable_tui_symbol('▀'));
        assert!(is_batchable_tui_symbol('⣿'));
        assert!(!is_batchable_tui_symbol('ệ'));
        assert!(!is_batchable_tui_symbol('中'));
        assert!(!is_batchable_tui_symbol('\u{E0B0}'));
    }
}
