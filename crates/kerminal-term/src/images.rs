// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use flate2::read::ZlibDecoder;
use gpui::RenderImage;
use smallvec::smallvec;
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

const MAX_PLACEMENTS: usize = 64;
const MAX_PAYLOAD_BYTES: usize = 32 * 1024 * 1024;

/// A decoded inline image placed at a terminal grid coordinate.
#[derive(Clone)]
pub struct PlacedImage {
    pub id: u32,
    pub render_image: Arc<RenderImage>,
    pub width_px: u32,
    pub height_px: u32,
    pub col: usize,
    /// Line index relative to live screen top (`0`); negative values sit in scrollback history.
    pub line_index: i64,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

/// Decoded image payload ready to be placed on the terminal grid.
#[derive(Clone)]
pub struct DecodedInlineImage {
    pub render_image: Arc<RenderImage>,
    pub width_px: u32,
    pub height_px: u32,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

/// Action produced by processing an inline image escape sequence.
pub enum InlineImageOutcome {
    Place {
        image: DecodedInlineImage,
        kitty_id: Option<u32>,
    },
    PlaceCached {
        kitty_id: u32,
        cols: Option<u16>,
        rows: Option<u16>,
    },
    CacheOnly {
        kitty_id: u32,
        image: DecodedInlineImage,
    },
    DeleteAll,
    DeleteById(u32),
    None,
}

/// Per-session store of placed inline images and cached Kitty image transmissions.
#[derive(Default)]
pub struct InlineImageStore {
    placements: Vec<PlacedImage>,
    kitty_cache: HashMap<u32, (Arc<RenderImage>, u32, u32)>,
    next_id: u32,
}

impl InlineImageStore {
    pub fn place(
        &mut self,
        image: DecodedInlineImage,
        col: usize,
        line_index: i64,
        kitty_id: Option<u32>,
    ) {
        let id = kitty_id.unwrap_or_else(|| {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            self.next_id
        });
        if self.placements.len() >= MAX_PLACEMENTS {
            self.placements.remove(0);
        }
        self.placements.push(PlacedImage {
            id,
            render_image: image.render_image,
            width_px: image.width_px,
            height_px: image.height_px,
            col,
            line_index,
            cols: image.cols,
            rows: image.rows,
        });
    }

    pub fn cache_kitty(&mut self, kitty_id: u32, image: &DecodedInlineImage) {
        if self.kitty_cache.len() >= MAX_PLACEMENTS {
            if let Some(&oldest_key) = self.kitty_cache.keys().next() {
                self.kitty_cache.remove(&oldest_key);
            }
        }
        self.kitty_cache.insert(
            kitty_id,
            (image.render_image.clone(), image.width_px, image.height_px),
        );
    }

    pub fn place_cached_kitty(
        &mut self,
        kitty_id: u32,
        col: usize,
        line_index: i64,
        cols: Option<u16>,
        rows: Option<u16>,
    ) -> Option<(u32, u32)> {
        let (render_image, width_px, height_px) = self.kitty_cache.get(&kitty_id)?.clone();
        self.place(
            DecodedInlineImage {
                render_image,
                width_px,
                height_px,
                cols,
                rows,
            },
            col,
            line_index,
            Some(kitty_id),
        );
        Some((width_px, height_px))
    }

    /// Shifts all placed images upward when the terminal scrolls into history.
    pub fn scroll_up(&mut self, delta: usize) {
        if delta == 0 || self.placements.is_empty() {
            return;
        }
        let delta_i = delta as i64;
        for p in &mut self.placements {
            p.line_index -= delta_i;
        }
        self.placements.retain(|p| p.line_index > -10_000);
    }

    pub fn delete_all(&mut self) {
        self.placements.clear();
        self.kitty_cache.clear();
    }

    pub fn delete_by_id(&mut self, id: u32) {
        self.placements.retain(|p| p.id != id);
        self.kitty_cache.remove(&id);
    }

    pub fn placements(&self) -> &[PlacedImage] {
        &self.placements
    }
}

/// Converts RGBA8 pixel data into a GPUI `RenderImage` (which expects BGRA channel order).
pub fn rgba_to_render_image(
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> Option<Arc<RenderImage>> {
    if width == 0 || height == 0 {
        return None;
    }
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if rgba.len() != expected {
        return None;
    }
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(width, height, rgba)?;
    Some(Arc::new(RenderImage::new(smallvec![image::Frame::new(img)])))
}

fn decode_encoded_image_bytes(bytes: &[u8]) -> Option<(Arc<RenderImage>, u32, u32)> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let render_image = rgba_to_render_image(w, h, rgba.into_raw())?;
    Some((render_image, w, h))
}

/// Decodes a Sixel DCS payload (`ESC P ... q <data> ESC \`) into `(width, height, rgba)`.
/// Supports palette definitions (`#id;2;r;g;b`), RLE (`!count char`), CR (`$`), and LF (`-`).
fn decode_sixel(payload: &str) -> Option<(u32, u32, Vec<u8>)> {
    let q_idx = payload.find('q')?;
    let mut data = &payload[q_idx + 1..];
    if let Some(end) = data.find("\x1b\\") {
        data = &data[..end];
    }
    data = data.trim_end_matches('\x07');

    let mut palette: HashMap<u16, [u8; 4]> = HashMap::new();
    palette.insert(0, [0, 0, 0, 255]);
    palette.insert(1, [205, 49, 49, 255]);
    palette.insert(2, [13, 188, 121, 255]);
    palette.insert(3, [229, 229, 16, 255]);
    palette.insert(4, [36, 114, 200, 255]);
    palette.insert(5, [188, 63, 188, 255]);
    palette.insert(6, [17, 168, 205, 255]);
    palette.insert(7, [229, 229, 229, 255]);

    let bytes = data.as_bytes();
    let mut i = 0;
    let mut active_color: [u8; 4] = [229, 229, 229, 255];
    let mut x: usize = 0;
    let mut y_band: usize = 0;
    let mut max_w: usize = 0;
    let mut max_h: usize = 0;
    let mut pixels: HashMap<(usize, usize), [u8; 4]> = HashMap::new();

    let parse_num = |bytes: &[u8], idx: &mut usize| -> Option<u32> {
        let start = *idx;
        while *idx < bytes.len() && bytes[*idx].is_ascii_digit() {
            *idx += 1;
        }
        if *idx == start {
            None
        } else {
            std::str::from_utf8(&bytes[start..*idx]).ok()?.parse().ok()
        }
    };

    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b';') {
                    i += 1;
                }
            }
            b'#' => {
                i += 1;
                if let Some(id) = parse_num(bytes, &mut i) {
                    let id = id as u16;
                    if i < bytes.len() && bytes[i] == b';' {
                        i += 1;
                        let space = parse_num(bytes, &mut i).unwrap_or(2);
                        let mut p = [0u32; 3];
                        for slot in &mut p {
                            if i < bytes.len() && bytes[i] == b';' {
                                i += 1;
                            }
                            *slot = parse_num(bytes, &mut i).unwrap_or(0);
                        }
                        if space == 2 {
                            let rgba = [
                                ((p[0].min(100) * 255) / 100) as u8,
                                ((p[1].min(100) * 255) / 100) as u8,
                                ((p[2].min(100) * 255) / 100) as u8,
                                255,
                            ];
                            palette.insert(id, rgba);
                        }
                    }
                    active_color = *palette.get(&id).unwrap_or(&[255, 255, 255, 255]);
                }
            }
            b'!' => {
                i += 1;
                let count = parse_num(bytes, &mut i).unwrap_or(1).min(4096) as usize;
                if i < bytes.len() && (0x3F..=0x7E).contains(&bytes[i]) {
                    let bits = bytes[i] - 0x3F;
                    i += 1;
                    for _ in 0..count {
                        for bit in 0..6 {
                            if (bits & (1 << bit)) != 0 {
                                pixels.insert((x, y_band + bit), active_color);
                                max_h = max_h.max(y_band + bit + 1);
                            }
                        }
                        x += 1;
                        max_w = max_w.max(x);
                    }
                }
            }
            b'$' => {
                x = 0;
                i += 1;
            }
            b'-' => {
                x = 0;
                y_band += 6;
                i += 1;
            }
            c if (0x3F..=0x7E).contains(&c) => {
                let bits = c - 0x3F;
                for bit in 0..6 {
                    if (bits & (1 << bit)) != 0 {
                        pixels.insert((x, y_band + bit), active_color);
                        max_h = max_h.max(y_band + bit + 1);
                    }
                }
                x += 1;
                max_w = max_w.max(x);
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    if max_w == 0 || max_h == 0 {
        return None;
    }

    let mut rgba = vec![0u8; max_w * max_h * 4];
    for ((px_x, px_y), color) in pixels {
        let offset = (px_y * max_w + px_x) * 4;
        rgba[offset..offset + 4].copy_from_slice(&color);
    }

    Some((max_w as u32, max_h as u32, rgba))
}

/// Decodes a Sixel DCS payload (`ESC P ... q <data> ESC \`).
pub fn decode_sixel_inline(payload: &[u8]) -> Option<DecodedInlineImage> {
    let text = std::str::from_utf8(payload).ok()?;
    let (width, height, rgba) = decode_sixel(text)?;
    let render_image = rgba_to_render_image(width, height, rgba)?;
    Some(DecodedInlineImage {
        render_image,
        width_px: width,
        height_px: height,
        cols: None,
        rows: None,
    })
}

/// Decodes an iTerm2 `OSC 1337;File=<params>:<base64>` payload.
pub fn decode_iterm2_inline(payload: &[u8]) -> Option<DecodedInlineImage> {
    let text = std::str::from_utf8(payload).ok()?;
    let rest = text.strip_prefix("1337;File=")?;
    let (params_str, b64_str) = rest.split_once(':')?;

    let mut inline = false;
    let mut cols = None;
    let mut rows = None;

    for kv in params_str.split(';') {
        if let Some((k, v)) = kv.split_once('=') {
            match k.trim() {
                "inline" => inline = v.trim() == "1",
                "width" => {
                    let v = v.trim();
                    if !v.ends_with("px") && !v.ends_with('%') && v != "auto" {
                        cols = v.parse::<u16>().ok().filter(|&n| n > 0);
                    }
                }
                "height" => {
                    let v = v.trim();
                    if !v.ends_with("px") && !v.ends_with('%') && v != "auto" {
                        rows = v.parse::<u16>().ok().filter(|&n| n > 0);
                    }
                }
                _ => {}
            }
        }
    }

    if !inline {
        return None;
    }

    let cleaned: String = b64_str.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let raw_bytes = BASE64.decode(cleaned.as_bytes()).ok()?;
    let (render_image, width_px, height_px) = decode_encoded_image_bytes(&raw_bytes)?;
    Some(DecodedInlineImage {
        render_image,
        width_px,
        height_px,
        cols,
        rows,
    })
}

/// Stateful decoder for Kitty Graphics Protocol (`APC G ... ST`), handling chunked transfers.
#[derive(Default)]
pub struct KittyDecoder {
    pending_params: Option<HashMap<String, String>>,
    pending_b64: Vec<u8>,
}

impl KittyDecoder {
    pub fn process(&mut self, payload: &[u8]) -> (InlineImageOutcome, Option<String>) {
        let text = match std::str::from_utf8(payload) {
            Ok(s) => s,
            Err(_) => return (InlineImageOutcome::None, None),
        };
        let body = match text.strip_prefix('G') {
            Some(b) => b,
            None => return (InlineImageOutcome::None, None),
        };

        let (ctrl_str, data_str) = body.split_once(';').unwrap_or((body, ""));
        let mut params = HashMap::new();
        for pair in ctrl_str.split(',') {
            if let Some((k, v)) = pair.split_once('=') {
                params.insert(k.trim().to_string(), v.trim().to_string());
            }
        }

        let more = params.get("m").map(|s| s == "1").unwrap_or(false);
        if more {
            if self.pending_params.is_none() {
                self.pending_params = Some(params);
            }
            if self.pending_b64.len() + data_str.len() <= MAX_PAYLOAD_BYTES {
                self.pending_b64.extend_from_slice(data_str.as_bytes());
            }
            return (InlineImageOutcome::None, None);
        }

        let (final_params, b64_bytes) = if let Some(initial) = self.pending_params.take() {
            let mut combined = std::mem::take(&mut self.pending_b64);
            combined.extend_from_slice(data_str.as_bytes());
            (initial, combined)
        } else {
            (params, data_str.as_bytes().to_vec())
        };

        let action = final_params.get("a").map(String::as_str).unwrap_or("T");
        let kitty_id = final_params.get("i").and_then(|s| s.parse::<u32>().ok());
        let quiet = final_params
            .get("q")
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(0);
        let cols = final_params
            .get("c")
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|&n| n > 0);
        let rows = final_params
            .get("r")
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|&n| n > 0);

        let make_resp = |id: Option<u32>, ok: bool, msg: &str| -> Option<String> {
            if quiet >= 2 || (ok && quiet == 1) {
                return None;
            }
            let id_part = id.map(|n| format!("i={n}")).unwrap_or_default();
            if ok {
                Some(format!("\x1b_G{id_part};OK\x1b\\"))
            } else {
                Some(format!("\x1b_G{id_part};{msg}\x1b\\"))
            }
        };

        if action == "d" {
            let d = final_params.get("d").map(String::as_str).unwrap_or("a");
            return match d {
                "i" | "I" => {
                    if let Some(id) = kitty_id {
                        (InlineImageOutcome::DeleteById(id), None)
                    } else {
                        (InlineImageOutcome::None, None)
                    }
                }
                _ => (InlineImageOutcome::DeleteAll, None),
            };
        }

        if action == "p" {
            if let Some(id) = kitty_id {
                return (
                    InlineImageOutcome::PlaceCached {
                        kitty_id: id,
                        cols,
                        rows,
                    },
                    make_resp(Some(id), true, ""),
                );
            }
            return (
                InlineImageOutcome::None,
                make_resp(None, false, "ENOENT:missing image id"),
            );
        }

        let cleaned: Vec<u8> = b64_bytes
            .into_iter()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        let mut raw = match BASE64.decode(&cleaned) {
            Ok(b) => b,
            Err(_) => {
                return (
                    InlineImageOutcome::None,
                    make_resp(kitty_id, false, "EINVAL:invalid base64"),
                )
            }
        };

        if final_params.get("o").map(String::as_str) == Some("z") {
            let mut decoder = ZlibDecoder::new(&raw[..]);
            let mut decompressed = Vec::new();
            if decoder.read_to_end(&mut decompressed).is_err() {
                return (
                    InlineImageOutcome::None,
                    make_resp(kitty_id, false, "EINVAL:zlib inflate failed"),
                );
            }
            raw = decompressed;
        }

        let format = final_params
            .get("f")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(32);

        let decoded = match format {
            100 => decode_encoded_image_bytes(&raw),
            32 => {
                let w = final_params.get("s").and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                let h = final_params.get("v").and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                rgba_to_render_image(w, h, raw).map(|ri| (ri, w, h))
            }
            24 => {
                let w = final_params.get("s").and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                let h = final_params.get("v").and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                let expected_rgb = (w as usize).saturating_mul(h as usize).saturating_mul(3);
                if raw.len() == expected_rgb {
                    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
                    for px in raw.chunks_exact(3) {
                        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                    rgba_to_render_image(w, h, rgba).map(|ri| (ri, w, h))
                } else {
                    None
                }
            }
            _ => None,
        };

        let Some((render_image, width_px, height_px)) = decoded else {
            return (
                InlineImageOutcome::None,
                make_resp(kitty_id, false, "EINVAL:unsupported image format"),
            );
        };

        if action == "q" {
            return (InlineImageOutcome::None, make_resp(kitty_id, true, ""));
        }

        let inline = DecodedInlineImage {
            render_image,
            width_px,
            height_px,
            cols,
            rows,
        };

        let resp = make_resp(kitty_id, true, "");
        if action == "t" {
            if let Some(id) = kitty_id {
                (InlineImageOutcome::CacheOnly { kitty_id: id, image: inline }, resp)
            } else {
                (InlineImageOutcome::None, resp)
            }
        } else {
            (
                InlineImageOutcome::Place {
                    image: inline,
                    kitty_id,
                },
                resp,
            )
        }
    }
}

/// Chunk emitted by `ImageStreamScanner`.
pub enum StreamChunk<'a> {
    Text(&'a [u8]),
    Sixel(Vec<u8>),
    ITerm2(Vec<u8>),
    Kitty(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScanState {
    Normal,
    AfterEsc,
    /// `ESC P ...` waiting to determine if Sixel (`q` param) or other DCS.
    DcsHead,
    /// Active Sixel DCS payload until `ESC \` or `BEL`.
    DcsSixel,
    /// `ESC ] ...` waiting to determine if `1337;File=` or normal OSC.
    OscHead,
    /// Active iTerm2 inline image payload until `BEL` or `ESC \`.
    OscITerm2,
    /// `ESC _ ...` waiting to determine if Kitty (`G`) or other APC.
    ApcHead,
    /// Active Kitty APC payload until `ESC \`.
    ApcKitty,
}

/// Zero-overhead stream interceptor that splits Sixel, iTerm2, and Kitty image sequences
/// out of incoming PTY/SSH byte streams before `alacritty_terminal` parses them.
pub struct ImageStreamScanner {
    state: ScanState,
    buf: Vec<u8>,
    saw_esc_in_seq: bool,
}

impl Default for ImageStreamScanner {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageStreamScanner {
    pub fn new() -> Self {
        Self {
            state: ScanState::Normal,
            buf: Vec::new(),
            saw_esc_in_seq: false,
        }
    }

    pub fn scan<F>(&mut self, data: &[u8], mut emit: F)
    where
        F: FnMut(StreamChunk<'_>),
    {
        if self.state == ScanState::Normal && !data.contains(&0x1b) {
            emit(StreamChunk::Text(data));
            return;
        }

        let mut text_start = 0usize;
        let mut i = 0usize;

        while i < data.len() {
            let b = data[i];
            match self.state {
                ScanState::Normal => {
                    if b == 0x1b {
                        if i > text_start {
                            emit(StreamChunk::Text(&data[text_start..i]));
                        }
                        self.state = ScanState::AfterEsc;
                    }
                    i += 1;
                }
                ScanState::AfterEsc => {
                    match b {
                        b'P' => {
                            self.buf.clear();
                            self.buf.push(0x1b);
                            self.buf.push(b'P');
                            self.state = ScanState::DcsHead;
                        }
                        b']' => {
                            self.buf.clear();
                            self.buf.push(0x1b);
                            self.buf.push(b']');
                            self.state = ScanState::OscHead;
                        }
                        b'_' => {
                            self.buf.clear();
                            self.buf.push(0x1b);
                            self.buf.push(b'_');
                            self.state = ScanState::ApcHead;
                        }
                        _ => {
                            let esc_pair = [0x1b, b];
                            emit(StreamChunk::Text(&esc_pair));
                            self.state = ScanState::Normal;
                            text_start = i + 1;
                        }
                    }
                    i += 1;
                }
                ScanState::DcsHead => {
                    self.buf.push(b);
                    if b == b'q' {
                        // Strip leading ESC P for decode_sixel
                        self.buf.drain(..2);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::DcsSixel;
                    } else if !(b.is_ascii_digit() || b == b';' || b == b'?')
                        || self.buf.len() > 64
                    {
                        let raw = std::mem::take(&mut self.buf);
                        emit(StreamChunk::Text(&raw));
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                    }
                    i += 1;
                }
                ScanState::DcsSixel => {
                    if self.saw_esc_in_seq && b == b'\\' {
                        self.buf.push(b);
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::Sixel(payload));
                    } else if b == 0x07 {
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::Sixel(payload));
                    } else {
                        self.saw_esc_in_seq = b == 0x1b;
                        if self.buf.len() < MAX_PAYLOAD_BYTES {
                            self.buf.push(b);
                        }
                    }
                    i += 1;
                }
                ScanState::OscHead => {
                    self.buf.push(b);
                    let after_prefix = &self.buf[2..];
                    const PREFIX: &[u8] = b"1337;File=";
                    if after_prefix == PREFIX {
                        self.buf.drain(..2);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::OscITerm2;
                    } else if !PREFIX.starts_with(after_prefix) || b == 0x07 {
                        let raw = std::mem::take(&mut self.buf);
                        emit(StreamChunk::Text(&raw));
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                    }
                    i += 1;
                }
                ScanState::OscITerm2 => {
                    if b == 0x07 {
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::ITerm2(payload));
                    } else if self.saw_esc_in_seq && b == b'\\' {
                        self.buf.pop(); // remove trailing ESC
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::ITerm2(payload));
                    } else {
                        self.saw_esc_in_seq = b == 0x1b;
                        if self.buf.len() < MAX_PAYLOAD_BYTES {
                            self.buf.push(b);
                        }
                    }
                    i += 1;
                }
                ScanState::ApcHead => {
                    self.buf.push(b);
                    if b == b'G' {
                        self.buf.drain(..2);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::ApcKitty;
                    } else {
                        let raw = std::mem::take(&mut self.buf);
                        emit(StreamChunk::Text(&raw));
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                    }
                    i += 1;
                }
                ScanState::ApcKitty => {
                    if self.saw_esc_in_seq && b == b'\\' {
                        self.buf.pop(); // remove trailing ESC
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::Kitty(payload));
                    } else {
                        self.saw_esc_in_seq = b == 0x1b;
                        if self.buf.len() < MAX_PAYLOAD_BYTES {
                            self.buf.push(b);
                        }
                    }
                    i += 1;
                }
            }
        }

        if self.state == ScanState::Normal && text_start < data.len() {
            emit(StreamChunk::Text(&data[text_start..]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    #[test]
    fn decodes_simple_sixel_band() {
        let payload = "\x1bPq#0;2;100;0;0!3~\x1b\\";
        let (width, height, rgba) = decode_sixel(payload).expect("should decode valid sixel");
        assert_eq!(width, 3);
        assert_eq!(height, 6);
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn scanner_fast_path_and_non_image_osc_passthrough() {
        let mut scanner = ImageStreamScanner::new();
        let mut out = Vec::new();

        scanner.scan(b"hello world\r\n", |chunk| match chunk {
            StreamChunk::Text(b) => out.extend_from_slice(b),
            _ => panic!("unexpected image chunk"),
        });
        assert_eq!(out, b"hello world\r\n");

        out.clear();
        scanner.scan(b"\x1b]0;my-title\x07after", |chunk| match chunk {
            StreamChunk::Text(b) => out.extend_from_slice(b),
            _ => panic!("unexpected image chunk"),
        });
        assert_eq!(out, b"\x1b]0;my-title\x07after");
    }

    #[test]
    fn scanner_handles_split_sixel_chunks() {
        let mut scanner = ImageStreamScanner::new();
        let mut text = Vec::new();
        let mut sixels = Vec::new();

        let full = b"pre\x1bPq#0;2;100;0;0#0~!\x1b\\post";
        let (a, b) = full.split_at(10);

        for chunk_in in [a, b] {
            scanner.scan(chunk_in, |chunk| match chunk {
                StreamChunk::Text(t) => text.extend_from_slice(t),
                StreamChunk::Sixel(s) => sixels.push(s),
                _ => {}
            });
        }

        assert_eq!(text, b"prepost");
        assert_eq!(sixels.len(), 1);
        let decoded = decode_sixel_inline(&sixels[0]).expect("valid sixel");
        assert_eq!(decoded.width_px, 1);
        assert_eq!(decoded.height_px, 6);
    }

    #[test]
    fn iterm2_osc_1337_decodes_png() {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();
        let b64 = BASE64.encode(&png_bytes);
        let seq = format!("\x1b]1337;File=inline=1;width=4:{b64}\x07");

        let mut scanner = ImageStreamScanner::new();
        let mut decoded = None;
        scanner.scan(seq.as_bytes(), |chunk| {
            if let StreamChunk::ITerm2(payload) = chunk {
                decoded = decode_iterm2_inline(&payload);
            }
        });

        let img_out = decoded.expect("decoded iTerm2 PNG");
        assert_eq!(img_out.width_px, 2);
        assert_eq!(img_out.height_px, 2);
        assert_eq!(img_out.cols, Some(4));
    }

    #[test]
    fn kitty_query_chunked_zlib_and_delete() {
        let mut decoder = KittyDecoder::default();
        let (outcome, resp) = decoder.process(b"Ga=q,i=42,s=1,v=1,f=32;AAAAAA==");
        assert!(matches!(outcome, InlineImageOutcome::None));
        assert_eq!(resp.as_deref(), Some("\x1b_Gi=42;OK\x1b\\"));

        let rgba = [10u8, 20, 30, 255, 40, 50, 60, 255];
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&rgba).unwrap();
        let compressed = enc.finish().unwrap();
        let b64 = BASE64.encode(&compressed);
        let (b1, b2) = b64.split_at(b64.len() / 2);

        let (o1, r1) = decoder.process(format!("Ga=T,f=32,o=z,s=2,v=1,i=7,m=1;{b1}").as_bytes());
        assert!(matches!(o1, InlineImageOutcome::None));
        assert!(r1.is_none());

        let (o2, r2) = decoder.process(format!("Gm=0;{b2}").as_bytes());
        assert_eq!(r2.as_deref(), Some("\x1b_Gi=7;OK\x1b\\"));
        match o2 {
            InlineImageOutcome::Place { image, kitty_id } => {
                assert_eq!(kitty_id, Some(7));
                assert_eq!(image.width_px, 2);
                assert_eq!(image.height_px, 1);
            }
            _ => panic!("expected Place outcome"),
        }

        let (o3, _) = decoder.process(b"Ga=d,d=i,i=7");
        assert!(matches!(o3, InlineImageOutcome::DeleteById(7)));
    }
}
