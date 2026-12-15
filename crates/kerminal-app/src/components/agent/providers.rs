// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const AI_AGENT_SETTINGS_KEY: &str = "ai-agent-settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentProvider {
    Claude,
    Codex,
    Gemini,
    Custom,
}

impl AgentProvider {
    pub const ALL: [AgentProvider; 4] = [
        AgentProvider::Claude,
        AgentProvider::Codex,
        AgentProvider::Gemini,
        AgentProvider::Custom,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AgentProvider::Claude => "Claude Code",
            AgentProvider::Codex => "Codex CLI",
            AgentProvider::Gemini => "Gemini CLI",
            AgentProvider::Custom => "Custom",
        }
    }

    pub fn binary(&self) -> Option<&'static str> {
        match self {
            AgentProvider::Claude => Some("claude"),
            AgentProvider::Codex => Some("codex"),
            AgentProvider::Gemini => Some("gemini"),
            AgentProvider::Custom => None,
        }
    }

    pub fn default_command(&self) -> &'static str {
        match self {
            AgentProvider::Claude => "claude",
            AgentProvider::Codex => "codex",
            AgentProvider::Gemini => "gemini",
            AgentProvider::Custom => "",
        }
    }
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
            provider: AgentProvider::Claude,
            custom_command: String::new(),
        }
    }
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
        assert_eq!(AgentProvider::Gemini.default_command(), "gemini");
        assert_eq!(AgentProvider::Custom.binary(), None);
        assert_eq!(AgentProvider::Claude.label(), "Claude Code");
    }

    #[test]
    fn binary_probe_handles_empty_and_missing_names() {
        assert!(!is_binary_in_path(""));
        assert!(!is_binary_in_path("kerminal_nonexistent_agent_binary_xyz"));
    }
}
