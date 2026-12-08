// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::ssh::profile::{ProxyConfig, ProxyType};
use russh_config::Stream;

/// Error types for proxy connections
#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("Failed to connect to proxy server: {0}")]
    ConnectionFailed(String),
    #[error("Invalid proxy configuration: {0}")]
    InvalidConfig(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

fn validate_host_or_target(val: &str) -> Result<(), ProxyError> {
    if val.is_empty()
        || val.len() > 255
        || !val
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':')
    {
        return Err(ProxyError::InvalidConfig(format!("Invalid hostname or IP: {}", val)));
    }
    Ok(())
}

fn validate_safe_credential(val: &str) -> Result<(), ProxyError> {
    if val.chars().any(|c| {
        c.is_whitespace()
            || matches!(
                c,
                ';' | '&' | '|' | '`' | '$' | '\n' | '\r' | '"' | '\'' | ',' | '<' | '>' | '(' | ')' | '\\'
            )
    }) {
        return Err(ProxyError::InvalidConfig(
            "Proxy credentials contain forbidden characters".to_string(),
        ));
    }
    Ok(())
}

/// Validate proxy configuration
pub fn validate_proxy_config(proxy_config: &ProxyConfig) -> Result<(), ProxyError> {
    validate_host_or_target(&proxy_config.host)?;

    if proxy_config.port == 0 {
        return Err(ProxyError::InvalidConfig(
            "Proxy port must be greater than 0".to_string(),
        ));
    }

    if let Some(username) = &proxy_config.username {
        validate_safe_credential(username)?;
    }
    if let Some(password) = &proxy_config.password {
        validate_safe_credential(password)?;
    }

    Ok(())
}

/// Build `(binary, args)` for spawning a proxy command without shell interpolation.
pub fn create_proxy_command_parts(
    proxy_config: &ProxyConfig,
    target_host: &str,
    target_port: u16,
) -> Result<(String, Vec<String>), ProxyError> {
    validate_proxy_config(proxy_config)?;
    validate_host_or_target(target_host)?;

    match proxy_config.proxy_type {
        ProxyType::Http => {
            if let (Some(username), Some(password)) =
                (&proxy_config.username, &proxy_config.password)
            {
                Ok((
                    "socat".to_string(),
                    vec![
                        "-".to_string(),
                        format!(
                            "PROXY:{}:{}:{},proxyport={},proxyauth={}:{}",
                            proxy_config.host,
                            target_host,
                            target_port,
                            proxy_config.port,
                            username,
                            password
                        ),
                    ],
                ))
            } else {
                Ok((
                    "nc".to_string(),
                    vec![
                        "-X".to_string(),
                        "connect".to_string(),
                        "-x".to_string(),
                        format!("{}:{}", proxy_config.host, proxy_config.port),
                        target_host.to_string(),
                        target_port.to_string(),
                    ],
                ))
            }
        }
        ProxyType::Socks4 => {
            if proxy_config.username.is_some() || proxy_config.password.is_some() {
                return Err(ProxyError::InvalidConfig(
                    "SOCKS4 proxy authentication is not supported by nc".to_string(),
                ));
            }
            Ok((
                "nc".to_string(),
                vec![
                    "-X".to_string(),
                    "4".to_string(),
                    "-x".to_string(),
                    format!("{}:{}", proxy_config.host, proxy_config.port),
                    target_host.to_string(),
                    target_port.to_string(),
                ],
            ))
        }
        ProxyType::Socks5 => {
            if proxy_config.username.is_some() || proxy_config.password.is_some() {
                return Err(ProxyError::InvalidConfig(
                    "SOCKS5 proxy authentication is not supported by nc".to_string(),
                ));
            }
            Ok((
                "nc".to_string(),
                vec![
                    "-X".to_string(),
                    "5".to_string(),
                    "-x".to_string(),
                    format!("{}:{}", proxy_config.host, proxy_config.port),
                    target_host.to_string(),
                    target_port.to_string(),
                ],
            ))
        }
    }
}

/// Create a proxy command string for display/logging (arguments space-joined).
pub fn create_proxy_command(
    proxy_config: &ProxyConfig,
    target_host: &str,
    target_port: u16,
) -> Result<String, ProxyError> {
    let (bin, args) = create_proxy_command_parts(proxy_config, target_host, target_port)?;
    Ok(format!("{} {}", bin, args.join(" ")))
}

/// Create a Stream for proxy connection using russh-config
pub async fn create_proxy_stream(
    proxy_config: &ProxyConfig,
    target_host: &str,
    target_port: u16,
) -> Result<Stream, ProxyError> {
    let (bin, args) = create_proxy_command_parts(proxy_config, target_host, target_port)?;
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();

    Stream::proxy_command(&bin, &arg_refs)
        .await
        .map_err(|e| ProxyError::ConnectionFailed(format!("Proxy command failed: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_rejects_comma_injection_and_formats_http_auth_with_target_port() {
        let bad = ProxyConfig {
            proxy_type: ProxyType::Http,
            host: "127.0.0.1".into(),
            port: 8080,
            username: Some("u,exec:id".into()),
            password: Some("p".into()),
        };
        assert!(create_proxy_command_parts(&bad, "example.com", 22).is_err());

        let ok = ProxyConfig {
            proxy_type: ProxyType::Http,
            host: "127.0.0.1".into(),
            port: 8080,
            username: Some("user".into()),
            password: Some("pass".into()),
        };
        let (bin, args) = create_proxy_command_parts(&ok, "example.com", 2222).unwrap();
        assert_eq!(bin, "socat");
        assert!(args[1].contains("PROXY:127.0.0.1:example.com:2222,proxyport=8080,proxyauth=user:pass"));
    }
}
