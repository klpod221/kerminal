// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedUrl {
    pub start_col: usize,
    pub end_col: usize,
    pub url: String,
}

fn url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"https?://[^\s<>"'`]+"#).unwrap())
}

fn trim_url_trailing(mut s: &str) -> &str {
    loop {
        if let Some(stripped) = s.strip_suffix(['.', ',', ';', ':']) {
            s = stripped;
            continue;
        }
        if s.ends_with(')') && s.matches(')').count() > s.matches('(').count() {
            s = &s[..s.len() - 1];
            continue;
        }
        if s.ends_with(']') && s.matches(']').count() > s.matches('[').count() {
            s = &s[..s.len() - 1];
            continue;
        }
        break;
    }
    s
}

/// Finds a clickable HTTP(S) URL on `line_text` covering character column `col`.
pub fn find_url_at_col(line_text: &str, col: usize) -> Option<DetectedUrl> {
    if line_text.is_empty() {
        return None;
    }

    for m in url_regex().find_iter(line_text) {
        let trimmed = trim_url_trailing(m.as_str());
        if trimmed.is_empty() {
            continue;
        }
        let start_col = line_text[..m.start()].chars().count();
        let len_cols = trimmed.chars().count();
        let end_col = start_col + len_cols;
        if col >= start_col && col < end_col {
            return Some(DetectedUrl {
                start_col,
                end_col,
                url: trimmed.to_string(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_url_and_trims_punctuation() {
        let line = "See https://github.com/klpod221/kerminal, thanks!";
        let found = find_url_at_col(line, 10).expect("should find URL");
        assert_eq!(found.url, "https://github.com/klpod221/kerminal");
        assert_eq!(found.start_col, 4);
        assert_eq!(found.end_col, 40);
        assert!(find_url_at_col(line, 1).is_none());
        assert!(find_url_at_col(line, 40).is_none());
    }

    #[test]
    fn preserves_balanced_parentheses_in_urls() {
        let line = "(see https://en.wikipedia.org/wiki/Rust_(programming_language)).";
        let found = find_url_at_col(line, 10).expect("should find wikipedia URL");
        assert_eq!(
            found.url,
            "https://en.wikipedia.org/wiki/Rust_(programming_language)"
        );
    }
}
