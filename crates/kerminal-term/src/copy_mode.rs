// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard-driven Vi Copy Mode state machine for terminal viewport navigation and yanking.

#[derive(Debug, Default, Clone)]
pub struct CopyModeState {
    active: bool,
    pub row: usize,
    pub col: usize,
    anchor: Option<(usize, usize)>,
    line_mode: bool,
}

impl CopyModeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enter(&mut self, cursor_row: usize, cursor_col: usize, rows: usize, cols: usize) {
        self.active = true;
        self.row = cursor_row.min(rows.saturating_sub(1));
        self.col = cursor_col.min(cols.saturating_sub(1));
        self.anchor = None;
        self.line_mode = false;
    }

    pub fn exit(&mut self) {
        self.active = false;
        self.anchor = None;
        self.line_mode = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn cursor(&self) -> Option<(usize, usize)> {
        self.active.then_some((self.row, self.col))
    }

    pub fn mode_label(&self) -> &'static str {
        if self.anchor.is_none() {
            "VI COPY"
        } else if self.line_mode {
            "VI LINE"
        } else {
            "VI VISUAL"
        }
    }

    pub fn move_left(&mut self) {
        self.col = self.col.saturating_sub(1);
    }

    pub fn move_right(&mut self, cols: usize) {
        self.col = (self.col + 1).min(cols.saturating_sub(1));
    }

    pub fn move_up(&mut self, n: usize) {
        self.row = self.row.saturating_sub(n);
    }

    pub fn move_down(&mut self, n: usize, rows: usize) {
        self.row = (self.row + n).min(rows.saturating_sub(1));
    }

    pub fn move_line_start(&mut self) {
        self.col = 0;
    }

    pub fn move_line_end(&mut self, cols: usize) {
        self.col = cols.saturating_sub(1);
    }

    pub fn move_top(&mut self) {
        self.row = 0;
        self.col = 0;
    }

    pub fn move_bottom(&mut self, rows: usize) {
        self.row = rows.saturating_sub(1);
    }

    pub fn move_word_forward(&mut self, line: &str, cols: usize) {
        let chars: Vec<char> = line.chars().collect();
        let max_col = cols.saturating_sub(1);
        let mut i = self.col.min(chars.len());
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        self.col = i.min(max_col);
    }

    pub fn move_word_backward(&mut self, line: &str) {
        let chars: Vec<char> = line.chars().collect();
        let mut i = self.col.min(chars.len());
        if i == 0 {
            return;
        }
        i -= 1;
        while i > 0 && chars[i].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !chars[i - 1].is_whitespace() {
            i -= 1;
        }
        self.col = i;
    }

    pub fn toggle_visual(&mut self) {
        if self.anchor.is_some() && !self.line_mode {
            self.anchor = None;
        } else {
            self.anchor = Some((self.row, self.col));
            self.line_mode = false;
        }
    }

    pub fn toggle_line_visual(&mut self) {
        if self.anchor.is_some() && self.line_mode {
            self.anchor = None;
            self.line_mode = false;
        } else {
            self.anchor = Some((self.row, self.col));
            self.line_mode = true;
        }
    }

    pub fn selection_bounds(&self, cols: usize) -> Option<((usize, usize), (usize, usize))> {
        if !self.active {
            return None;
        }
        let anchor = self.anchor?;
        let cur = (self.row, self.col);
        let (start, end) = if anchor <= cur {
            (anchor, cur)
        } else {
            (cur, anchor)
        };
        if self.line_mode {
            Some(((start.0, 0), (end.0, cols.saturating_sub(1))))
        } else {
            Some((start, end))
        }
    }

    pub fn extract_yank(&self, lines: &[String], cols: usize) -> String {
        let Some(((sr, sc), (er, ec))) = self.selection_bounds(cols) else {
            return lines
                .get(self.row)
                .map(|l| l.trim_end().to_string())
                .unwrap_or_default();
        };

        let mut out = Vec::new();
        for r in sr..=er {
            let Some(line) = lines.get(r) else { continue };
            let chars: Vec<char> = line.chars().collect();
            let c_start = if r == sr { sc } else { 0 }.min(chars.len());
            let c_end = if r == er { ec + 1 } else { chars.len() }.min(chars.len());
            if c_start <= c_end {
                let slice: String = chars[c_start..c_end].iter().collect();
                out.push(if r == er || r != sr {
                    slice.trim_end().to_string()
                } else {
                    slice
                });
            }
        }
        out.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_and_clamping_respect_bounds() {
        let mut cm = CopyModeState::new();
        cm.enter(1, 2, 5, 10);
        assert_eq!(cm.mode_label(), "VI COPY");
        cm.move_up(10);
        cm.move_left();
        cm.move_left();
        cm.move_left();
        assert_eq!(cm.cursor(), Some((0, 0)));
        cm.move_down(100, 5);
        cm.move_line_end(10);
        assert_eq!(cm.cursor(), Some((4, 9)));
    }

    #[test]
    fn visual_and_line_yank_extract_expected_text() {
        let lines = vec![
            "hello world".to_string(),
            "second line here".to_string(),
        ];
        let mut cm = CopyModeState::new();
        cm.enter(0, 0, 2, 20);
        assert_eq!(cm.extract_yank(&lines, 20), "hello world");

        cm.toggle_visual();
        assert_eq!(cm.mode_label(), "VI VISUAL");
        cm.col = 4;
        assert_eq!(cm.extract_yank(&lines, 20), "hello");

        cm.toggle_line_visual();
        assert_eq!(cm.mode_label(), "VI LINE");
        cm.move_down(1, 2);
        assert_eq!(cm.extract_yank(&lines, 20), "hello world\nsecond line here");
    }

    #[test]
    fn word_navigation_jumps_between_words() {
        let line = "alpha   beta gamma";
        let mut cm = CopyModeState::new();
        cm.enter(0, 0, 1, 40);
        cm.move_word_forward(line, 40);
        assert_eq!(cm.col, 8);
        cm.move_word_forward(line, 40);
        assert_eq!(cm.col, 13);
        cm.move_word_backward(line);
        assert_eq!(cm.col, 8);
    }
}
