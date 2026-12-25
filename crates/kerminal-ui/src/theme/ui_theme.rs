// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dynamic `gpui::Global` theme system for `kerminal-ui` / `klpod221-ui`.
//!
//! Apps can override the active theme once at startup via `cx.set_global(Theme::dark().with_accent(0x8b5cf6))`
//! and toggle Dark/Light dynamically at runtime. When no global `Theme` is registered, controls fall back
//! to `ui_tokens::is_light_theme()` so existing callers continue working seamlessly.

use crate::theme::ui_tokens::{self, AppearanceMode};
use gpui::{App, Global, Rgba, SharedString};
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use std::sync::OnceLock;

fn rgba_with_alpha(hex: u32, alpha: f32) -> Rgba {
    let mut c = gpui::rgb(hex);
    c.a = alpha.clamp(0.0, 1.0);
    c
}

fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ar = ((a >> 16) & 0xff) as f32;
    let ag = ((a >> 8) & 0xff) as f32;
    let ab = (a & 0xff) as f32;
    let br = ((b >> 16) & 0xff) as f32;
    let bg = ((b >> 8) & 0xff) as f32;
    let bb = (b & 0xff) as f32;
    let r = (ar + (br - ar) * t).round() as u32;
    let g = (ag + (bg - ag) * t).round() as u32;
    let bl = (ab + (bb - ab) * t).round() as u32;
    (r << 16) | (g << 8) | bl
}

/// Complete color palette consumed by UI kit controls.
#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    // Surfaces & borders
    pub bg_primary: Rgba,
    pub bg_secondary: Rgba,
    pub bg_tertiary: Rgba,
    pub bg_input: Rgba,
    pub border_subtle: Rgba,
    pub border_strong: Rgba,
    pub border_input: Rgba,
    pub border_input_hover: Rgba,
    pub border_focus: Rgba,
    pub surface_hover: Rgba,
    pub ghost_hover: Rgba,

    // Text
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub text_dim: Rgba,

    // Accent & Buttons
    pub accent: Rgba,
    pub accent_bg: Rgba,
    pub accent_border: Rgba,
    pub btn_primary_bg: Rgba,
    pub btn_primary_border: Rgba,
    pub btn_primary_text: Rgba,
    pub btn_primary_hover_bg: Rgba,
    pub btn_primary_hover_border: Rgba,
    pub btn_secondary_bg: Rgba,
    pub btn_secondary_hover_bg: Rgba,
    pub btn_secondary_border: Rgba,
    pub btn_secondary_hover_border: Rgba,
    pub btn_danger_bg: Rgba,
    pub btn_danger_border: Rgba,
    pub btn_danger_text: Rgba,
    pub btn_danger_hover_bg: Rgba,
    pub btn_danger_hover_border: Rgba,
}

/// Global theme configuration for GPUI apps using this UI kit.
#[derive(Debug, Clone)]
pub struct Theme {
    pub is_light: bool,
    pub ui_font: Option<SharedString>,
    pub mono_font: SharedString,
    pub colors: ThemeColors,
}

impl Global for Theme {}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// Default dark theme matching Kerminal's refined palette.
    pub fn dark() -> Self {
        Self {
            is_light: false,
            ui_font: None,
            mono_font: SharedString::from("FiraCode Nerd Font"),
            colors: ThemeColors {
                bg_primary: gpui::rgb(ui_tokens::BG_PRIMARY),
                bg_secondary: gpui::rgb(ui_tokens::BG_SECONDARY),
                bg_tertiary: gpui::rgb(ui_tokens::BG_TERTIARY),
                bg_input: gpui::rgb(ui_tokens::BG_INPUT),
                border_subtle: gpui::rgb(ui_tokens::BORDER_GRAY_800),
                border_strong: gpui::rgb(ui_tokens::BORDER_GRAY_700),
                border_input: gpui::rgb(ui_tokens::BORDER_INPUT),
                border_input_hover: gpui::rgb(ui_tokens::BORDER_INPUT_HOVER),
                border_focus: gpui::rgba(ui_tokens::BORDER_FOCUS_RGBA),
                surface_hover: gpui::rgb(ui_tokens::SURFACE_HOVER),
                ghost_hover: gpui::rgba(ui_tokens::GHOST_HOVER),

                text_primary: gpui::rgb(ui_tokens::TEXT_PRIMARY),
                text_secondary: gpui::rgb(ui_tokens::TEXT_SECONDARY),
                text_muted: gpui::rgb(ui_tokens::TEXT_MUTED),
                text_dim: gpui::rgb(ui_tokens::TEXT_DIM),

                accent: gpui::rgb(ui_tokens::ACCENT_BLUE),
                accent_bg: gpui::rgba(ui_tokens::BLUE_500_20),
                accent_border: gpui::rgba(ui_tokens::BORDER_ACCENT_ACTIVE_RGBA),
                btn_primary_bg: gpui::rgba(ui_tokens::BTN_PRIMARY_BG),
                btn_primary_border: gpui::rgba(ui_tokens::BTN_PRIMARY_BORDER),
                btn_primary_text: gpui::rgb(ui_tokens::BTN_PRIMARY_TEXT),
                btn_primary_hover_bg: gpui::rgb(ui_tokens::BTN_PRIMARY),
                btn_primary_hover_border: gpui::rgb(ui_tokens::BTN_PRIMARY_HOVER),
                btn_secondary_bg: gpui::rgb(ui_tokens::BTN_SECONDARY),
                btn_secondary_hover_bg: gpui::rgb(ui_tokens::BTN_SECONDARY_HOVER),
                btn_secondary_border: gpui::rgb(ui_tokens::BTN_SECONDARY_BORDER),
                btn_secondary_hover_border: gpui::rgb(ui_tokens::BTN_SECONDARY_BORDER_HOVER),
                btn_danger_bg: gpui::rgba(ui_tokens::BTN_DANGER_BG),
                btn_danger_border: gpui::rgba(ui_tokens::BTN_DANGER_BORDER),
                btn_danger_text: gpui::rgb(ui_tokens::BTN_DANGER_TEXT),
                btn_danger_hover_bg: gpui::rgb(ui_tokens::BTN_DANGER),
                btn_danger_hover_border: gpui::rgb(ui_tokens::BTN_DANGER_HOVER),
            },
        }
    }

    /// Default light theme matching Kerminal's refined palette.
    pub fn light() -> Self {
        Self {
            is_light: true,
            ui_font: None,
            mono_font: SharedString::from("FiraCode Nerd Font"),
            colors: ThemeColors {
                bg_primary: gpui::rgb(0xf1f5f9),
                bg_secondary: gpui::rgb(0xffffff),
                bg_tertiary: gpui::rgb(0xf8fafc),
                bg_input: gpui::rgb(0xffffff),
                border_subtle: gpui::rgb(0xe2e8f0),
                border_strong: gpui::rgb(0xcbd5e1),
                border_input: gpui::rgb(0xcbd5e1),
                border_input_hover: gpui::rgb(0x94a3b8),
                border_focus: gpui::rgba(0x0284c788),
                surface_hover: gpui::rgb(0xe2e8f0),
                ghost_hover: gpui::rgba(0x64748b33),

                text_primary: gpui::rgb(0x0f172a),
                text_secondary: gpui::rgb(0x334155),
                text_muted: gpui::rgb(0x64748b),
                text_dim: gpui::rgb(0x94a3b8),

                accent: gpui::rgb(0x0284c7),
                accent_bg: gpui::rgba(0x0284c71f),
                accent_border: gpui::rgba(0x0284c766),
                btn_primary_bg: gpui::rgb(0xe0f2fe),
                btn_primary_border: gpui::rgb(0x7dd3fc),
                btn_primary_text: gpui::rgb(0x0369a1),
                btn_primary_hover_bg: gpui::rgb(0x0284c7),
                btn_primary_hover_border: gpui::rgb(0x0369a1),
                btn_secondary_bg: gpui::rgb(0xffffff),
                btn_secondary_hover_bg: gpui::rgb(0xf1f5f9),
                btn_secondary_border: gpui::rgb(0xcbd5e1),
                btn_secondary_hover_border: gpui::rgb(0x94a3b8),
                btn_danger_bg: gpui::rgb(0xfee2e2),
                btn_danger_border: gpui::rgb(0xfca5a5),
                btn_danger_text: gpui::rgb(0xb91c1c),
                btn_danger_hover_bg: gpui::rgb(0xb91c1c),
                btn_danger_hover_border: gpui::rgb(0xdc2626),
            },
        }
    }

    pub fn for_mode(mode: AppearanceMode, system_is_light: bool) -> Self {
        if mode.resolve_is_light(system_is_light) {
            Self::light()
        } else {
            Self::dark()
        }
    }

    /// Derives harmonious tinted accent & primary button colors from any 24-bit RGB hex.
    pub fn with_accent(mut self, accent_hex: u32) -> Self {
        if self.is_light {
            let dark_text = mix_rgb(accent_hex, 0x0f172a, 0.25);
            let soft_bg = mix_rgb(accent_hex, 0xffffff, 0.85);
            let soft_border = mix_rgb(accent_hex, 0xffffff, 0.45);
            self.colors.accent = gpui::rgb(accent_hex);
            self.colors.accent_bg = rgba_with_alpha(accent_hex, 0.12);
            self.colors.accent_border = rgba_with_alpha(accent_hex, 0.40);
            self.colors.border_focus = rgba_with_alpha(accent_hex, 0.55);
            self.colors.btn_primary_bg = gpui::rgb(soft_bg);
            self.colors.btn_primary_border = gpui::rgb(soft_border);
            self.colors.btn_primary_text = gpui::rgb(dark_text);
            self.colors.btn_primary_hover_bg = gpui::rgb(accent_hex);
            self.colors.btn_primary_hover_border = gpui::rgb(dark_text);
        } else {
            let light_text = mix_rgb(accent_hex, 0xffffff, 0.45);
            let deep_hover = mix_rgb(accent_hex, 0x000000, 0.20);
            self.colors.accent = gpui::rgb(light_text);
            self.colors.accent_bg = rgba_with_alpha(accent_hex, 0.18);
            self.colors.accent_border = rgba_with_alpha(accent_hex, 0.48);
            self.colors.border_focus = rgba_with_alpha(accent_hex, 0.55);
            self.colors.btn_primary_bg = rgba_with_alpha(accent_hex, 0.22);
            self.colors.btn_primary_border = rgba_with_alpha(accent_hex, 0.42);
            self.colors.btn_primary_text = gpui::rgb(light_text);
            self.colors.btn_primary_hover_bg = gpui::rgb(deep_hover);
            self.colors.btn_primary_hover_border = gpui::rgb(accent_hex);
        }
        self
    }

    pub fn with_ui_font(mut self, font: impl Into<SharedString>) -> Self {
        self.ui_font = Some(font.into());
        self
    }

    pub fn with_mono_font(mut self, font: impl Into<SharedString>) -> Self {
        self.mono_font = font.into();
        self
    }

    /// Resolves the actual desktop UI font family for the current OS (and caches it) so GPUI's
    /// Linux `cosmic_text_system` matches the user's system font without emitting warnings for
    /// missing `.SystemUIFont` / `IBM Plex Sans`.
    pub fn resolve_system_ui_font(cx: &App) -> SharedString {
        #[cfg(target_os = "macos")]
        {
            let _ = cx;
            return SharedString::from(".SystemUIFont");
        }
        #[cfg(target_os = "windows")]
        {
            let _ = cx;
            return SharedString::from("Segoe UI");
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            static CACHED_UI_FONT: OnceLock<String> = OnceLock::new();
            let resolved = CACHED_UI_FONT.get_or_init(|| {
                let available = cx.text_system().all_font_names();
                resolve_linux_ui_font(&available)
            });
            SharedString::from(resolved.clone())
        }
    }

    pub fn with_resolved_ui_font(mut self, cx: &App) -> Self {
        self.ui_font = Some(Self::resolve_system_ui_font(cx));
        self
    }

    pub fn ui_font_family(&self) -> Option<&SharedString> {
        self.ui_font.as_ref()
    }

    /// Returns the active global `Theme`, or falls back to `ui_tokens::is_light_theme()`.
    pub fn active(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_else(|| {
            if ui_tokens::is_light_theme() {
                Self::light()
            } else {
                Self::dark()
            }
        })
    }
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_kde_font_family(contents: &str) -> Option<String> {
    let mut in_general = false;
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_general = trimmed.eq_ignore_ascii_case("[General]");
            continue;
        }
        if in_general {
            if let Some(value) = trimmed.strip_prefix("font=") {
                let family = value.split(',').next()?.trim();
                if !family.is_empty() {
                    return Some(family.to_string());
                }
            }
        }
    }
    None
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_pango_font_family(spec: &str) -> Option<String> {
    const STYLE_TOKENS: &[&str] = &[
        "regular",
        "medium",
        "bold",
        "semibold",
        "semi-bold",
        "demibold",
        "light",
        "extralight",
        "ultralight",
        "thin",
        "black",
        "heavy",
        "italic",
        "oblique",
        "condensed",
        "expanded",
        "normal",
        "book",
    ];

    let cleaned = spec.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    if cleaned.is_empty() {
        return None;
    }
    let mut tokens: Vec<&str> = cleaned.split_whitespace().collect();

    // Drop trailing numeric font size (e.g. "10", "10.5", "11px").
    if let Some(last) = tokens.last() {
        let num = last.strip_suffix("px").unwrap_or(last);
        if !num.is_empty() && num.parse::<f32>().is_ok() {
            tokens.pop();
        }
    }

    // Drop trailing Pango style/weight modifiers.
    while let Some(last) = tokens.last() {
        let lower = last.to_ascii_lowercase();
        if STYLE_TOKENS.contains(&lower.as_str()) {
            tokens.pop();
        } else {
            break;
        }
    }

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn parse_gtk_font_family(contents: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim();
        if let Some((key, value)) = trimmed.split_once('=') {
            if key.trim() == "gtk-font-name" {
                return parse_pango_font_family(value);
            }
        }
    }
    None
}

#[cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]
fn match_available_font(candidate: &str, available: &[String]) -> Option<String> {
    let target = candidate.trim();
    if target.is_empty() {
        return None;
    }
    if let Some(exact) = available.iter().find(|name| name.as_str() == target) {
        return Some(exact.clone());
    }
    available
        .iter()
        .find(|name| name.eq_ignore_ascii_case(target))
        .cloned()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn resolve_linux_ui_font(available: &[String]) -> String {
    use std::path::PathBuf;
    use std::process::Command;

    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));

    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_uppercase();
    let is_kde = desktop.contains("KDE");
    let is_gtk_desktop = ["GNOME", "UNITY", "BUDGIE", "PANTHEON", "CINNAMON"]
        .iter()
        .any(|d| desktop.contains(d));

    let read_kde = || {
        config_dir
            .as_ref()
            .and_then(|dir| std::fs::read_to_string(dir.join("kdeglobals")).ok())
            .and_then(|contents| parse_kde_font_family(&contents))
    };

    let read_gtk = || {
        let dir = config_dir.as_ref()?;
        for rel in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
            if let Ok(contents) = std::fs::read_to_string(dir.join(rel)) {
                if let Some(font) = parse_gtk_font_family(&contents) {
                    return Some(font);
                }
            }
        }
        None
    };

    let read_gsettings = || {
        let output = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "font-name"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8(output.stdout).ok()?;
        parse_pango_font_family(&stdout)
    };

    let read_fc_match = || {
        let output = Command::new("fc-match")
            .args(["-f", "%{family}", "sans-serif"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8(output.stdout).ok()?;
        let family = stdout.split(',').next()?.trim();
        if family.is_empty() {
            None
        } else {
            Some(family.to_string())
        }
    };

    let try_match = |candidate: Option<String>| -> Option<String> {
        let c = candidate?;
        match_available_font(&c, available)
    };

    if is_kde {
        if let Some(font) = try_match(read_kde()) {
            return font;
        }
        if let Some(font) = try_match(read_gtk()) {
            return font;
        }
    } else {
        if let Some(font) = try_match(read_gtk()) {
            return font;
        }
        if is_gtk_desktop {
            if let Some(font) = try_match(read_gsettings()) {
                return font;
            }
        }
        if let Some(font) = try_match(read_kde()) {
            return font;
        }
    }

    if let Some(font) = try_match(read_fc_match()) {
        return font;
    }

    const PREFERRED: &[&str] = &[
        "Inter",
        "Noto Sans",
        "Ubuntu",
        "Cantarell",
        "DejaVu Sans",
        "Liberation Sans",
    ];
    for candidate in PREFERRED {
        if let Some(found) = match_available_font(candidate, available) {
            return found;
        }
    }

    available
        .iter()
        .next()
        .cloned()
        .unwrap_or_else(|| ".SystemUIFont".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_dark_and_light_differ_properly() {
        let dark = Theme::dark();
        let light = Theme::light();
        assert!(!dark.is_light);
        assert!(light.is_light);
        assert_ne!(dark.colors.bg_primary, light.colors.bg_primary);
        assert_ne!(dark.colors.text_primary, light.colors.text_primary);
    }

    #[test]
    fn theme_with_accent_derives_tinted_primary_tokens() {
        let base = Theme::dark();
        let violet = Theme::dark().with_accent(0x8b5cf6);
        assert_ne!(base.colors.btn_primary_bg, violet.colors.btn_primary_bg);
        assert_ne!(base.colors.btn_primary_text, violet.colors.btn_primary_text);

        let light_rose = Theme::light().with_accent(0xf43f5e);
        assert!(light_rose.is_light);
        assert_eq!(light_rose.colors.accent, gpui::rgb(0xf43f5e));
    }

    #[test]
    fn parses_kde_general_font_family() {
        let sample = "\
[WM]
font=Wrong Font,10,-1,5,50,0,0,0,0,0

[General]
font=Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1
";
        assert_eq!(parse_kde_font_family(sample).as_deref(), Some("Noto Sans"));
    }

    #[test]
    fn parses_pango_and_gtk_font_family() {
        assert_eq!(
            parse_pango_font_family("'Cantarell Bold 11'").as_deref(),
            Some("Cantarell")
        );
        assert_eq!(
            parse_pango_font_family("\"IBM Plex Sans Medium Italic 10.5\"").as_deref(),
            Some("IBM Plex Sans")
        );
        assert_eq!(
            parse_pango_font_family("Inter 11px").as_deref(),
            Some("Inter")
        );
        let ini = "[Settings]\ngtk-font-name=Ubuntu Regular 11\n";
        assert_eq!(parse_gtk_font_family(ini).as_deref(), Some("Ubuntu"));
    }

    #[test]
    fn matches_available_font_exact_and_case_insensitive() {
        let available = vec!["Noto Sans".to_string(), "Inter".to_string()];
        assert_eq!(
            match_available_font("Noto Sans", &available).as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(
            match_available_font("noto sans", &available).as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(match_available_font("Missing Font", &available), None);
    }
}
