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

    pub fn install_command(&self) -> Option<&'static str> {
        match self {
            AgentProvider::Antigravity => {
                #[cfg(windows)]
                {
                    Some("irm https://antigravity.google/cli/install.ps1 | iex")
                }
                #[cfg(not(windows))]
                {
                    Some("curl -fsSL https://antigravity.google/cli/install.sh | bash")
                }
            }
            AgentProvider::Claude => {
                #[cfg(windows)]
                {
                    Some("irm https://claude.ai/install.ps1 | iex")
                }
                #[cfg(not(windows))]
                {
                    Some("curl -fsSL https://claude.ai/install.sh | bash")
                }
            }
            AgentProvider::Codex => Some("npm install -g @openai/codex"),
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

    /// Builds the shell command to launch this agent inside a PTY, optionally wiring
    /// Kerminal's local MCP server when `mcp_endpoint` and `mcp_token` are provided.
    /// Returns `(shell_command, optional_temp_config_file)`.
    pub fn build_launch_command(
        &self,
        custom_cmd: &str,
        has_ipc: bool,
        mcp_endpoint: Option<&str>,
        mcp_token: Option<&str>,
        resume: bool,
    ) -> Result<(String, Option<PathBuf>), String> {
        #[cfg(windows)]
        {
            self.build_launch_command_windows(
                custom_cmd,
                has_ipc,
                mcp_endpoint,
                mcp_token,
                resume,
            )
        }
        #[cfg(not(windows))]
        {
            self.build_launch_command_posix(
                custom_cmd,
                has_ipc,
                mcp_endpoint,
                mcp_token,
                resume,
            )
        }
    }

    #[cfg(any(not(windows), test))]
    fn build_launch_command_posix(
        &self,
        custom_cmd: &str,
        has_ipc: bool,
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
                    Ok((
                        format!("agy mcp remove kerminal >/dev/null 2>&1; {exec_cmd}"),
                        None,
                    ))
                }
            }
            AgentProvider::Claude => {
                let cont = if resume { " --continue" } else { "" };
                let sys_flag = if has_ipc {
                    " --append-system-prompt 'You are running inside Kerminal. Use `kerminal ctl help` via Bash to inspect or control open terminal tabs, SSH sessions, SFTP, and tunnels directly (defaults --id to $KERMINAL_BOUND_TERMINAL_ID).'"
                } else {
                    ""
                };
                if let (Some(url), Some(token)) = (mcp_endpoint, mcp_token) {
                    let path = write_claude_mcp_config(url, token)?;
                    Ok((
                        format!("exec claude{cont}{sys_flag} --mcp-config '{}'", path.display()),
                        Some(path),
                    ))
                } else {
                    Ok((format!("exec claude{cont}{sys_flag}"), None))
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

    #[cfg(any(windows, test))]
    fn build_launch_command_windows(
        &self,
        custom_cmd: &str,
        has_ipc: bool,
        mcp_endpoint: Option<&str>,
        mcp_token: Option<&str>,
        resume: bool,
    ) -> Result<(String, Option<PathBuf>), String> {
        let has_mcp = mcp_endpoint.is_some() && mcp_token.is_some();
        match self {
            AgentProvider::Antigravity => {
                let run_cmd = if resume {
                    "& agy --continue"
                } else {
                    "& agy"
                };
                if has_mcp {
                    Ok((
                        format!(
                            "agy mcp add --type http --header \"Authorization: Bearer $env:KERMINAL_MCP_TOKEN\" kerminal \"$env:KERMINAL_MCP_URL\" *>$null; {run_cmd}"
                        ),
                        None,
                    ))
                } else {
                    Ok((
                        format!("agy mcp remove kerminal *>$null; {run_cmd}"),
                        None,
                    ))
                }
            }
            AgentProvider::Claude => {
                let cont = if resume { " --continue" } else { "" };
                let sys_flag = if has_ipc {
                    let prompt = ps_single_quote(
                        "You are running inside Kerminal. Use `kerminal ctl help` via Bash to inspect or control open terminal tabs, SSH sessions, SFTP, and tunnels directly (defaults --id to $KERMINAL_BOUND_TERMINAL_ID).",
                    );
                    format!(" --append-system-prompt {prompt}")
                } else {
                    String::new()
                };
                if let (Some(url), Some(token)) = (mcp_endpoint, mcp_token) {
                    let path = write_claude_mcp_config(url, token)?;
                    let cfg_arg = ps_single_quote(&path.display().to_string());
                    Ok((
                        format!("& claude{cont}{sys_flag} --mcp-config {cfg_arg}"),
                        Some(path),
                    ))
                } else {
                    Ok((format!("& claude{cont}{sys_flag}"), None))
                }
            }
            AgentProvider::Codex => {
                let sub = if resume { " resume --last" } else { "" };
                if let Some(url) = mcp_endpoint {
                    let url_arg = ps_single_quote(&format!("mcp_servers.kerminal.url=\"{url}\""));
                    Ok((
                        format!(
                            "& codex{sub} -c {url_arg} -c 'mcp_servers.kerminal.bearer_token_env_var=\"KERMINAL_MCP_TOKEN\"'"
                        ),
                        None,
                    ))
                } else {
                    Ok((format!("& codex{sub}"), None))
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

#[cfg(any(windows, test))]
fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn write_claude_mcp_config(url: &str, token: &str) -> Result<PathBuf, String> {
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
    write_secret_temp_file(&path, body.as_bytes())?;
    Ok(path)
}

/// Returns the preferred shell for launching AI agents (PowerShell on Windows, default on Unix).
pub fn default_agent_shell() -> Option<String> {
    #[cfg(windows)]
    {
        if is_binary_in_path("pwsh") {
            Some("pwsh.exe".to_string())
        } else {
            Some("powershell.exe".to_string())
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn write_secret_temp_file(path: &Path, body: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(path)
        .map_err(|e| format!("Failed to create temporary MCP config: {e}"))?;
    file.write_all(body)
        .map_err(|e| format!("Failed to write temporary MCP config: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPanelSettings {
    pub provider: AgentProvider,
    #[serde(default)]
    pub custom_command: String,
}

impl Default for AgentPanelSettings {
    fn default() -> Self {
        Self {
            provider: AgentProvider::Antigravity,
            custom_command: String::new(),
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

/// Common user-level bin directories that GUI-launched apps may miss from `PATH`.
pub fn extra_bin_dirs() -> Vec<PathBuf> {
    let mut dirs_out = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs_out.push(home.join(".local/bin"));
        dirs_out.push(home.join(".npm-global/bin"));
        dirs_out.push(home.join(".cargo/bin"));
    }
    #[cfg(target_os = "macos")]
    {
        dirs_out.push(PathBuf::from("/opt/homebrew/bin"));
        dirs_out.push(PathBuf::from("/usr/local/bin"));
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dirs_out.push(PathBuf::from(appdata).join("npm"));
        }
    }
    dirs_out
}

/// Checks whether an executable `bin` exists in `PATH` or common user bin directories.
pub fn is_binary_in_path(bin: &str) -> bool {
    find_binary_path(bin).is_some()
}

/// Resolves the full path to `bin` across `PATH` and common user bin directories.
pub fn find_binary_path(bin: &str) -> Option<PathBuf> {
    if bin.trim().is_empty() {
        return None;
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if let Some(found) = find_executable_in_dir(&dir, bin) {
                return Some(found);
            }
        }
    }
    for dir in extra_bin_dirs() {
        if let Some(found) = find_executable_in_dir(&dir, bin) {
            return Some(found);
        }
    }
    None
}

/// Removes the auto-injected `kerminal` MCP server entry from Antigravity CLI config asynchronously.
pub fn cleanup_agy_mcp_async() {
    let Some(agy_bin) = find_binary_path("agy") else {
        return;
    };
    std::thread::spawn(move || {
        let _ = std::process::Command::new(agy_bin)
            .args(["mcp", "remove", "kerminal"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
}

fn find_executable_in_dir(dir: &Path, bin: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        for ext in ["", ".exe", ".cmd", ".bat"] {
            let candidate = dir.join(format!("{bin}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let candidate = dir.join(bin);
        if candidate
            .metadata()
            .is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        {
            Some(candidate)
        } else {
            None
        }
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
    }

    #[test]
    fn launch_command_builds_provider_commands_with_resume_and_ipc() {
        let (agy_cmd, agy_tmp) = AgentProvider::Antigravity
            .build_launch_command("", true, Some("http://127.0.0.1:19480/mcp"), Some("tok"), false)
            .unwrap();
        assert!(agy_cmd.contains("agy mcp add"));
        assert!(agy_cmd.contains("exec agy"));
        assert!(agy_tmp.is_none());

        let (agy_resume, _) = AgentProvider::Antigravity
            .build_launch_command("", false, None, None, true)
            .unwrap();
        assert_eq!(
            agy_resume,
            "agy mcp remove kerminal >/dev/null 2>&1; exec agy --continue"
        );

        let (codex_cmd, _) = AgentProvider::Codex
            .build_launch_command("", true, Some("http://127.0.0.1:19480/mcp"), Some("tok"), true)
            .unwrap();
        assert!(codex_cmd.contains("exec codex resume --last"));
        assert!(codex_cmd.contains("mcp_servers.kerminal.url"));

        let (claude_cmd, claude_tmp) = AgentProvider::Claude
            .build_launch_command("", true, Some("http://127.0.0.1:19480/mcp"), Some("tok"), true)
            .unwrap();
        let tmp = claude_tmp.expect("claude temp mcp config");
        assert!(claude_cmd.starts_with("exec claude --continue --append-system-prompt"));
        assert!(claude_cmd.contains("kerminal ctl help"));
        assert!(claude_cmd.contains("--mcp-config"));
        let contents = std::fs::read_to_string(&tmp).unwrap();
        assert!(contents.contains("Bearer tok"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn windows_launch_command_uses_powershell_syntax() {
        let (agy_cmd, _) = AgentProvider::Antigravity
            .build_launch_command_windows(
                "",
                true,
                Some("http://127.0.0.1:19480/mcp"),
                Some("tok"),
                false,
            )
            .unwrap();
        assert!(!agy_cmd.contains("exec "));
        assert!(!agy_cmd.contains("/dev/null"));
        assert!(agy_cmd.contains("$env:KERMINAL_MCP_TOKEN"));
        assert!(agy_cmd.contains("*>$null; & agy"));

        let (claude_cmd, claude_tmp) = AgentProvider::Claude
            .build_launch_command_windows(
                "",
                true,
                Some("http://127.0.0.1:19480/mcp"),
                Some("tok"),
                true,
            )
            .unwrap();
        let tmp = claude_tmp.expect("claude temp mcp config");
        assert!(claude_cmd.starts_with("& claude --continue --append-system-prompt"));
        assert!(claude_cmd.contains("--mcp-config"));
        let _ = std::fs::remove_file(&tmp);

        let (codex_cmd, _) = AgentProvider::Codex
            .build_launch_command_windows("", false, Some("http://127.0.0.1:19480/mcp"), None, true)
            .unwrap();
        assert!(codex_cmd.starts_with("& codex resume --last"));
        assert!(codex_cmd.contains("mcp_servers.kerminal.url"));
    }

    #[test]
    fn binary_probe_handles_empty_and_missing_names() {
        assert!(!is_binary_in_path(""));
        assert!(!is_binary_in_path("kerminal_nonexistent_agent_binary_xyz"));
    }
}
