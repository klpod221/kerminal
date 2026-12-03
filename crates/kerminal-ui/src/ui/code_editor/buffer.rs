// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextPos {
    pub line: usize,
    pub col: usize,
}

impl TextPos {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

#[derive(Clone)]
struct BufferSnapshot {
    lines: Vec<String>,
    cursor: TextPos,
    anchor: Option<TextPos>,
}

const MAX_UNDO_SNAPSHOTS: usize = 200;

/// Multi-line UTF-8-safe text buffer with selection, undo/redo, auto-indent, and find/replace.
pub struct CodeBuffer {
    lines: Vec<String>,
    cursor: TextPos,
    anchor: Option<TextPos>,
    undo_stack: Vec<BufferSnapshot>,
    redo_stack: Vec<BufferSnapshot>,
    generation: u64,
    saved_generation: u64,
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn char_to_byte(s: &str, col: usize) -> usize {
    s.char_indices()
        .nth(col)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn slice_chars(s: &str, start_col: usize, end_col: usize) -> &str {
    let b0 = char_to_byte(s, start_col);
    let b1 = char_to_byte(s, end_col);
    &s[b0..b1]
}

impl CodeBuffer {
    pub fn from_str(text: &str) -> Self {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines: Vec<String> = normalized.split('\n').map(ToOwned::to_owned).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        Self {
            lines,
            cursor: TextPos::new(0, 0),
            anchor: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            generation: 0,
            saved_generation: 0,
        }
    }

    #[allow(dead_code)]
    pub fn reset(&mut self, text: &str) {
        *self = Self::from_str(text);
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn cursor(&self) -> TextPos {
        self.cursor
    }

    pub fn is_dirty(&self) -> bool {
        self.generation != self.saved_generation
    }

    pub fn mark_saved(&mut self) {
        self.saved_generation = self.generation;
    }

    pub fn selection_range(&self) -> Option<(TextPos, TextPos)> {
        let a = self.anchor?;
        if a == self.cursor {
            return None;
        }
        if a < self.cursor {
            Some((a, self.cursor))
        } else {
            Some((self.cursor, a))
        }
    }

    fn clamp_pos(&self, pos: TextPos) -> TextPos {
        let line = pos.line.min(self.lines.len().saturating_sub(1));
        let col = pos.col.min(char_len(&self.lines[line]));
        TextPos::new(line, col)
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_SNAPSHOTS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(BufferSnapshot {
            lines: self.lines.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
        });
        self.redo_stack.clear();
        self.generation += 1;
    }

    fn delete_selection_internal(&mut self) -> bool {
        let Some((start, end)) = self.selection_range() else {
            return false;
        };
        if start.line == end.line {
            let line = &mut self.lines[start.line];
            let b0 = char_to_byte(line, start.col);
            let b1 = char_to_byte(line, end.col);
            line.replace_range(b0..b1, "");
        } else {
            let prefix = slice_chars(&self.lines[start.line], 0, start.col).to_string();
            let suffix =
                slice_chars(&self.lines[end.line], end.col, char_len(&self.lines[end.line]))
                    .to_string();
            self.lines[start.line] = format!("{prefix}{suffix}");
            self.lines.drain((start.line + 1)..=end.line);
        }
        self.cursor = start;
        self.anchor = None;
        true
    }

    pub fn insert_text(&mut self, text: &str) {
        self.push_undo();
        self.delete_selection_internal();

        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let parts: Vec<&str> = normalized.split('\n').collect();
        let line_idx = self.cursor.line;
        let b_idx = char_to_byte(&self.lines[line_idx], self.cursor.col);

        if parts.len() == 1 {
            self.lines[line_idx].insert_str(b_idx, parts[0]);
            self.cursor.col += char_len(parts[0]);
        } else {
            let before = self.lines[line_idx][..b_idx].to_string();
            let after = self.lines[line_idx][b_idx..].to_string();
            self.lines[line_idx] = format!("{before}{}", parts[0]);
            for (offset, mid) in parts[1..(parts.len() - 1)].iter().enumerate() {
                self.lines.insert(line_idx + 1 + offset, (*mid).to_string());
            }
            let last_part = parts[parts.len() - 1];
            let last_line_idx = line_idx + parts.len() - 1;
            self.lines.insert(last_line_idx, format!("{last_part}{after}"));
            self.cursor = TextPos::new(last_line_idx, char_len(last_part));
        }
        self.anchor = None;
    }

    pub fn insert_newline(&mut self) {
        self.push_undo();
        self.delete_selection_internal();

        let line_idx = self.cursor.line;
        let b_idx = char_to_byte(&self.lines[line_idx], self.cursor.col);
        let indent: String = self.lines[line_idx]
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let indent_len = char_len(&indent);

        let before = self.lines[line_idx][..b_idx].to_string();
        let after = self.lines[line_idx][b_idx..].to_string();
        self.lines[line_idx] = before;
        self.lines.insert(line_idx + 1, format!("{indent}{after}"));
        self.cursor = TextPos::new(line_idx + 1, indent_len);
        self.anchor = None;
    }

    pub fn insert_tab(&mut self) {
        self.insert_text("    ");
    }

    pub fn backspace(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection_internal();
            return;
        }
        if self.cursor.line == 0 && self.cursor.col == 0 {
            return;
        }
        self.push_undo();
        if self.cursor.col > 0 {
            let line = &mut self.lines[self.cursor.line];
            let b0 = char_to_byte(line, self.cursor.col - 1);
            let b1 = char_to_byte(line, self.cursor.col);
            line.replace_range(b0..b1, "");
            self.cursor.col -= 1;
        } else {
            let cur_line = self.lines.remove(self.cursor.line);
            let prev_idx = self.cursor.line - 1;
            let prev_len = char_len(&self.lines[prev_idx]);
            self.lines[prev_idx].push_str(&cur_line);
            self.cursor = TextPos::new(prev_idx, prev_len);
        }
    }

    pub fn delete(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection_internal();
            return;
        }
        let line_idx = self.cursor.line;
        let line_len = char_len(&self.lines[line_idx]);
        if self.cursor.col < line_len {
            self.push_undo();
            let line = &mut self.lines[line_idx];
            let b0 = char_to_byte(line, self.cursor.col);
            let b1 = char_to_byte(line, self.cursor.col + 1);
            line.replace_range(b0..b1, "");
        } else if line_idx + 1 < self.lines.len() {
            self.push_undo();
            let next_line = self.lines.remove(line_idx + 1);
            self.lines[line_idx].push_str(&next_line);
        }
    }

    pub fn set_cursor(&mut self, pos: TextPos, extend: bool) {
        let clamped = self.clamp_pos(pos);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = clamped;
    }

    pub fn move_left(&mut self, extend: bool) {
        if !extend {
            if let Some((start, _)) = self.selection_range() {
                self.cursor = start;
                self.anchor = None;
                return;
            }
        }
        let next = if self.cursor.col > 0 {
            TextPos::new(self.cursor.line, self.cursor.col - 1)
        } else if self.cursor.line > 0 {
            let prev = self.cursor.line - 1;
            TextPos::new(prev, char_len(&self.lines[prev]))
        } else {
            self.cursor
        };
        self.set_cursor(next, extend);
    }

    pub fn move_right(&mut self, extend: bool) {
        if !extend {
            if let Some((_, end)) = self.selection_range() {
                self.cursor = end;
                self.anchor = None;
                return;
            }
        }
        let cur_len = char_len(&self.lines[self.cursor.line]);
        let next = if self.cursor.col < cur_len {
            TextPos::new(self.cursor.line, self.cursor.col + 1)
        } else if self.cursor.line + 1 < self.lines.len() {
            TextPos::new(self.cursor.line + 1, 0)
        } else {
            self.cursor
        };
        self.set_cursor(next, extend);
    }

    pub fn move_up(&mut self, extend: bool) {
        let next = if self.cursor.line > 0 {
            TextPos::new(self.cursor.line - 1, self.cursor.col)
        } else {
            TextPos::new(0, 0)
        };
        self.set_cursor(next, extend);
    }

    pub fn move_down(&mut self, extend: bool) {
        let last = self.lines.len().saturating_sub(1);
        let next = if self.cursor.line < last {
            TextPos::new(self.cursor.line + 1, self.cursor.col)
        } else {
            TextPos::new(last, char_len(&self.lines[last]))
        };
        self.set_cursor(next, extend);
    }

    pub fn move_home(&mut self, extend: bool) {
        let next = TextPos::new(self.cursor.line, 0);
        self.set_cursor(next, extend);
    }

    pub fn move_end(&mut self, extend: bool) {
        let len = char_len(&self.lines[self.cursor.line]);
        let next = TextPos::new(self.cursor.line, len);
        self.set_cursor(next, extend);
    }

    pub fn move_page_up(&mut self, page_lines: usize, extend: bool) {
        let line = self.cursor.line.saturating_sub(page_lines);
        self.set_cursor(TextPos::new(line, self.cursor.col), extend);
    }

    pub fn move_page_down(&mut self, page_lines: usize, extend: bool) {
        let last = self.lines.len().saturating_sub(1);
        let line = (self.cursor.line + page_lines).min(last);
        self.set_cursor(TextPos::new(line, self.cursor.col), extend);
    }

    pub fn select_all(&mut self) {
        let last = self.lines.len().saturating_sub(1);
        let end_col = char_len(&self.lines[last]);
        self.anchor = Some(TextPos::new(0, 0));
        self.cursor = TextPos::new(last, end_col);
    }

    pub fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection_range()?;
        if start.line == end.line {
            Some(slice_chars(&self.lines[start.line], start.col, end.col).to_string())
        } else {
            let mut out = Vec::new();
            let first = &self.lines[start.line];
            out.push(slice_chars(first, start.col, char_len(first)).to_string());
            for l in (start.line + 1)..end.line {
                out.push(self.lines[l].clone());
            }
            let last = &self.lines[end.line];
            out.push(slice_chars(last, 0, end.col).to_string());
            Some(out.join("\n"))
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(snap) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(BufferSnapshot {
            lines: self.lines.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
        });
        self.lines = snap.lines;
        self.cursor = snap.cursor;
        self.anchor = snap.anchor;
        self.generation = self.generation.wrapping_sub(1);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(snap) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(BufferSnapshot {
            lines: self.lines.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
        });
        self.lines = snap.lines;
        self.cursor = snap.cursor;
        self.anchor = snap.anchor;
        self.generation += 1;
        true
    }

    pub fn find_matches(&self, query: &str, case_sensitive: bool) -> Vec<(usize, usize, usize)> {
        if query.is_empty() {
            return Vec::new();
        }
        let needle = if case_sensitive {
            query.to_string()
        } else {
            query.to_lowercase()
        };
        let needle_chars = char_len(&needle);
        let mut matches = Vec::new();

        for (line_idx, line) in self.lines.iter().enumerate() {
            let haystack = if case_sensitive {
                line.clone()
            } else {
                line.to_lowercase()
            };
            let mut search_byte = 0usize;
            while let Some(found_rel) = haystack[search_byte..].find(&needle) {
                let match_byte = search_byte + found_rel;
                let start_col = haystack[..match_byte].chars().count();
                let end_col = start_col + needle_chars;
                matches.push((line_idx, start_col, end_col));
                search_byte = match_byte + needle.len().max(1);
            }
        }
        matches
    }

    pub fn replace_match(
        &mut self,
        line: usize,
        start_col: usize,
        end_col: usize,
        replacement: &str,
    ) {
        if line >= self.lines.len() {
            return;
        }
        self.push_undo();
        let l = &mut self.lines[line];
        let b0 = char_to_byte(l, start_col);
        let b1 = char_to_byte(l, end_col);
        l.replace_range(b0..b1, replacement);
        self.cursor = TextPos::new(line, start_col + char_len(replacement));
        self.anchor = None;
    }

    pub fn replace_all(&mut self, query: &str, replacement: &str, case_sensitive: bool) -> usize {
        let matches = self.find_matches(query, case_sensitive);
        if matches.is_empty() {
            return 0;
        }
        self.push_undo();
        let count = matches.len();
        for (line, start_col, end_col) in matches.into_iter().rev() {
            let l = &mut self.lines[line];
            let b0 = char_to_byte(l, start_col);
            let b1 = char_to_byte(l, end_col);
            l.replace_range(b0..b1, replacement);
        }
        self.anchor = None;
        self.cursor = self.clamp_pos(self.cursor);
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_newline_preserves_indent_and_backspace_merges_lines() {
        let mut buf = CodeBuffer::from_str("    let x = 1;");
        assert!(!buf.is_dirty());
        buf.set_cursor(TextPos::new(0, 14), false);
        buf.insert_newline();
        buf.insert_text("let y = 2;");
        assert_eq!(buf.lines(), &["    let x = 1;", "    let y = 2;"]);
        assert!(buf.is_dirty());

        buf.set_cursor(TextPos::new(1, 0), false);
        buf.backspace();
        assert_eq!(buf.text(), "    let x = 1;    let y = 2;");
    }

    #[test]
    fn undo_redo_and_selection_deletion_work() {
        let mut buf = CodeBuffer::from_str("hello world");
        buf.set_cursor(TextPos::new(0, 6), false);
        buf.set_cursor(TextPos::new(0, 11), true);
        assert_eq!(buf.selected_text().as_deref(), Some("world"));
        buf.insert_text("rust");
        assert_eq!(buf.text(), "hello rust");

        assert!(buf.undo());
        assert_eq!(buf.text(), "hello world");
        assert!(buf.redo());
        assert_eq!(buf.text(), "hello rust");
    }

    #[test]
    fn find_and_replace_all_handles_multiple_matches() {
        let mut buf = CodeBuffer::from_str("foo bar foo\nFOO baz");
        let matches = buf.find_matches("foo", false);
        assert_eq!(matches, vec![(0, 0, 3), (0, 8, 11), (1, 0, 3)]);

        let replaced = buf.replace_all("foo", "qux", false);
        assert_eq!(replaced, 3);
        assert_eq!(buf.text(), "qux bar qux\nqux baz");
    }
}
