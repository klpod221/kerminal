// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{decode_encoded_image_bytes, DecodedInlineImage};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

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
