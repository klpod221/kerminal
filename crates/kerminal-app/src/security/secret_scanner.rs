// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(dead_code)]

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretFinding {
    pub rule_type: &'static str,
    pub description: &'static str,
    pub matched: String,
    pub start_index: usize,
    pub end_index: usize,
    pub recommendation: &'static str,
}

struct SecretRule {
    rule_type: &'static str,
    description: &'static str,
    regex: Regex,
    recommendation: &'static str,
}

fn secret_rules() -> &'static [SecretRule] {
    static RULES: OnceLock<Vec<SecretRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            SecretRule {
                rule_type: "Private Key",
                description: "Embedded cryptographic private key",
                regex: Regex::new(
                    r"(?is)-----BEGIN\s+(?:RSA|OPENSSH|DSA|EC|PGP)?\s*PRIVATE\s+KEY[^-]*-----.*?-----END[^-]*-----",
                )
                .unwrap(),
                recommendation: "Use SSH keys managed via Kerminal SSH Key Manager or ssh-agent.",
            },
            SecretRule {
                rule_type: "AWS Access Key",
                description: "Amazon Web Services Access Key ID",
                regex: Regex::new(r"\b(A[KS]IA[0-9A-Z]{16})\b").unwrap(),
                recommendation: "Use AWS credentials file or environment variables ($AWS_ACCESS_KEY_ID).",
            },
            SecretRule {
                rule_type: "GitHub Token",
                description: "GitHub Personal Access Token or App Token",
                regex: Regex::new(
                    r"\b(gh[pousr]_[A-Za-z0-9_]{36,82}|github_pat_[A-Za-z0-9_]{82})\b",
                )
                .unwrap(),
                recommendation: "Store tokens in system credential helper or environment variables.",
            },
            SecretRule {
                rule_type: "Generic API Key / Token",
                description: "Hardcoded API key or bearer token",
                regex: Regex::new(
                    r#"(?i)(?:api[_-]?key|token|auth|bearer)\s*[:=]\s*["']?([a-zA-Z0-9_\-\.]{24,})["']?"#,
                )
                .unwrap(),
                recommendation: "Replace with environment variable (e.g., $API_KEY or {{API_KEY}}).",
            },
            SecretRule {
                rule_type: "OpenAI / LLM API Key",
                description: "OpenAI or similar AI provider secret key",
                regex: Regex::new(r"\b(sk-[a-zA-Z0-9]{20,48})\b").unwrap(),
                recommendation: "Use environment variable (export OPENAI_API_KEY=...).",
            },
            SecretRule {
                rule_type: "Inline Password",
                description: "Plain text password assignment or flag in command",
                regex: Regex::new(
                    r#"(?i)(?:(?:password|passwd|pwd)\s*[:=]\s*["']?([^\s"']{4,})["']?|--password[=\s]["']?([^\s"']{4,})["']?|(?:mysql|mariadb|sshpass|mysqldump)\s+-[a-zA-Z0-9]*p\s*["']?([^\s"']{4,})["']?)"#,
                )
                .unwrap(),
                recommendation: "Prompt for password interactively or use credentials manager.",
            },
            SecretRule {
                rule_type: "Database Connection URI with Password",
                description: "Database connection string containing credentials",
                regex: Regex::new(
                    r"(?i)(?:postgres|postgresql|mysql|mongodb|redis|amqp)://[^:\s]+:([^@\s]+)@[^\s]+",
                )
                .unwrap(),
                recommendation: "Use connection profiles or vault secrets instead of raw connection strings.",
            },
        ]
    })
}

/// Scans a command string for potential embedded secrets or credentials.
pub fn scan_for_secrets(command_text: &str) -> Vec<SecretFinding> {
    if command_text.trim().is_empty() {
        return Vec::new();
    }

    let mut findings = Vec::new();
    for rule in secret_rules() {
        for m in rule.regex.find_iter(command_text) {
            let full = m.as_str();
            let preview = if full.chars().count() > 30 {
                let start: String = full.chars().take(15).collect();
                let end: String = full
                    .chars()
                    .rev()
                    .take(10)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                format!("{start}...{end}")
            } else {
                full.to_string()
            };
            findings.push(SecretFinding {
                rule_type: rule.rule_type,
                description: rule.description,
                matched: preview,
                start_index: m.start(),
                end_index: m.end(),
                recommendation: rule.recommendation,
            });
        }
    }
    findings
}

/// Masks detected secrets in a command string using `{{PLACEHOLDER}}` syntax.
pub fn mask_secrets(command_text: &str) -> String {
    let mut masked = command_text.to_string();

    let replacements: &[(&str, &str)] = &[
        (
            r"(?is)-----BEGIN\s+(?:RSA|OPENSSH|DSA|EC|PGP)?\s*PRIVATE\s+KEY[^-]*-----.*?-----END[^-]*-----",
            "{{PRIVATE_KEY}}",
        ),
        (r"\b(A[KS]IA[0-9A-Z]{16})\b", "{{AWS_ACCESS_KEY_ID}}"),
        (
            r"\b(gh[pousr]_[A-Za-z0-9_]{36,82}|github_pat_[A-Za-z0-9_]{82})\b",
            "{{GITHUB_TOKEN}}",
        ),
        (r"\b(sk-[a-zA-Z0-9]{20,48})\b", "{{OPENAI_API_KEY}}"),
        (
            r#"(?i)((?:api[_-]?key|token|auth|bearer)\s*[:=]\s*["']?)[a-zA-Z0-9_\-\.]{24,}(["']?)"#,
            "${1}{{API_KEY}}${2}",
        ),
        (
            r#"(?i)((?:password|passwd|pwd)\s*[:=]\s*["']?)[^\s"']+(["']?)"#,
            "${1}{{PASSWORD}}${2}",
        ),
        (
            r#"(?i)(--password[=\s]["']?)[^\s"']+(["']?)"#,
            "${1}{{PASSWORD}}${2}",
        ),
        (
            r#"(?i)((?:mysql|mariadb|sshpass|mysqldump)\s+-[a-zA-Z0-9]*p\s*["']?)[^\s"']+(["']?)"#,
            "${1}{{PASSWORD}}${2}",
        ),
        (
            r"(?i)((?:postgres|postgresql|mysql|mongodb|redis|amqp)://[^:\s]+:)[^@\s]+(@[^\s]+)",
            "${1}{{DB_PASSWORD}}${2}",
        ),
    ];

    for (pat, rep) in replacements {
        if let Ok(re) = Regex::new(pat) {
            masked = re.replace_all(&masked, *rep).into_owned();
        }
    }

    masked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_and_masks_secrets() {
        let cmd = "export AWS_ACCESS_KEY_ID=AKIA1234567890ABCDEF && psql postgres://user:secretpass@localhost:5432/db";
        let findings = scan_for_secrets(cmd);
        assert!(findings.iter().any(|f| f.rule_type == "AWS Access Key"));
        assert!(findings
            .iter()
            .any(|f| f.rule_type == "Database Connection URI with Password"));

        let masked = mask_secrets(cmd);
        assert!(masked.contains("{{AWS_ACCESS_KEY_ID}}"));
        assert!(masked.contains("{{DB_PASSWORD}}"));
        assert!(!masked.contains("secretpass"));
    }
}
