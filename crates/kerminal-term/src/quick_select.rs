// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Extracts copyable tokens (URLs, paths, IPv4 addresses, UUIDs, git hashes) from terminal lines.

use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

/// A Quick Select match anchored to its viewport row and character column span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickSelectMatch {
    pub row: usize,
    pub start_col: usize,
    pub end_col: usize,
    pub text: String,
    pub hint: char,
}

struct QuickSelectPatterns {
    url: Regex,
    uuid: Regex,
    ipv4: Regex,
    path: Regex,
    hash: Regex,
}

fn patterns() -> &'static QuickSelectPatterns {
    static PATTERNS: OnceLock<QuickSelectPatterns> = OnceLock::new();
    PATTERNS.get_or_init(|| QuickSelectPatterns {
        url: Regex::new(r#"(?:https?|ssh)://[^\s<>'"\)\]]+"#).unwrap(),
        uuid: Regex::new(
            r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b",
        )
        .unwrap(),
        ipv4: Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}(?::\d{1,5})?\b").unwrap(),
        path: Regex::new(r#"(?:^|[\s'"(\[])(/[A-Za-z0-9._@-]+(?:/[A-Za-z0-9._@-]+)+)"#).unwrap(),
        hash: Regex::new(r"\b[0-9a-f]{7,40}\b").unwrap(),
    })
}

fn push_unique(
    results: &mut Vec<QuickSelectMatch>,
    seen: &mut HashSet<String>,
    row: usize,
    line: &str,
    byte_start: usize,
    raw_text: &str,
    limit: usize,
) {
    if results.len() >= limit {
        return;
    }
    if !seen.insert(raw_text.to_string()) {
        return;
    }
    let start_col = line[..byte_start].chars().count();
    let end_col = start_col + raw_text.chars().count();
    let hint = (b'A' + (results.len() as u8)) as char;
    results.push(QuickSelectMatch {
        row,
        start_col,
        end_col,
        text: raw_text.to_string(),
        hint,
    });
}

/// Returns up to `limit` (capped at 26 for A–Z hints) located tokens visible in the given lines,
/// preferring most recent lines first.
pub fn find_quick_select_matches(lines: &[String], limit: usize) -> Vec<QuickSelectMatch> {
    let cap = limit.min(26);
    if cap == 0 {
        return Vec::new();
    }
    let p = patterns();
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for (row, line) in lines.iter().enumerate().rev() {
        for m in p.url.find_iter(line) {
            let s = m.as_str().trim_end_matches(&['.', ',', ';', ':'][..]);
            push_unique(&mut results, &mut seen, row, line, m.start(), s, cap);
        }
        for m in p.uuid.find_iter(line) {
            push_unique(&mut results, &mut seen, row, line, m.start(), m.as_str(), cap);
        }
        for m in p.ipv4.find_iter(line) {
            push_unique(&mut results, &mut seen, row, line, m.start(), m.as_str(), cap);
        }
        for cap_match in p.path.captures_iter(line) {
            if let Some(m) = cap_match.get(1) {
                push_unique(&mut results, &mut seen, row, line, m.start(), m.as_str(), cap);
            }
        }
        for m in p.hash.find_iter(line) {
            let s = m.as_str();
            let has_digit = s.bytes().any(|b| b.is_ascii_digit());
            let has_alpha = s.bytes().any(|b| matches!(b, b'a'..=b'f'));
            if has_digit && has_alpha {
                push_unique(&mut results, &mut seen, row, line, m.start(), s, cap);
            }
        }
        if results.len() >= cap {
            break;
        }
    }

    results
}

/// Returns up to `limit` unique tokens visible in the given lines, preferring most recent lines.
pub fn extract_quick_select_matches(lines: &[String], limit: usize) -> Vec<String> {
    find_quick_select_matches(lines, limit)
        .into_iter()
        .map(|m| m.text)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_urls_paths_ips_uuids_and_git_hashes() {
        let lines = vec![
            "commit 3f9a1c2d8e4b in /var/log/nginx/access.log".to_string(),
            "connected 192.168.1.42:2222 id=550e8400-e29b-41d4-a716-446655440000".to_string(),
            "see https://example.com/docs and 192.168.1.42:2222".to_string(),
            "ignore deadbeef or 1234567890".to_string(),
        ];
        let matches = extract_quick_select_matches(&lines, 26);
        assert!(matches.contains(&"https://example.com/docs".to_string()));
        assert!(matches.contains(&"192.168.1.42:2222".to_string()));
        assert!(matches.contains(&"550e8400-e29b-41d4-a716-446655440000".to_string()));
        assert!(matches.contains(&"/var/log/nginx/access.log".to_string()));
        assert!(matches.contains(&"3f9a1c2d8e4b".to_string()));
        assert!(!matches.contains(&"deadbeef".to_string()));
        assert!(!matches.contains(&"1234567890".to_string()));
    }

    #[test]
    fn located_matches_record_row_columns_and_hints() {
        let lines = vec![
            "prefix https://example.com/a".to_string(),
            "ok 10.0.0.1".to_string(),
        ];
        let located = find_quick_select_matches(&lines, 26);
        assert_eq!(located.len(), 2);
        assert_eq!(located[0].row, 1);
        assert_eq!(located[0].start_col, 3);
        assert_eq!(located[0].end_col, 11);
        assert_eq!(located[0].hint, 'A');
        assert_eq!(located[0].text, "10.0.0.1");

        assert_eq!(located[1].row, 0);
        assert_eq!(located[1].start_col, 7);
        assert_eq!(located[1].hint, 'B');
        assert_eq!(located[1].text, "https://example.com/a");
    }
}
