// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(feature = "terminal-themes")]
pub mod iterm_import;
#[cfg(feature = "terminal-themes")]
pub mod presets;
pub mod ui_theme;
pub mod ui_tokens;
pub use ui_theme::{Theme, ThemeColors};
pub use ui_tokens::{AppearanceMode, UiThemeColors};

#[cfg(feature = "terminal-themes")]
use gpui::{Hsla, Rgba};
#[cfg(feature = "terminal-themes")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "terminal-themes")]
use std::sync::Arc;

/// Terminal color theme schema.
#[cfg(feature = "terminal-themes")]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalTheme {
    pub background: String,
    pub foreground: String,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub black: Option<String>,
    #[serde(default)]
    pub red: Option<String>,
    #[serde(default)]
    pub green: Option<String>,
    #[serde(default)]
    pub yellow: Option<String>,
    #[serde(default)]
    pub blue: Option<String>,
    #[serde(default)]
    pub magenta: Option<String>,
    #[serde(default)]
    pub cyan: Option<String>,
    #[serde(default)]
    pub white: Option<String>,
    #[serde(default)]
    pub bright_black: Option<String>,
    #[serde(default)]
    pub bright_red: Option<String>,
    #[serde(default)]
    pub bright_green: Option<String>,
    #[serde(default)]
    pub bright_yellow: Option<String>,
    #[serde(default)]
    pub bright_blue: Option<String>,
    #[serde(default)]
    pub bright_magenta: Option<String>,
    #[serde(default)]
    pub bright_cyan: Option<String>,
    #[serde(default)]
    pub bright_white: Option<String>,
}

/// Custom user-defined theme stored in `settings.json`.
#[cfg(feature = "terminal-themes")]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    pub colors: TerminalTheme,
    pub created_at: String,
    pub updated_at: String,
}

/// Pre-resolved `Hsla` color palette for fast terminal rendering.
#[cfg(feature = "terminal-themes")]
#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub background: Hsla,
    pub foreground: Hsla,
    pub cursor: Hsla,
    pub ansi: [Hsla; 16],
    pub is_light: bool,
}

#[cfg(feature = "terminal-themes")]
const DEFAULT_ANSI_HEX: [u32; 16] = [
    0x2e3436, 0xcc0000, 0x4e9a06, 0xc4a000, 0x3465a4, 0x75507b, 0x06989a, 0xd3d7cf,
    0x555753, 0xef2929, 0x8ae234, 0xfce94f, 0x729fcf, 0xad7fa8, 0x34e2e2, 0xeeeeec,
];

/// Converts a 24-bit RGB hex literal into `gpui::Hsla`.
#[cfg(feature = "terminal-themes")]
#[inline]
pub fn hex_u32_to_hsla(hex: u32) -> Hsla {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    Rgba { r, g, b, a: 1.0 }.into()
}

#[cfg(feature = "terminal-themes")]
fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim().strip_prefix('#')?;
    if !s.is_ascii() {
        return None;
    }
    match s.len() {
        3 => {
            let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
            Some((r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

/// Parses `#RGB` or `#RRGGBB` hex color strings into `gpui::Hsla`.
#[cfg(feature = "terminal-themes")]
pub fn parse_hex_color(hex: &str) -> Option<Hsla> {
    let (r, g, b) = parse_hex_rgb(hex)?;
    Some(
        Rgba {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
        .into(),
    )
}

#[cfg(feature = "terminal-themes")]
fn is_light_hex(hex: &str) -> bool {
    let Some((r, g, b)) = parse_hex_rgb(hex) else {
        return false;
    };
    let luminance = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
    luminance > 0.55
}

#[cfg(feature = "terminal-themes")]
impl ThemePalette {
    /// Builds a `ThemePalette` from a `TerminalTheme` definition.
    pub fn from_theme(theme: &TerminalTheme) -> Self {
        let background = parse_hex_color(&theme.background).unwrap_or_else(|| hex_u32_to_hsla(0x171717));
        let foreground = parse_hex_color(&theme.foreground).unwrap_or_else(|| hex_u32_to_hsla(0xd4d4d4));
        let cursor = theme
            .cursor
            .as_deref()
            .and_then(parse_hex_color)
            .unwrap_or(foreground);

        let opt_colors = [
            &theme.black,
            &theme.red,
            &theme.green,
            &theme.yellow,
            &theme.blue,
            &theme.magenta,
            &theme.cyan,
            &theme.white,
            &theme.bright_black,
            &theme.bright_red,
            &theme.bright_green,
            &theme.bright_yellow,
            &theme.bright_blue,
            &theme.bright_magenta,
            &theme.bright_cyan,
            &theme.bright_white,
        ];

        let mut ansi = [background; 16];
        for (idx, opt) in opt_colors.iter().enumerate() {
            ansi[idx] = opt
                .as_deref()
                .and_then(parse_hex_color)
                .unwrap_or_else(|| hex_u32_to_hsla(DEFAULT_ANSI_HEX[idx]));
        }

        Self {
            background,
            foreground,
            cursor,
            ansi,
            is_light: is_light_hex(&theme.background),
        }
    }

    /// Resolves a theme by name from custom themes or built-in presets, falling back to `"Default"`.
    pub fn by_name(name: &str, custom: &[CustomTheme]) -> Arc<Self> {
        if let Some(ct) = custom.iter().find(|c| c.name == name) {
            return Arc::new(Self::from_theme(&ct.colors));
        }
        if let Some((_, theme)) = presets::BUILTIN_THEMES.iter().find(|(n, _)| *n == name) {
            return Arc::new(Self::from_theme(&theme()));
        }
        let (_, default_theme) = &presets::BUILTIN_THEMES[0];
        Arc::new(Self::from_theme(&default_theme()))
    }
}

#[cfg(all(test, feature = "terminal-themes"))]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_color_rejects_multibyte_utf8_without_panicking() {
        assert!(parse_hex_color("#ábcdef").is_none());
        assert!(parse_hex_color("#123").is_some());
        assert!(parse_hex_color("#112233").is_some());
        assert!(!is_light_hex("#ábc"));
    }
}
