// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use gpui::{Hsla, Rgba};

/// Pre-resolved `Hsla` color palette for `TerminalElement` rendering.
#[derive(Debug, Clone)]
pub struct TerminalPalette {
    pub background: Hsla,
    pub foreground: Hsla,
    pub cursor: Hsla,
    pub accent: Hsla,
    pub ansi: [Hsla; 16],
    pub is_light: bool,
}

#[inline]
fn rgb_to_hsla(rgb: Rgb) -> Hsla {
    Rgba {
        r: rgb.r as f32 / 255.0,
        g: rgb.g as f32 / 255.0,
        b: rgb.b as f32 / 255.0,
        a: 1.0,
    }
    .into()
}

/// Converts an `alacritty_terminal` ANSI color into `gpui::Hsla` using the active `TerminalPalette`.
pub fn ansi_to_hsla(color: Color, palette: &TerminalPalette) -> Hsla {
    match color {
        Color::Spec(rgb) => rgb_to_hsla(rgb),
        Color::Named(named) => named_color_hsla(named, palette),
        Color::Indexed(idx) => indexed_to_hsla(idx, palette),
    }
}

/// Converts a foreground ANSI color into `gpui::Hsla`, promoting standard 0..7 colors
/// to bright 8..15 when `bold` is set (matching xterm.js `drawBoldTextInBrightColors`).
pub fn ansi_fg_to_hsla(color: Color, bold: bool, palette: &TerminalPalette) -> Hsla {
    if !bold {
        return ansi_to_hsla(color, palette);
    }
    match color {
        Color::Named(named) => match named {
            NamedColor::Black | NamedColor::DimBlack => palette.ansi[8],
            NamedColor::Red | NamedColor::DimRed => palette.ansi[9],
            NamedColor::Green | NamedColor::DimGreen => palette.ansi[10],
            NamedColor::Yellow | NamedColor::DimYellow => palette.ansi[11],
            NamedColor::Blue | NamedColor::DimBlue => palette.ansi[12],
            NamedColor::Magenta | NamedColor::DimMagenta => palette.ansi[13],
            NamedColor::Cyan | NamedColor::DimCyan => palette.ansi[14],
            NamedColor::White | NamedColor::DimWhite => palette.ansi[15],
            other => named_color_hsla(other, palette),
        },
        Color::Indexed(idx @ 0..=7) => palette.ansi[(idx + 8) as usize],
        other => ansi_to_hsla(other, palette),
    }
}

fn named_color_hsla(named: NamedColor, palette: &TerminalPalette) -> Hsla {
    match named {
        NamedColor::Black | NamedColor::DimBlack => palette.ansi[0],
        NamedColor::Red | NamedColor::DimRed => palette.ansi[1],
        NamedColor::Green | NamedColor::DimGreen => palette.ansi[2],
        NamedColor::Yellow | NamedColor::DimYellow => palette.ansi[3],
        NamedColor::Blue | NamedColor::DimBlue => palette.ansi[4],
        NamedColor::Magenta | NamedColor::DimMagenta => palette.ansi[5],
        NamedColor::Cyan | NamedColor::DimCyan => palette.ansi[6],
        NamedColor::White | NamedColor::DimWhite => palette.ansi[7],
        NamedColor::BrightBlack => palette.ansi[8],
        NamedColor::BrightRed => palette.ansi[9],
        NamedColor::BrightGreen => palette.ansi[10],
        NamedColor::BrightYellow => palette.ansi[11],
        NamedColor::BrightBlue => palette.ansi[12],
        NamedColor::BrightMagenta => palette.ansi[13],
        NamedColor::BrightCyan => palette.ansi[14],
        NamedColor::BrightWhite => palette.ansi[15],
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => {
            palette.foreground
        }
        NamedColor::Background => palette.background,
        NamedColor::Cursor => palette.cursor,
    }
}

fn indexed_to_hsla(idx: u8, palette: &TerminalPalette) -> Hsla {
    match idx {
        0..=15 => palette.ansi[idx as usize],
        16..=231 => {
            let v = idx - 16;
            let r_idx = v / 36;
            let g_idx = (v % 36) / 6;
            let b_idx = v % 6;
            let to_u8 = |c: u8| if c == 0 { 0 } else { 55 + c * 40 };
            rgb_to_hsla(Rgb {
                r: to_u8(r_idx),
                g: to_u8(g_idx),
                b: to_u8(b_idx),
            })
        }
        232..=255 => {
            let level = 8 + (idx - 232) * 10;
            rgb_to_hsla(Rgb {
                r: level,
                g: level,
                b: level,
            })
        }
    }
}
