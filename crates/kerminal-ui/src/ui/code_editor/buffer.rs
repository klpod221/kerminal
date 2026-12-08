// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::VecDeque;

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
struct UndoDelta {
    start_line: usize,
    old_lines: Vec<String>,
    new_lines: Vec<String>,
    old_cursor: TextPos,
    old_anchor: Option<TextPos>,
    new_cursor: TextPos,
    new_anchor: Option<TextPos>,
    old_revision: u64,
    new_revision: u64,
}

const MAX_UNDO_SNAPSHOTS: usize = 200;

/// Multi-line UTF-8-safe text buffer with selection, undo/redo, auto-indent, and find/replace.
pub struct CodeBuffer {
    lines: Vec<String>,
    cursor: TextPos,
    anchor: Option<TextPos>,
    undo_stack: VecDeque<UndoDelta>,
    redo_stack: Vec<UndoDelta>,
    revision: u64,
    saved_revision: u64,
    next_revision: u64,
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
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            revision: 0,
            saved_revision: 0,
            next_revision: 1,
        }
    }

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
        self.revision != self.saved_revision
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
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

    fn with_delta(&mut self, start_line: usize, old_end_excl: usize, f: impl FnOnce(&mut Self) -> usize) {
        let old_lines = self.lines[start_line..old_end_excl].to_vec();
        let old_cursor = self.cursor;
        let old_anchor = self.anchor;
        let old_revision = self.revision;

        let new_end_excl = f(self);

        let new_lines = self.lines[start_line..new_end_excl].to_vec();
        let new_revision = self.next_revision;
        self.next_revision += 1;
        self.revision = new_revision;

        if self.undo_stack.len() >= MAX_UNDO_SNAPSHOTS {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(UndoDelta {
            start_line,
            old_lines,
            new_lines,
            old_cursor,
            old_anchor,
            new_cursor: self.cursor,
            new_anchor: self.anchor,
            old_revision,
            new_revision,
        });
        self.redo_stack.clear();
    }

    fn edit_range(&self) -> (usize, usize) {
        if let Some((start, end)) = self.selection_range() {
            (start.line, end.line + 1)
        } else {
            (self.cursor.line, self.cursor.line + 1)
        }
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
        let (start_line, old_end_excl) = self.edit_range();
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let parts: Vec<&str> = normalized.split('\n').collect();
        let delta_lines = parts.len();
        self.with_delta(start_line, old_end_excl, |this| {
            this.delete_selection_internal();
            let line_idx = this.cursor.line;
            let b_idx = char_to_byte(&this.lines[line_idx], this.cursor.col);

            if delta_lines == 1 {
                this.lines[line_idx].insert_str(b_idx, parts[0]);
                this.cursor.col += char_len(parts[0]);
            } else {
                let before = this.lines[line_idx][..b_idx].to_string();
                let after = this.lines[line_idx][b_idx..].to_string();
                this.lines[line_idx] = format!("{before}{}", parts[0]);
                for (offset, mid) in parts[1..(parts.len() - 1)].iter().enumerate() {
                    this.lines.insert(line_idx + 1 + offset, (*mid).to_string());
                }
                let last_part = parts[parts.len() - 1];
                let last_line_idx = line_idx + parts.len() - 1;
                this.lines.insert(last_line_idx, format!("{last_part}{after}"));
                this.cursor = TextPos::new(last_line_idx, char_len(last_part));
            }
            this.anchor = None;
            start_line + delta_lines
        });
    }

    pub fn insert_newline(&mut self) {
        let (start_line, old_end_excl) = self.edit_range();
        self.with_delta(start_line, old_end_excl, |this| {
            this.delete_selection_internal();

            let line_idx = this.cursor.line;
            let b_idx = char_to_byte(&this.lines[line_idx], this.cursor.col);
            let indent: String = this.lines[line_idx]
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let indent_len = char_len(&indent);

            let before = this.lines[line_idx][..b_idx].to_string();
            let after = this.lines[line_idx][b_idx..].to_string();
            this.lines[line_idx] = before;
            this.lines.insert(line_idx + 1, format!("{indent}{after}"));
            this.cursor = TextPos::new(line_idx + 1, indent_len);
            this.anchor = None;
            start_line + 2
        });
    }

    pub fn insert_tab(&mut self) {
        self.insert_text("    ");
    }

    pub fn backspace(&mut self) {
        if self.selection_range().is_some() {
            let (start_line, old_end_excl) = self.edit_range();
            self.with_delta(start_line, old_end_excl, |this| {
                this.delete_selection_internal();
                start_line + 1
            });
            return;
        }
        if self.cursor.line == 0 && self.cursor.col == 0 {
            return;
        }
        if self.cursor.col > 0 {
            let start_line = self.cursor.line;
            self.with_delta(start_line, start_line + 1, |this| {
                let line = &mut this.lines[this.cursor.line];
                let b0 = char_to_byte(line, this.cursor.col - 1);
                let b1 = char_to_byte(line, this.cursor.col);
                line.replace_range(b0..b1, "");
                this.cursor.col -= 1;
                start_line + 1
            });
        } else {
            let prev_idx = self.cursor.line - 1;
            self.with_delta(prev_idx, self.cursor.line + 1, |this| {
                let cur_line = this.lines.remove(this.cursor.line);
                let prev_len = char_len(&this.lines[prev_idx]);
                this.lines[prev_idx].push_str(&cur_line);
                this.cursor = TextPos::new(prev_idx, prev_len);
                prev_idx + 1
            });
        }
    }

    pub fn delete(&mut self) {
        if self.selection_range().is_some() {
            let (start_line, old_end_excl) = self.edit_range();
            self.with_delta(start_line, old_end_excl, |this| {
                this.delete_selection_internal();
                start_line + 1
            });
            return;
        }
        let line_idx = self.cursor.line;
        let line_len = char_len(&self.lines[line_idx]);
        if self.cursor.col < line_len {
            self.with_delta(line_idx, line_idx + 1, |this| {
                let line = &mut this.lines[line_idx];
                let b0 = char_to_byte(line, this.cursor.col);
                let b1 = char_to_byte(line, this.cursor.col + 1);
                line.replace_range(b0..b1, "");
                line_idx + 1
            });
        } else if line_idx + 1 < self.lines.len() {
            self.with_delta(line_idx, line_idx + 2, |this| {
                let next_line = this.lines.remove(line_idx + 1);
                this.lines[line_idx].push_str(&next_line);
                line_idx + 1
            });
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
        let Some(delta) = self.undo_stack.pop_back() else {
            return false;
        };
        self.lines.splice(
            delta.start_line..(delta.start_line + delta.new_lines.len()),
            delta.old_lines.clone(),
        );
        self.cursor = delta.old_cursor;
        self.anchor = delta.old_anchor;
        self.revision = delta.old_revision;
        self.redo_stack.push(delta);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(delta) = self.redo_stack.pop() else {
            return false;
        };
        self.lines.splice(
            delta.start_line..(delta.start_line + delta.old_lines.len()),
            delta.new_lines.clone(),
        );
        self.cursor = delta.new_cursor;
        self.anchor = delta.new_anchor;
        self.revision = delta.new_revision;
        self.undo_stack.push_back(delta);
        true
    }

    pub fn find_matches(&self, query: &str, case_sensitive: bool) -> Vec<(usize, usize, usize)> {
        if query.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        if case_sensitive {
            let needle_chars = char_len(query);
            for (line_idx, line) in self.lines.iter().enumerate() {
                let mut search_byte = 0usize;
                while let Some(found_rel) = line[search_byte..].find(query) {
                    let match_byte = search_byte + found_rel;
                    let start_col = line[..match_byte].chars().count();
                    let end_col = start_col + needle_chars;
                    matches.push((line_idx, start_col, end_col));
                    search_byte = match_byte + query.len().max(1);
                }
            }
        } else {
            let query_lower: Vec<String> = query.chars().map(|c| c.to_lowercase().to_string()).collect();
            let needle_len = query_lower.len();
            for (line_idx, line) in self.lines.iter().enumerate() {
                let line_chars: Vec<char> = line.chars().collect();
                if line_chars.len() < needle_len {
                    continue;
                }
                let mut col = 0usize;
                while col + needle_len <= line_chars.len() {
                    let matched = (0..needle_len)
                        .all(|j| line_chars[col + j].to_lowercase().to_string() == query_lower[j]);
                    if matched {
                        matches.push((line_idx, col, col + needle_len));
                        col += needle_len.max(1);
                    } else {
                        col += 1;
                    }
                }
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
        let normalized = replacement.replace("\r\n", "\n").replace('\r', "\n");
        let rep_parts: Vec<&str> = normalized.split('\n').collect();
        self.with_delta(line, line + 1, |this| {
            let l = &this.lines[line];
            let b0 = char_to_byte(l, start_col);
            let b1 = char_to_byte(l, end_col);
            let prefix = l[..b0].to_string();
            let suffix = l[b1..].to_string();
            if rep_parts.len() == 1 {
                this.lines[line] = format!("{prefix}{}{suffix}", rep_parts[0]);
                this.cursor = TextPos::new(line, start_col + char_len(rep_parts[0]));
            } else {
                let mut new_lines = Vec::with_capacity(rep_parts.len());
                new_lines.push(format!("{prefix}{}", rep_parts[0]));
                for mid in &rep_parts[1..rep_parts.len() - 1] {
                    new_lines.push((*mid).to_string());
                }
                let last_part = rep_parts[rep_parts.len() - 1];
                new_lines.push(format!("{last_part}{suffix}"));
                let new_line_idx = line + rep_parts.len() - 1;
                this.lines.splice(line..=line, new_lines);
                this.cursor = TextPos::new(new_line_idx, char_len(last_part));
            }
            this.anchor = None;
            line + rep_parts.len()
        });
    }

    pub fn replace_all(&mut self, query: &str, replacement: &str, case_sensitive: bool) -> usize {
        let matches = self.find_matches(query, case_sensitive);
        if matches.is_empty() {
            return 0;
        }
        let normalized = replacement.replace("\r\n", "\n").replace('\r', "\n");
        let count = matches.len();
        let min_line = matches.first().map(|m| m.0).unwrap_or(0);
        let max_line = matches.last().map(|m| m.0).unwrap_or(0);
        let extra_lines = normalized.matches('\n').count() * count;
        self.with_delta(min_line, max_line + 1, |this| {
            for (line, start_col, end_col) in matches.into_iter().rev() {
                if normalized.contains('\n') {
                    let l = &this.lines[line];
                    let b0 = char_to_byte(l, start_col);
                    let b1 = char_to_byte(l, end_col);
                    let combined = format!("{}{}{}", &l[..b0], normalized, &l[b1..]);
                    let rep_lines: Vec<String> = combined.split('\n').map(ToOwned::to_owned).collect();
                    this.lines.splice(line..=line, rep_lines);
                } else {
                    let l = &mut this.lines[line];
                    let b0 = char_to_byte(l, start_col);
                    let b1 = char_to_byte(l, end_col);
                    l.replace_range(b0..b1, &normalized);
                }
            }
            this.anchor = None;
            this.cursor = this.clamp_pos(this.cursor);
            max_line + 1 + extra_lines
        });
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

    #[test]
    fn is_dirty_tracks_revision_across_branching_undo_and_multiline_replace() {
        let mut buf = CodeBuffer::from_str("abc");
        buf.insert_text("1");
        buf.mark_saved();
        assert!(!buf.is_dirty());
        assert!(buf.undo());
        assert!(buf.is_dirty());
        buf.insert_text("2");
        assert!(buf.is_dirty());
        assert!(!buf.redo());

        buf.replace_match(0, 0, 4, "x\ny");
        assert_eq!(buf.lines(), &["x".to_string(), "y".to_string()]);
    }
}
