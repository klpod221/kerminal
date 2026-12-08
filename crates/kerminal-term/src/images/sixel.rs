// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{rgba_to_render_image, DecodedInlineImage, MAX_IMAGE_DIM};
use std::collections::HashMap;

/// Decodes a Sixel DCS payload (`ESC P ... q <data> ESC \`) into `(width, height, rgba)`.
/// Supports palette definitions (`#id;2;r;g;b`), RLE (`!count char`), CR (`$`), and LF (`-`).
pub(crate) fn decode_sixel(payload: &str) -> Option<(u32, u32, Vec<u8>)> {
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
    let max_dim = MAX_IMAGE_DIM as usize;
    let mut i = 0;
    let mut active_color: [u8; 4] = [229, 229, 229, 255];
    let mut x: usize = 0;
    let mut y_band: usize = 0;
    let mut max_w: usize = 0;
    let mut max_h: usize = 0;
    let mut rows: Vec<Vec<[u8; 4]>> = Vec::new();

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

    let mut set_pixel = |px_x: usize, px_y: usize, color: [u8; 4]| {
        if px_x >= max_dim || px_y >= max_dim {
            return;
        }
        if rows.len() <= px_y {
            rows.resize_with(px_y + 1, Vec::new);
        }
        let row = &mut rows[px_y];
        if row.len() <= px_x {
            row.resize(px_x + 1, [0, 0, 0, 0]);
        }
        row[px_x] = color;
        max_w = max_w.max(px_x + 1);
        max_h = max_h.max(px_y + 1);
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
                let count = parse_num(bytes, &mut i)
                    .unwrap_or(1)
                    .min(MAX_IMAGE_DIM) as usize;
                if i < bytes.len() && (0x3F..=0x7E).contains(&bytes[i]) {
                    let bits = bytes[i] - 0x3F;
                    i += 1;
                    let limit = count.min(max_dim.saturating_sub(x));
                    for _ in 0..limit {
                        for bit in 0..6 {
                            if (bits & (1 << bit)) != 0 {
                                set_pixel(x, y_band + bit, active_color);
                            }
                        }
                        x += 1;
                    }
                }
            }
            b'$' => {
                x = 0;
                i += 1;
            }
            b'-' => {
                x = 0;
                y_band = y_band.saturating_add(6);
                i += 1;
            }
            c if (0x3F..=0x7E).contains(&c) => {
                let bits = c - 0x3F;
                if x < max_dim {
                    for bit in 0..6 {
                        if (bits & (1 << bit)) != 0 {
                            set_pixel(x, y_band + bit, active_color);
                        }
                    }
                    x += 1;
                }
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

    let total_bytes = max_w.checked_mul(max_h)?.checked_mul(4)?;
    let mut rgba = vec![0u8; total_bytes];
    for (py, row) in rows.into_iter().enumerate() {
        if py >= max_h {
            break;
        }
        for (px, color) in row.into_iter().enumerate() {
            if px >= max_w {
                break;
            }
            if color[3] != 0 {
                let offset = (py * max_w + px) * 4;
                rgba[offset..offset + 4].copy_from_slice(&color);
            }
        }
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
