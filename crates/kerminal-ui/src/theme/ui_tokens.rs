// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! UI color tokens for Kerminal's dark theme.

pub const BG_PRIMARY: u32 = 0x0d0d0d;
pub const BG_SECONDARY: u32 = 0x171717;
pub const BG_TERTIARY: u32 = 0x1a1a1a;
pub const BG_QUATERNARY: u32 = 0x0a0a0a;

pub const BORDER_GRAY_800: u32 = 0x222226;
pub const BORDER_GRAY_700: u32 = 0x2c2c32;
pub const SURFACE_HOVER: u32 = 0x262626;
pub const GHOST_HOVER: u32 = 0x37415166;

pub const BG_INPUT: u32 = 0x141418;
pub const BORDER_INPUT: u32 = 0x2c2c34;
pub const BORDER_INPUT_HOVER: u32 = 0x3f3f4a;
pub const BORDER_FOCUS_RGBA: u32 = 0x3b82f688;
pub const BORDER_ACCENT_HOVER_RGBA: u32 = 0x74c7ec55;
pub const BORDER_ACCENT_ACTIVE_RGBA: u32 = 0x74c7ec88;

pub const ZINC_800: u32 = 0x27272a;
pub const ZINC_800_40: u32 = 0x27272a66;
pub const ZINC_800_70: u32 = 0x27272ab3;
pub const ZINC_700_60: u32 = 0x3f3f4655;
pub const ZINC_700_40: u32 = 0x3f3f4638;
pub const ZINC_400: u32 = 0xa1a1aa;
pub const ZINC_200: u32 = 0xe4e4e7;

pub const ACCENT_BLUE: u32 = 0x74c7ec;
pub const BLUE_500_20: u32 = 0x3b82f633;
pub const BLUE_500_40: u32 = 0x3b82f666;
pub const BLUE_400: u32 = 0x60a5fa;

pub const GRADIENT_CYAN: u32 = 0x0891b2;
pub const GRADIENT_PURPLE: u32 = 0x9333ea;
pub const GRADIENT_CYAN_HOVER: u32 = 0x06b6d4;
pub const GRADIENT_PURPLE_HOVER: u32 = 0xa855f7;

pub const BTN_PRIMARY: u32 = 0x0369a1;
pub const BTN_PRIMARY_HOVER: u32 = 0x0284c7;
pub const BTN_PRIMARY_BG: u32 = 0x0c4a6e66;
pub const BTN_PRIMARY_BORDER: u32 = 0x38bdf855;
pub const BTN_PRIMARY_TEXT: u32 = 0x7dd3fc;

pub const BTN_SECONDARY: u32 = 0x1e1e23;
pub const BTN_SECONDARY_HOVER: u32 = 0x28282f;
pub const BTN_SECONDARY_BORDER: u32 = 0x32323a;
pub const BTN_SECONDARY_BORDER_HOVER: u32 = 0x454550;

pub const BTN_DANGER: u32 = 0xb91c1c;
pub const BTN_DANGER_HOVER: u32 = 0xdc2626;
pub const BTN_DANGER_BG: u32 = 0x7f1d1d4d;
pub const BTN_DANGER_BORDER: u32 = 0xef444455;
pub const BTN_DANGER_TEXT: u32 = 0xfca5a5;

pub const PINK_BG: u32 = 0xec48991a;
pub const PINK_BG_HOVER: u32 = 0xec489933;
pub const PINK_BORDER: u32 = 0xec48994d;
pub const PINK_BORDER_HOVER: u32 = 0xec489999;
pub const PINK_TEXT: u32 = 0xf472b6;

pub const AMBER_BG: u32 = 0xf59e0b1a;
pub const AMBER_BG_HOVER: u32 = 0xf59e0b33;
pub const AMBER_BORDER: u32 = 0xf59e0b4d;
pub const AMBER_BORDER_HOVER: u32 = 0xf59e0b99;
pub const AMBER_TEXT: u32 = 0xfbbf24;

pub const ROSE_TEXT: u32 = 0xfb7185;

pub const TEXT_PRIMARY: u32 = 0xffffff;
pub const TEXT_SECONDARY: u32 = 0xd1d5db;
pub const TEXT_MUTED: u32 = 0x9ca3af;
pub const TEXT_DIM: u32 = 0x6b7280;

// Semantic status & overlay tokens
pub const DANGER_BG: u32 = 0xef444418;
pub const DANGER_BG_HOVER: u32 = 0xef444428;
pub const DANGER_BG_STRONG: u32 = 0xef444433;
pub const DANGER_BORDER: u32 = 0xef444455;
pub const DANGER_TEXT: u32 = 0xfca5a5;
pub const DANGER_ICON: u32 = 0xf87171;
pub const DANGER_SOLID: u32 = 0xef4444;

pub const SUCCESS_BG: u32 = 0x22c55e33;
pub const SUCCESS_BORDER: u32 = 0x15803d80;
pub const SUCCESS_TEXT: u32 = 0x34d399;
pub const SUCCESS_BRIGHT: u32 = 0x4ade80;
pub const SUCCESS_DOT: u32 = 0x22c55e;

pub const WARNING_BG: u32 = 0xeab30833;
pub const WARNING_BORDER: u32 = 0xa1620780;
pub const WARNING_TEXT: u32 = 0xfacc15;
pub const BROADCAST_BADGE_BG: u32 = 0x451a03cc;

pub const INFO_BORDER: u32 = 0x1d4ed880;
pub const TAB_ACTIVE_INDICATOR: u32 = 0x3b82f6;
pub const SPLITTER_HOVER: u32 = 0x4b5563;
pub const DROP_ZONE_BG: u32 = 0x3b82f61c;
pub const DROP_ZONE_PILL_BG: u32 = 0x111827eb;
pub const GHOST_BG: u32 = 0x171717f0;
pub const OVERLAY_BACKDROP: u32 = 0x00000080;

use std::sync::atomic::{AtomicBool, Ordering};

static LIGHT_THEME: AtomicBool = AtomicBool::new(false);

/// Sets whether `ui_tokens::rgb` / `ui_tokens::rgba` resolve tokens using the Light palette.
pub fn set_light_theme(is_light: bool) {
    LIGHT_THEME.store(is_light, Ordering::Relaxed);
}

/// Returns whether the Light UI token palette is currently active.
pub fn is_light_theme() -> bool {
    LIGHT_THEME.load(Ordering::Relaxed)
}

fn map_rgb_for_light(hex: u32) -> u32 {
    match hex {
        BG_PRIMARY => 0xf1f5f9,
        BG_SECONDARY => 0xffffff,
        BG_TERTIARY => 0xf8fafc,
        BG_QUATERNARY => 0xe2e8f0,
        BORDER_GRAY_800 => 0xe2e8f0,
        BORDER_GRAY_700 => 0xcbd5e1,
        SURFACE_HOVER => 0xe2e8f0,
        BG_INPUT => 0xffffff,
        BORDER_INPUT => 0xcbd5e1,
        BORDER_INPUT_HOVER => 0x94a3b8,
        ZINC_800 => 0xe2e8f0,
        ZINC_400 => 0x475569,
        ZINC_200 => 0x1e293b,
        BTN_PRIMARY => 0x0284c7,
        BTN_PRIMARY_HOVER => 0x0369a1,
        BTN_PRIMARY_TEXT => 0x0369a1,
        BTN_SECONDARY => 0xffffff,
        BTN_SECONDARY_HOVER => 0xf1f5f9,
        BTN_SECONDARY_BORDER => 0xcbd5e1,
        BTN_SECONDARY_BORDER_HOVER => 0x94a3b8,
        BTN_DANGER_TEXT => 0xb91c1c,
        TEXT_PRIMARY => 0x0f172a,
        TEXT_SECONDARY => 0x334155,
        TEXT_MUTED => 0x64748b,
        TEXT_DIM => 0x94a3b8,
        ACCENT_BLUE => 0x0284c7,
        BLUE_400 => 0x2563eb,
        SUCCESS_TEXT => 0x059669,
        AMBER_TEXT => 0xd97706,
        ROSE_TEXT => 0xe11d48,
        _ => hex,
    }
}

fn map_rgba_for_light(hex: u32) -> u32 {
    match hex {
        BTN_PRIMARY_BG => 0xe0f2feff,
        BTN_PRIMARY_BORDER => 0x7dd3fcff,
        BTN_DANGER_BG => 0xfee2e2ff,
        BTN_DANGER_BORDER => 0xfca5a5ff,
        GHOST_HOVER => 0x64748b33,
        ZINC_800_40 => 0xe2e8f066,
        ZINC_800_70 => 0xe2e8f0b3,
        ZINC_700_60 => 0xcbd5e166,
        ZINC_700_40 => 0xcbd5e144,
        GHOST_BG => 0xffffffe8,
        DROP_ZONE_PILL_BG => 0xf1f5f9eb,
        BROADCAST_BADGE_BG => 0xfef3c7dd,
        _ => hex,
    }
}

/// Theme-aware `rgb()` helper that maps dark UI tokens to light equivalents when Light mode is active.
pub fn rgb(hex: u32) -> gpui::Rgba {
    gpui::rgb(if is_light_theme() {
        map_rgb_for_light(hex)
    } else {
        hex
    })
}

/// Theme-aware `rgba()` helper that maps dark UI tokens to light equivalents when Light mode is active.
pub fn rgba(hex: u32) -> gpui::Rgba {
    gpui::rgba(if is_light_theme() {
        map_rgba_for_light(hex)
    } else {
        hex
    })
}

/// User-selectable application appearance mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    #[default]
    Dark,
    Light,
    System,
}

impl AppearanceMode {
    pub fn resolve_is_light(self, system_is_light: bool) -> bool {
        match self {
            Self::Dark => false,
            Self::Light => true,
            Self::System => system_is_light,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        }
    }
}

/// Resolved UI chrome colors for the active appearance mode (dark or light).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiThemeColors {
    pub is_light: bool,
    pub bg_primary: u32,
    pub bg_secondary: u32,
    pub bg_tertiary: u32,
    pub border_subtle: u32,
    pub border_strong: u32,
    pub surface_hover: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_dim: u32,
}

impl gpui::Global for UiThemeColors {}

impl UiThemeColors {
    pub const fn dark() -> Self {
        Self {
            is_light: false,
            bg_primary: BG_PRIMARY,
            bg_secondary: BG_SECONDARY,
            bg_tertiary: BG_TERTIARY,
            border_subtle: BORDER_GRAY_800,
            border_strong: BORDER_GRAY_700,
            surface_hover: SURFACE_HOVER,
            text_primary: TEXT_PRIMARY,
            text_secondary: TEXT_SECONDARY,
            text_muted: TEXT_MUTED,
            text_dim: TEXT_DIM,
        }
    }

    pub const fn light() -> Self {
        Self {
            is_light: true,
            bg_primary: 0xf8fafc,
            bg_secondary: 0xffffff,
            bg_tertiary: 0xf1f5f9,
            border_subtle: 0xe2e8f0,
            border_strong: 0xcbd5e1,
            surface_hover: 0xe2e8f0,
            text_primary: 0x0f172a,
            text_secondary: 0x334155,
            text_muted: 0x64748b,
            text_dim: 0x94a3b8,
        }
    }

    pub fn for_mode(mode: AppearanceMode, system_is_light: bool) -> Self {
        if mode.resolve_is_light(system_is_light) {
            Self::light()
        } else {
            Self::dark()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_mode_resolves_system_and_explicit_modes() {
        assert!(!AppearanceMode::Dark.resolve_is_light(true));
        assert!(AppearanceMode::Light.resolve_is_light(false));
        assert!(AppearanceMode::System.resolve_is_light(true));
        assert!(!AppearanceMode::System.resolve_is_light(false));
    }

    #[test]
    fn ui_theme_colors_selects_matching_palette() {
        let dark = UiThemeColors::for_mode(AppearanceMode::Dark, true);
        assert!(!dark.is_light);
        assert_eq!(dark.bg_primary, BG_PRIMARY);

        let light = UiThemeColors::for_mode(AppearanceMode::Light, false);
        assert!(light.is_light);
        assert_eq!(light.bg_primary, 0xf8fafc);

        let sys_light = UiThemeColors::for_mode(AppearanceMode::System, true);
        assert!(sys_light.is_light);
    }

    #[test]
    fn rgb_and_rgba_helpers_remap_tokens_when_light_mode_active() {
        set_light_theme(false);
        assert_eq!(rgb(BG_PRIMARY), gpui::rgb(BG_PRIMARY));
        assert_eq!(rgb(TEXT_PRIMARY), gpui::rgb(TEXT_PRIMARY));

        set_light_theme(true);
        assert_eq!(rgb(BG_PRIMARY), gpui::rgb(0xf1f5f9));
        assert_eq!(rgb(TEXT_PRIMARY), gpui::rgb(0x0f172a));
        assert_eq!(rgba(GHOST_BG), gpui::rgba(0xffffffe8));
        // Arbitrary non-token colors pass through unchanged
        assert_eq!(rgb(0x123456), gpui::rgb(0x123456));

        set_light_theme(false);
    }
}
