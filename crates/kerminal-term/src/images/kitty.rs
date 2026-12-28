// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{
    decode_encoded_image_bytes, rgba_to_render_image, DecodedInlineImage, InlineImageOutcome,
    MAX_DECOMPRESSED_BYTES, MAX_PAYLOAD_BYTES,
};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use flate2::read::ZlibDecoder;
use std::collections::HashMap;
use std::io::Read;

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

        let make_resp = |id: Option<u32>, ok: bool, msg: &str, quiet: u8| -> Option<String> {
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

        let more = params.get("m").map(|s| s == "1").unwrap_or(false);
        if more {
            if self.pending_params.is_none() {
                self.pending_params = Some(params);
            }
            if self.pending_b64.len().saturating_add(data_str.len()) <= MAX_PAYLOAD_BYTES {
                self.pending_b64.extend_from_slice(data_str.as_bytes());
            }
            return (InlineImageOutcome::None, None);
        }

        let (final_params, b64_bytes) = if let Some(initial) = self.pending_params.take() {
            let mut combined = std::mem::take(&mut self.pending_b64);
            if combined.len().saturating_add(data_str.len()) > MAX_PAYLOAD_BYTES {
                let kitty_id = initial.get("i").and_then(|s| s.parse::<u32>().ok());
                let quiet = initial
                    .get("q")
                    .and_then(|s| s.parse::<u8>().ok())
                    .unwrap_or(0);
                return (
                    InlineImageOutcome::None,
                    make_resp(kitty_id, false, "EFBIG:payload too large", quiet),
                );
            }
            combined.extend_from_slice(data_str.as_bytes());
            (initial, combined)
        } else {
            if data_str.len() > MAX_PAYLOAD_BYTES {
                let kitty_id = params.get("i").and_then(|s| s.parse::<u32>().ok());
                let quiet = params
                    .get("q")
                    .and_then(|s| s.parse::<u8>().ok())
                    .unwrap_or(0);
                return (
                    InlineImageOutcome::None,
                    make_resp(kitty_id, false, "EFBIG:payload too large", quiet),
                );
            }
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
                    make_resp(Some(id), true, "", quiet),
                );
            }
            return (
                InlineImageOutcome::None,
                make_resp(None, false, "ENOENT:missing image id", quiet),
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
                    make_resp(kitty_id, false, "EINVAL:invalid base64", quiet),
                )
            }
        };

        if final_params.get("o").map(String::as_str) == Some("z") {
            let decoder = ZlibDecoder::new(&raw[..]);
            let mut decompressed = Vec::new();
            if decoder
                .take(MAX_DECOMPRESSED_BYTES as u64 + 1)
                .read_to_end(&mut decompressed)
                .is_err()
                || decompressed.len() > MAX_DECOMPRESSED_BYTES
            {
                return (
                    InlineImageOutcome::None,
                    make_resp(kitty_id, false, "EINVAL:zlib inflate failed", quiet),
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
                let px_count = (w as usize).checked_mul(h as usize);
                let expected_rgb = px_count.and_then(|p| p.checked_mul(3));
                let cap_rgba = px_count.and_then(|p| p.checked_mul(4));
                match (expected_rgb, cap_rgba) {
                    (Some(expected), Some(cap)) if raw.len() == expected => {
                        let mut rgba = Vec::with_capacity(cap);
                        for px in raw.as_chunks::<3>().0 {
                            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                        }
                        rgba_to_render_image(w, h, rgba).map(|ri| (ri, w, h))
                    }
                    _ => None,
                }
            }
            _ => None,
        };

        let Some((render_image, width_px, height_px)) = decoded else {
            return (
                InlineImageOutcome::None,
                make_resp(kitty_id, false, "EINVAL:unsupported image format", quiet),
            );
        };

        if action == "q" {
            return (InlineImageOutcome::None, make_resp(kitty_id, true, "", quiet));
        }

        let inline = DecodedInlineImage {
            render_image,
            width_px,
            height_px,
            cols,
            rows,
        };

        let resp = make_resp(kitty_id, true, "", quiet);
        if action == "t" {
            if let Some(id) = kitty_id {
                (
                    InlineImageOutcome::CacheOnly {
                        kitty_id: id,
                        image: inline,
                    },
                    resp,
                )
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
