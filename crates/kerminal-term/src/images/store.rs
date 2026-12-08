// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{MAX_PLACEMENTS, MAX_STORE_BYTES};
use gpui::RenderImage;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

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

fn image_byte_size(width_px: u32, height_px: u32) -> usize {
    (width_px as usize)
        .saturating_mul(height_px as usize)
        .saturating_mul(4)
}

/// Per-session store of placed inline images and cached Kitty image transmissions.
#[derive(Default)]
pub struct InlineImageStore {
    placements: Vec<PlacedImage>,
    kitty_cache: HashMap<u32, (Arc<RenderImage>, u32, u32)>,
    kitty_lru: VecDeque<u32>,
    total_bytes: usize,
    next_id: u32,
}

impl InlineImageStore {
    fn evict_for_budget(&mut self, incoming_bytes: usize) {
        while (self.total_bytes.saturating_add(incoming_bytes) > MAX_STORE_BYTES
            || self.placements.len() >= MAX_PLACEMENTS)
            && !self.placements.is_empty()
        {
            let removed = self.placements.remove(0);
            self.total_bytes = self
                .total_bytes
                .saturating_sub(image_byte_size(removed.width_px, removed.height_px));
        }

        while self.total_bytes.saturating_add(incoming_bytes) > MAX_STORE_BYTES {
            let Some(oldest_id) = self.kitty_lru.pop_front() else {
                break;
            };
            if let Some((_, w, h)) = self.kitty_cache.remove(&oldest_id) {
                self.total_bytes = self.total_bytes.saturating_sub(image_byte_size(w, h));
            }
        }
    }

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
        let incoming = image_byte_size(image.width_px, image.height_px);
        self.evict_for_budget(incoming);
        self.total_bytes = self.total_bytes.saturating_add(incoming);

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
        if let Some((_, old_w, old_h)) = self.kitty_cache.remove(&kitty_id) {
            self.total_bytes = self
                .total_bytes
                .saturating_sub(image_byte_size(old_w, old_h));
            self.kitty_lru.retain(|&id| id != kitty_id);
        }

        let incoming = image_byte_size(image.width_px, image.height_px);
        while (self.kitty_cache.len() >= MAX_PLACEMENTS
            || self.total_bytes.saturating_add(incoming) > MAX_STORE_BYTES)
            && !self.kitty_lru.is_empty()
        {
            if let Some(oldest_key) = self.kitty_lru.pop_front() {
                if let Some((_, w, h)) = self.kitty_cache.remove(&oldest_key) {
                    self.total_bytes = self.total_bytes.saturating_sub(image_byte_size(w, h));
                }
            }
        }

        self.total_bytes = self.total_bytes.saturating_add(incoming);
        self.kitty_lru.push_back(kitty_id);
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
        self.kitty_lru.retain(|&id| id != kitty_id);
        self.kitty_lru.push_back(kitty_id);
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
        let mut retained = Vec::with_capacity(self.placements.len());
        for p in self.placements.drain(..) {
            if p.line_index > -10_000 {
                retained.push(p);
            } else {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(image_byte_size(p.width_px, p.height_px));
            }
        }
        self.placements = retained;
    }

    pub fn delete_all(&mut self) {
        self.placements.clear();
        self.kitty_cache.clear();
        self.kitty_lru.clear();
        self.total_bytes = 0;
    }

    pub fn delete_by_id(&mut self, id: u32) {
        let mut retained = Vec::with_capacity(self.placements.len());
        for p in self.placements.drain(..) {
            if p.id != id {
                retained.push(p);
            } else {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(image_byte_size(p.width_px, p.height_px));
            }
        }
        self.placements = retained;
        if let Some((_, w, h)) = self.kitty_cache.remove(&id) {
            self.total_bytes = self.total_bytes.saturating_sub(image_byte_size(w, h));
        }
        self.kitty_lru.retain(|&k| k != id);
    }

    pub fn placements(&self) -> &[PlacedImage] {
        &self.placements
    }
}
