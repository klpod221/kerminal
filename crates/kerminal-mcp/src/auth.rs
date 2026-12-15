// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use kerminal_core::services::settings::SettingsStore;
use rand::RngCore;
use std::fmt;
use zeroize::Zeroizing;

pub const MCP_TOKEN_ENV_VAR: &str = "KERMINAL_MCP_TOKEN";
pub const MCP_TOKEN_SETTINGS_KEY: &str = "mcp-access-token";

/// Bearer token protecting the local Streamable HTTP MCP endpoint.
#[derive(Clone)]
pub struct McpAccessToken(Zeroizing<String>);

impl McpAccessToken {
    /// Wraps a non-empty token string in zeroizing memory.
    pub fn new(token: impl Into<String>) -> Result<Self, String> {
        let s = token.into();
        if s.trim().is_empty() {
            return Err("MCP access token must not be empty".to_string());
        }
        Ok(Self(Zeroizing::new(s)))
    }

    /// Returns the raw token string for header generation or clipboard copy.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Constant-time comparison against a candidate bearer token.
    pub fn verify(&self, candidate: &str) -> bool {
        let a = self.0.as_bytes();
        let b = candidate.as_bytes();
        if a.len() != b.len() {
            return false;
        }
        let mut diff: u8 = 0;
        for (&x, &y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }
}

impl fmt::Debug for McpAccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("McpAccessToken([redacted])")
    }
}

fn generate_hex_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Loads token from `KERMINAL_MCP_TOKEN` or `SettingsStore`, generating & persisting one if absent.
pub fn load_or_create_token(settings: &SettingsStore) -> McpAccessToken {
    if let Ok(env_tok) = std::env::var(MCP_TOKEN_ENV_VAR) {
        if let Ok(tok) = McpAccessToken::new(env_tok) {
            return tok;
        }
    }

    if let Some(saved) = settings.get::<String>(MCP_TOKEN_SETTINGS_KEY) {
        if let Ok(tok) = McpAccessToken::new(saved) {
            return tok;
        }
    }

    let generated = generate_hex_token();
    let _ = settings.set(MCP_TOKEN_SETTINGS_KEY, &generated);
    McpAccessToken(Zeroizing::new(generated))
}

/// Generates a fresh 64-char hex token and persists it to `SettingsStore`.
pub fn regenerate_token(settings: &SettingsStore) -> Result<McpAccessToken, String> {
    let generated = generate_hex_token();
    settings.set(MCP_TOKEN_SETTINGS_KEY, &generated)?;
    Ok(McpAccessToken(Zeroizing::new(generated)))
}

/// Validates HTTP `Origin` header to prevent DNS rebinding from external web pages.
/// Allows `None` (CLI / non-browser MCP clients) or loopback HTTP origins.
pub fn validate_origin(origin: Option<&str>) -> bool {
    let Some(raw) = origin else {
        return true;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else {
        return false;
    };

    let host_port = rest.split('/').next().unwrap_or("");
    if host_port.starts_with("[::1]") {
        let after = &host_port[5..];
        return after.is_empty() || after.starts_with(':');
    }
    let host = host_port.split(':').next().unwrap_or("");
    matches!(host, "127.0.0.1" | "localhost")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_debug_is_redacted_and_verify_is_strict() {
        let tok = McpAccessToken::new("super-secret-token").unwrap();
        assert_eq!(format!("{tok:?}"), "McpAccessToken([redacted])");
        assert!(tok.verify("super-secret-token"));
        assert!(!tok.verify("super-secret-tokeN"));
        assert!(!tok.verify("short"));
    }

    #[test]
    fn validate_origin_allows_loopback_and_none_only() {
        assert!(validate_origin(None));
        assert!(validate_origin(Some("http://127.0.0.1:3000")));
        assert!(validate_origin(Some("http://localhost")));
        assert!(validate_origin(Some("https://localhost:8443")));
        assert!(validate_origin(Some("http://[::1]:19480")));
        assert!(!validate_origin(Some("http://evil.com")));
        assert!(!validate_origin(Some("http://127.0.0.1.evil.com")));
        assert!(!validate_origin(Some("null")));
    }
}
