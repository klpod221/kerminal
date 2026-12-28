// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod iterm2;
pub mod kitty;
pub mod scanner;
pub mod sixel;
pub mod store;

pub use iterm2::decode_iterm2_inline;
pub use kitty::KittyDecoder;
pub use scanner::{ImageStreamScanner, StreamChunk};
pub use sixel::decode_sixel_inline;
pub use store::{DecodedInlineImage, InlineImageOutcome, InlineImageStore, PlacedImage};

use gpui::RenderImage;
use image::Limits;
use smallvec::smallvec;
use std::io::Cursor;
use std::sync::Arc;

pub(crate) const MAX_PLACEMENTS: usize = 64;
pub(crate) const MAX_PAYLOAD_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_IMAGE_DIM: u32 = 4096;
pub(crate) const MAX_STORE_BYTES: usize = 128 * 1024 * 1024;

/// Converts RGBA8 pixel data into a GPUI `RenderImage` (which expects BGRA channel order).
pub fn rgba_to_render_image(
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> Option<Arc<RenderImage>> {
    if width == 0 || height == 0 || width > MAX_IMAGE_DIM || height > MAX_IMAGE_DIM {
        return None;
    }
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if rgba.len() != expected {
        return None;
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(width, height, rgba)?;
    Some(Arc::new(RenderImage::new(smallvec![image::Frame::new(img)])))
}

pub(crate) fn decode_encoded_image_bytes(bytes: &[u8]) -> Option<(Arc<RenderImage>, u32, u32)> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIM);
    limits.max_image_height = Some(MAX_IMAGE_DIM);
    limits.max_alloc = Some(MAX_DECOMPRESSED_BYTES as u64);
    reader.limits(limits);

    let dyn_img = reader.decode().ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let render_image = rgba_to_render_image(w, h, rgba.into_raw())?;
    Some((render_image, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use base64::Engine;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    #[test]
    fn decodes_simple_sixel_band() {
        let payload = "\x1bPq#0;2;100;0;0!3~\x1b\\";
        let (width, height, rgba) = sixel::decode_sixel(payload).expect("should decode valid sixel");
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
    fn scanner_aborts_on_can_and_sub() {
        let mut scanner = ImageStreamScanner::new();
        let mut text = Vec::new();
        let mut images = 0usize;

        scanner.scan(b"pre\x1bPq#0~!\x18after", |chunk| match chunk {
            StreamChunk::Text(t) => text.extend_from_slice(t),
            _ => images += 1,
        });
        assert_eq!(images, 0);
        assert_eq!(text, b"preafter");

        text.clear();
        scanner.scan(b"\x1b_Gi=1;AAAA\x1aok", |chunk| match chunk {
            StreamChunk::Text(t) => text.extend_from_slice(t),
            _ => images += 1,
        });
        assert_eq!(images, 0);
        assert_eq!(text, b"ok");
    }

    #[test]
    fn iterm2_osc_1337_decodes_png() {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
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
