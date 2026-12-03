// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(dead_code)]

use std::collections::HashMap;

/// Decoded RGBA image extracted from a Sixel escape sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSixel {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decodes a Sixel DCS payload (`ESC P ... q <data> ESC \`) into an RGBA buffer.
/// Supports palette definitions (`#id;2;r;g;b`), RLE (`!count char`), CR (`$`), and LF (`-`).
pub fn decode_sixel(payload: &str) -> Option<DecodedSixel> {
    let q_idx = payload.find('q')?;
    let mut data = &payload[q_idx + 1..];
    if let Some(end) = data.find("\x1b\\") {
        data = &data[..end];
    }
    data = data.trim_end_matches('\x07');

    // Default VGA-like palette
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
                // Raster attributes "Pan;Pad;Ph;Pv — skip parameters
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

    Some(DecodedSixel {
        width: max_w as u32,
        height: max_h as u32,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_simple_sixel_band() {
        let payload = "\x1bPq#0;2;100;0;0!3~\x1b\\";
        let decoded = decode_sixel(payload).expect("should decode valid sixel");
        assert_eq!(decoded.width, 3);
        assert_eq!(decoded.height, 6);
        assert_eq!(&decoded.rgba[0..4], &[255, 0, 0, 255]);
    }
}
