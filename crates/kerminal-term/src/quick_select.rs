// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Extracts copyable tokens (URLs, paths, IPv4 addresses, UUIDs, git hashes) from terminal lines.

use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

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

/// Returns up to `limit` unique tokens visible in the given lines, preferring most recent lines.
pub fn extract_quick_select_matches(lines: &[String], limit: usize) -> Vec<String> {
    let p = patterns();
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for line in lines.iter().rev() {
        for m in p.url.find_iter(line) {
            let s = m.as_str().trim_end_matches(&['.', ',', ';', ':'][..]).to_string();
            if seen.insert(s.clone()) {
                results.push(s);
            }
        }
        for m in p.uuid.find_iter(line) {
            let s = m.as_str().to_string();
            if seen.insert(s.clone()) {
                results.push(s);
            }
        }
        for m in p.ipv4.find_iter(line) {
            let s = m.as_str().to_string();
            if seen.insert(s.clone()) {
                results.push(s);
            }
        }
        for cap in p.path.captures_iter(line) {
            if let Some(m) = cap.get(1) {
                let s = m.as_str().to_string();
                if seen.insert(s.clone()) {
                    results.push(s);
                }
            }
        }
        for m in p.hash.find_iter(line) {
            let s = m.as_str();
            let has_digit = s.bytes().any(|b| b.is_ascii_digit());
            let has_alpha = s.bytes().any(|b| matches!(b, b'a'..=b'f'));
            if has_digit && has_alpha && seen.insert(s.to_string()) {
                results.push(s.to_string());
            }
        }
        if results.len() >= limit {
            results.truncate(limit);
            break;
        }
    }

    results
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
}
