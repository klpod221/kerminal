// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use alacritty_terminal::term::TermMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButtonKind {
    Left,
    Middle,
    Right,
    Release,
    WheelUp,
    WheelDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEventKind {
    Press,
    Release,
    Drag,
    Motion,
}

/// Encodes a mouse event into SGR (`1006`) or X10 (`1000`) escape sequences
/// when the terminal has an active mouse reporting mode.
pub fn encode_mouse_event(
    button: MouseButtonKind,
    kind: MouseEventKind,
    col_1based: usize,
    row_1based: usize,
    shift: bool,
    alt: bool,
    ctrl: bool,
    mode: TermMode,
) -> Option<String> {
    if !mode.intersects(TermMode::MOUSE_MODE) {
        return None;
    }

    match kind {
        MouseEventKind::Drag if !mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) => {
            return None;
        }
        MouseEventKind::Motion if !mode.contains(TermMode::MOUSE_MOTION) => {
            return None;
        }
        _ => {}
    }

    let mut cb: u8 = match button {
        MouseButtonKind::Left => 0,
        MouseButtonKind::Middle => 1,
        MouseButtonKind::Right => 2,
        MouseButtonKind::Release => 3,
        MouseButtonKind::WheelUp => 64,
        MouseButtonKind::WheelDown => 65,
    };

    if matches!(kind, MouseEventKind::Drag | MouseEventKind::Motion) {
        cb |= 32;
    }
    if shift {
        cb |= 4;
    }
    if alt {
        cb |= 8;
    }
    if ctrl {
        cb |= 16;
    }

    let col = col_1based.max(1);
    let row = row_1based.max(1);

    if mode.contains(TermMode::SGR_MOUSE) {
        let suffix = match kind {
            MouseEventKind::Release => 'm',
            _ => 'M',
        };
        Some(format!("\x1b[<{cb};{col};{row}{suffix}"))
    } else {
        // X10 encoding in UTF-8 String is only single-byte safe for 7-bit ASCII (<= 95 -> byte <= 127)
        if col > 95 || row > 95 || cb > 95 {
            return None;
        }
        let b = (cb + 32) as char;
        let x = (col as u8 + 32) as char;
        let y = (row as u8 + 32) as char;
        Some(format!("\x1b[M{b}{x}{y}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_sgr_mouse_press_and_release() {
        let mode = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(
            encode_mouse_event(
                MouseButtonKind::Left,
                MouseEventKind::Press,
                10,
                5,
                false,
                false,
                false,
                mode
            ),
            Some("\x1b[<0;10;5M".to_string())
        );
        assert_eq!(
            encode_mouse_event(
                MouseButtonKind::Left,
                MouseEventKind::Release,
                10,
                5,
                false,
                false,
                false,
                mode
            ),
            Some("\x1b[<0;10;5m".to_string())
        );
    }

    #[test]
    fn encodes_x10_wheel_and_ignores_motion_when_disabled() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(
            encode_mouse_event(
                MouseButtonKind::WheelUp,
                MouseEventKind::Press,
                1,
                1,
                false,
                false,
                false,
                mode
            ),
            Some("\x1b[M`!!".to_string())
        );
        assert_eq!(
            encode_mouse_event(
                MouseButtonKind::Left,
                MouseEventKind::Motion,
                1,
                1,
                false,
                false,
                false,
                mode
            ),
            None
        );
        // Out-of-range X10 coordinates (> 95) are rejected rather than UTF-8 mangled
        assert_eq!(
            encode_mouse_event(
                MouseButtonKind::Left,
                MouseEventKind::Press,
                96,
                10,
                false,
                false,
                false,
                mode
            ),
            None
        );
    }
}
