// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use alacritty_terminal::term::TermMode;
use gpui::Keystroke;

/// Translates GPUI special keys and modifier combinations into VT/ANSI escape sequences.
///
/// Returns `None` for plain printable text without `Ctrl`/`Alt` so that GPUI's
/// `EntityInputHandler::replace_text_in_range` handles normal typing and IME composition
/// (e.g. Vietnamese `fcitx5`/`ibus`) without duplicate characters.
pub fn keystroke_to_escape(keystroke: &Keystroke, mode: TermMode) -> Option<String> {
    let mods = &keystroke.modifiers;
    let key = keystroke.key.as_str();

    // Let platform/command shortcuts pass unless handled explicitly by the view.
    if mods.platform {
        return None;
    }

    let mod_param = xterm_modifier_param(mods.shift, mods.alt, mods.control);
    let app_cursor = mode.contains(TermMode::APP_CURSOR);

    // Special named keys
    match key {
        "enter" => return Some(if mods.alt { "\x1b\r".into() } else { "\r".into() }),
        "backspace" => {
            return Some(if mods.alt {
                "\x1b\x7f".into()
            } else if mods.control {
                "\x08".into()
            } else {
                "\x7f".into()
            })
        }
        "tab" => {
            if mods.shift {
                return Some("\x1b[Z".into());
            }
            return Some("\t".into());
        }
        "backtab" => return Some("\x1b[Z".into()),
        "escape" => return Some("\x1b".into()),
        "up" => return Some(cursor_key('A', mod_param, app_cursor)),
        "down" => return Some(cursor_key('B', mod_param, app_cursor)),
        "right" => return Some(cursor_key('C', mod_param, app_cursor)),
        "left" => return Some(cursor_key('D', mod_param, app_cursor)),
        "home" => return Some(cursor_key('H', mod_param, app_cursor)),
        "end" => return Some(cursor_key('F', mod_param, app_cursor)),
        "insert" => return Some(tilde_key(2, mod_param)),
        "delete" => return Some(tilde_key(3, mod_param)),
        "pageup" => return Some(tilde_key(5, mod_param)),
        "pagedown" => return Some(tilde_key(6, mod_param)),
        "f1" => return Some(ss3_or_csi('P', mod_param)),
        "f2" => return Some(ss3_or_csi('Q', mod_param)),
        "f3" => return Some(ss3_or_csi('R', mod_param)),
        "f4" => return Some(ss3_or_csi('S', mod_param)),
        "f5" => return Some(tilde_key(15, mod_param)),
        "f6" => return Some(tilde_key(17, mod_param)),
        "f7" => return Some(tilde_key(18, mod_param)),
        "f8" => return Some(tilde_key(19, mod_param)),
        "f9" => return Some(tilde_key(20, mod_param)),
        "f10" => return Some(tilde_key(21, mod_param)),
        "f11" => return Some(tilde_key(23, mod_param)),
        "f12" => return Some(tilde_key(24, mod_param)),
        "space" if mods.control => return Some(if mods.alt { "\x1b\x00".into() } else { "\x00".into() }),
        _ => {}
    }

    // Ctrl + single ASCII character
    if mods.control {
        if let Some(ch) = single_ascii_char(key) {
            let ctrl_byte = match ch.to_ascii_lowercase() {
                'a'..='z' => Some((ch.to_ascii_lowercase() as u8) - b'a' + 1),
                '@' | '`' | '2' => Some(0x00),
                '[' | '3' => Some(0x1b),
                '\\' | '4' => Some(0x1c),
                ']' | '5' => Some(0x1d),
                '^' | '6' => Some(0x1e),
                '_' | '7' | '/' => Some(0x1f),
                '?' | '8' => Some(0x7f),
                _ => None,
            };
            if let Some(byte) = ctrl_byte {
                let s = String::from(byte as char);
                return Some(if mods.alt { format!("\x1b{s}") } else { s });
            }
        }
    }

    // Alt + character (without Ctrl)
    if mods.alt && !mods.control {
        if let Some(text) = keystroke.key_char.as_deref().or(if key.chars().count() == 1 {
            Some(key)
        } else {
            None
        }) {
            return Some(format!("\x1b{text}"));
        }
    }

    None
}

fn single_ascii_char(key: &str) -> Option<char> {
    let mut chars = key.chars();
    let ch = chars.next()?;
    if chars.next().is_none() && ch.is_ascii() {
        Some(ch)
    } else {
        None
    }
}

fn xterm_modifier_param(shift: bool, alt: bool, ctrl: bool) -> u8 {
    let mut mask = 0u8;
    if shift {
        mask |= 1;
    }
    if alt {
        mask |= 2;
    }
    if ctrl {
        mask |= 4;
    }
    if mask == 0 {
        1
    } else {
        mask + 1
    }
}

fn cursor_key(letter: char, mod_param: u8, app_cursor: bool) -> String {
    if mod_param > 1 {
        format!("\x1b[1;{mod_param}{letter}")
    } else if app_cursor {
        format!("\x1bO{letter}")
    } else {
        format!("\x1b[{letter}")
    }
}

fn ss3_or_csi(letter: char, mod_param: u8) -> String {
    if mod_param > 1 {
        format!("\x1b[1;{mod_param}{letter}")
    } else {
        format!("\x1bO{letter}")
    }
}

fn tilde_key(code: u8, mod_param: u8) -> String {
    if mod_param > 1 {
        format!("\x1b[{code};{mod_param}~")
    } else {
        format!("\x1b[{code}~")
    }
}
