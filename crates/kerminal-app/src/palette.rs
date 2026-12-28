// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kerminal brand accent and semantic status palette resolved from `Theme`.

use crate::theme::Theme;
use gpui::{rgb, rgba, Rgba};

/// Default Kerminal accent color (Sky/Cyan).
pub const DEFAULT_ACCENT_HEX: u32 = 0x0ea5e9;

/// Resolved status and Kerminal-specific colors that complement `ThemeColors`.
#[derive(Debug, Clone, Copy)]
pub struct StatusPalette {
    pub danger_bg: Rgba,
    pub danger_bg_hover: Rgba,
    pub danger_bg_strong: Rgba,
    pub danger_border: Rgba,
    pub danger_text: Rgba,
    pub danger_icon: Rgba,
    pub danger_solid: Rgba,

    pub success_bg: Rgba,
    pub success_text: Rgba,
    pub success_bright: Rgba,
    pub success_dot: Rgba,

    pub amber_bg: Rgba,
    pub amber_bg_hover: Rgba,
    pub amber_border: Rgba,
    pub amber_border_hover: Rgba,
    pub amber_text: Rgba,

    pub rose_text: Rgba,

    pub pink_bg: Rgba,
    pub pink_bg_hover: Rgba,
    pub pink_border: Rgba,
    pub pink_border_hover: Rgba,
    pub pink_text: Rgba,

    pub drop_zone_bg: Rgba,
    pub ghost_bg: Rgba,
    pub tab_active_indicator: Rgba,
}

impl StatusPalette {
    pub fn for_theme(theme: &Theme) -> Self {
        Self::for_light(theme.is_light)
    }

    pub fn for_light(is_light: bool) -> Self {
        Self {
            danger_bg: rgba(0xef444418),
            danger_bg_hover: rgba(0xef444428),
            danger_bg_strong: rgba(0xef444433),
            danger_border: rgba(0xef444455),
            danger_text: rgb(if is_light { 0xb91c1c } else { 0xfca5a5 }),
            danger_icon: rgb(0xf87171),
            danger_solid: rgb(0xef4444),

            success_bg: rgba(0x22c55e33),
            success_text: rgb(if is_light { 0x059669 } else { 0x34d399 }),
            success_bright: rgb(0x4ade80),
            success_dot: rgb(0x22c55e),

            amber_bg: rgba(0xf59e0b1a),
            amber_bg_hover: rgba(0xf59e0b33),
            amber_border: rgba(0xf59e0b4d),
            amber_border_hover: rgba(0xf59e0b99),
            amber_text: rgb(if is_light { 0xd97706 } else { 0xfbbf24 }),

            rose_text: rgb(if is_light { 0xe11d48 } else { 0xfb7185 }),

            pink_bg: rgba(0xec48991a),
            pink_bg_hover: rgba(0xec489933),
            pink_border: rgba(0xec48994d),
            pink_border_hover: rgba(0xec489999),
            pink_text: rgb(0xf472b6),

            drop_zone_bg: rgba(0x3b82f61c),
            ghost_bg: rgba(if is_light { 0xffffffe8 } else { 0x171717f0 }),
            tab_active_indicator: rgb(0x3b82f6),
        }
    }
}
