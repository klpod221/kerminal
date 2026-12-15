// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const AI_AGENT_SETTINGS_KEY: &str = "ai-agent-settings";
pub const AI_AGENT_SESSIONS_KEY: &str = "ai-agent-sessions";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentProvider {
    Claude,
    Codex,
    #[serde(alias = "gemini")]
    Antigravity,
    Custom,
}

impl AgentProvider {
    pub const ALL: [AgentProvider; 4] = [
        AgentProvider::Antigravity,
        AgentProvider::Claude,
        AgentProvider::Codex,
        AgentProvider::Custom,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AgentProvider::Claude => "Claude Code",
            AgentProvider::Codex => "Codex CLI",
            AgentProvider::Antigravity => "Antigravity CLI",
            AgentProvider::Custom => "Custom",
        }
    }

    pub fn binary(&self) -> Option<&'static str> {
        match self {
            AgentProvider::Claude => Some("claude"),
            AgentProvider::Codex => Some("codex"),
            AgentProvider::Antigravity => Some("agy"),
            AgentProvider::Custom => None,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn default_command(&self) -> &'static str {
        match self {
            AgentProvider::Claude => "claude",
            AgentProvider::Codex => "codex",
            AgentProvider::Antigravity => "agy",
            AgentProvider::Custom => "",
        }
    }

    /// Builds the shell command to launch this agent inside a PTY, automatically wiring
    /// Kerminal's local MCP server when `mcp_endpoint` and `mcp_token` are provided.
    /// Returns `(shell_command, optional_temp_config_file)`.
    pub fn build_launch_command(
        &self,
        custom_cmd: &str,
        mcp_endpoint: Option<&str>,
        mcp_token: Option<&str>,
        resume: bool,
    ) -> Result<(String, Option<PathBuf>), String> {
        let has_mcp = mcp_endpoint.is_some() && mcp_token.is_some();
        match self {
            AgentProvider::Antigravity => {
                let exec_cmd = if resume {
                    "exec agy --continue"
                } else {
                    "exec agy"
                };
                if has_mcp {
                    Ok((
                        format!(
                            "agy mcp add --type http --header \"Authorization: Bearer $KERMINAL_MCP_TOKEN\" kerminal \"$KERMINAL_MCP_URL\" >/dev/null 2>&1; {exec_cmd}"
                        ),
                        None,
                    ))
                } else {
                    Ok((exec_cmd.to_string(), None))
                }
            }
            AgentProvider::Claude => {
                let cont = if resume { " --continue" } else { "" };
                if let (Some(url), Some(token)) = (mcp_endpoint, mcp_token) {
                    let nanos = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    let path = std::env::temp_dir()
                        .join(format!("kerminal-claude-mcp-{}-{nanos}.json", std::process::id()));
                    let cfg = serde_json::json!({
                        "mcpServers": {
                            "kerminal": {
                                "type": "http",
                                "url": url,
                                "headers": {
                                    "Authorization": format!("Bearer {token}")
                                }
                            }
                        }
                    });
                    let body = serde_json::to_string_pretty(&cfg)
                        .map_err(|e| format!("Failed to serialize MCP config: {e}"))?;
                    std::fs::write(&path, body)
                        .map_err(|e| format!("Failed to write temporary MCP config: {e}"))?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            &path,
                            std::fs::Permissions::from_mode(0o600),
                        );
                    }
                    Ok((
                        format!("exec claude{cont} --mcp-config '{}'", path.display()),
                        Some(path),
                    ))
                } else {
                    Ok((format!("exec claude{cont}"), None))
                }
            }
            AgentProvider::Codex => {
                let sub = if resume { " resume --last" } else { "" };
                if let Some(url) = mcp_endpoint {
                    Ok((
                        format!(
                            "exec codex{sub} -c 'mcp_servers.kerminal.url=\"{url}\"' -c 'mcp_servers.kerminal.bearer_token_env_var=\"KERMINAL_MCP_TOKEN\"'"
                        ),
                        None,
                    ))
                } else {
                    Ok((format!("exec codex{sub}"), None))
                }
            }
            AgentProvider::Custom => {
                let trimmed = custom_cmd.trim();
                if trimmed.is_empty() {
                    return Err("Enter a custom CLI command first.".to_string());
                }
                Ok((trimmed.to_string(), None))
            }
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPanelSettings {
    pub provider: AgentProvider,
    #[serde(default)]
    pub custom_command: String,
    #[serde(default = "default_true")]
    pub auto_connect_mcp: bool,
}

impl Default for AgentPanelSettings {
    fn default() -> Self {
        Self {
            provider: AgentProvider::Antigravity,
            custom_command: String::new(),
            auto_connect_mcp: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSessionRecord {
    pub id: String,
    pub title: String,
    pub provider: AgentProvider,
    #[serde(default)]
    pub bound_title: String,
    pub created_at: i64,
}

/// Checks whether an executable `bin` exists in any directory of `PATH`.
pub fn is_binary_in_path(bin: &str) -> bool {
    if bin.trim().is_empty() {
        return false;
    }
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        if has_executable_in_dir(&dir, bin) {
            return true;
        }
    }
    false
}

fn has_executable_in_dir(dir: &Path, bin: &str) -> bool {
    #[cfg(windows)]
    {
        for ext in ["", ".exe", ".cmd", ".bat"] {
            let candidate = dir.join(format!("{bin}{ext}"));
            if candidate.is_file() {
                return true;
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let candidate = dir.join(bin);
        candidate
            .metadata()
            .is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
    }
}

pub fn probe_installed_providers() -> Vec<(AgentProvider, bool)> {
    AgentProvider::ALL
        .iter()
        .map(|&p| {
            let ok = p.binary().map(is_binary_in_path).unwrap_or(true);
            (p, ok)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_defaults_and_labels_are_consistent() {
        assert_eq!(AgentProvider::Claude.default_command(), "claude");
        assert_eq!(AgentProvider::Codex.default_command(), "codex");
        assert_eq!(AgentProvider::Antigravity.default_command(), "agy");
        assert_eq!(AgentProvider::Antigravity.label(), "Antigravity CLI");
        assert_eq!(AgentProvider::Custom.binary(), None);
        assert_eq!(AgentProvider::Claude.label(), "Claude Code");
    }

    #[test]
    fn legacy_gemini_provider_deserializes_to_antigravity() {
        let parsed: AgentPanelSettings =
            serde_json::from_str(r#"{"provider":"gemini","customCommand":""}"#).unwrap();
        assert_eq!(parsed.provider, AgentProvider::Antigravity);
        assert!(parsed.auto_connect_mcp);
    }

    #[test]
    fn launch_command_wires_mcp_and_resume_for_supported_providers() {
        let (agy_cmd, agy_tmp) = AgentProvider::Antigravity
            .build_launch_command("", Some("http://127.0.0.1:19480/mcp"), Some("tok"), false)
            .unwrap();
        assert!(agy_cmd.contains("agy mcp add"));
        assert!(agy_cmd.contains("exec agy"));
        assert!(!agy_cmd.contains("--continue"));
        assert!(agy_tmp.is_none());

        let (agy_resume, _) = AgentProvider::Antigravity
            .build_launch_command("", None, None, true)
            .unwrap();
        assert_eq!(agy_resume, "exec agy --continue");

        let (codex_cmd, _) = AgentProvider::Codex
            .build_launch_command("", Some("http://127.0.0.1:19480/mcp"), Some("tok"), true)
            .unwrap();
        assert!(codex_cmd.contains("exec codex resume --last"));
        assert!(codex_cmd.contains("mcp_servers.kerminal.url"));

        let (claude_cmd, claude_tmp) = AgentProvider::Claude
            .build_launch_command("", Some("http://127.0.0.1:19480/mcp"), Some("tok"), true)
            .unwrap();
        let tmp = claude_tmp.expect("claude temp mcp config");
        assert!(claude_cmd.contains("exec claude --continue --mcp-config"));
        let contents = std::fs::read_to_string(&tmp).unwrap();
        assert!(contents.contains("Bearer tok"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn binary_probe_handles_empty_and_missing_names() {
        assert!(!is_binary_in_path(""));
        assert!(!is_binary_in_path("kerminal_nonexistent_agent_binary_xyz"));
    }
}
