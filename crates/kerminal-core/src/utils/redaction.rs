// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use regex::Regex;
use std::sync::LazyLock;

/// key=value / key: value secrets. Supports "double quoted", 'single quoted' and bare values.
static KV_SECRET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(password|passwd|pwd|secret|token|api_key|apikey|access_token|auth_token)(\s*[=:]\s*)("[^"]*"|'[^']*'|[^\s;]+)"#).unwrap()
});
static FLAG_SECRET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(-p|--password)(\s+)("[^"]*"|'[^']*'|[^\s]+)"#).unwrap()
});
static BEARER_SECRET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(bearer)(\s+)([^\s]+)").unwrap()
});
/// scheme://user:password@host
static URI_CRED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([a-zA-Z][a-zA-Z0-9+.\-]*://[^/\s:@]+:)([^@\s/]+)(@)").unwrap()
});
static PEM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)")
        .unwrap()
});

pub fn redact_secrets(input: &str) -> String {
    let res = PEM_RE.replace_all(input, "***REDACTED PRIVATE KEY***");
    let res = URI_CRED_RE.replace_all(&res, "${1}***REDACTED***${3}");
    let res = KV_SECRET_RE.replace_all(&res, "${1}${2}***REDACTED***");
    let res = FLAG_SECRET_RE.replace_all(&res, "${1}${2}***REDACTED***");
    BEARER_SECRET_RE
        .replace_all(&res, "${1}${2}***REDACTED***")
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::redact_secrets;

    #[test]
    fn redacts_quoted_password_with_spaces() {
        let out = redact_secrets(r#"login password="my secret pass" ok"#);
        assert!(!out.contains("secret pass"));
        assert!(out.contains("***REDACTED***"));
    }

    #[test]
    fn redacts_uri_credentials() {
        let out = redact_secrets("postgres://admin:hunter2@db.example.com:5432/app");
        assert!(!out.contains("hunter2"));
        assert!(out.contains("admin:***REDACTED***@db.example.com"));
    }

    #[test]
    fn redacts_pem_block() {
        let out = redact_secrets(
            "key:\n-----BEGIN OPENSSH PRIVATE KEY-----\nabc\ndef\n-----END OPENSSH PRIVATE KEY-----\nrest",
        );
        assert!(!out.contains("abc"));
        assert!(out.contains("rest"));
    }

    #[test]
    fn redacts_flags_and_bearer() {
        let out = redact_secrets("mysql -p hunter2 Authorization: Bearer abc123");
        assert!(!out.contains("hunter2"));
        assert!(!out.contains("abc123"));
    }
}
