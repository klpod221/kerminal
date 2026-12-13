// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lightweight keyword highlighting for common log severity markers in terminal output.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeywordSpan {
    pub start_col: usize,
    pub end_col: usize,
    pub bg_rgba: u32,
}

fn rules() -> &'static Vec<(Regex, u32)> {
    static RULES: OnceLock<Vec<(Regex, u32)>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            (
                Regex::new(r"\b(?:ERROR|FATAL|PANIC|CRITICAL|FAILED)\b").unwrap(),
                0xef444438,
            ),
            (Regex::new(r"\b(?:WARN|WARNING)\b").unwrap(), 0xf59e0b30),
            (Regex::new(r"\b(?:SUCCESS|PASSED)\b").unwrap(), 0x22c55e28),
        ]
    })
}

/// Finds non-overlapping column ranges matching severity keywords in a single terminal line.
pub fn find_keyword_spans(line: &str) -> Vec<KeywordSpan> {
    if line.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    for (re, bg_rgba) in rules() {
        for m in re.find_iter(line) {
            let start_col = line[..m.start()].chars().count();
            let end_col = start_col + m.as_str().chars().count();
            spans.push(KeywordSpan {
                start_col,
                end_col,
                bg_rgba: *bg_rgba,
            });
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_severity_keywords_with_word_boundaries() {
        let spans = find_keyword_spans("ok ERROR WARN SUCCESS INFO_ERROR warned");
        assert_eq!(spans.len(), 3);
        assert_eq!((spans[0].start_col, spans[0].end_col), (3, 8));
        assert_eq!((spans[1].start_col, spans[1].end_col), (9, 13));
        assert_eq!((spans[2].start_col, spans[2].end_col), (14, 21));
    }

    #[test]
    fn computes_char_columns_with_utf8_prefix() {
        let spans = find_keyword_spans("lỗi ERROR");
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].start_col, spans[0].end_col), (4, 9));
    }
}
