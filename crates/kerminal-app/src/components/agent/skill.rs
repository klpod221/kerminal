// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versioned `kerminal-ctl` skill and prompt templates for AI Agent CLI sidecars.

use super::providers::AgentProvider;
use std::path::PathBuf;

pub const KERMINAL_CTL_SKILL_VERSION: &str = "1.0.0";

const VERSION_MARKER_PREFIX: &str = "<!-- kerminal-skill-version:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillStatus {
    /// Custom providers have no fixed skill directory; show the Skill/Prompt modal instead.
    CustomPrompt,
    NotInstalled,
    Outdated { installed: String },
    UpToDate,
}

/// Returns the standard skill file path for a built-in provider, if applicable.
pub fn skill_path_for(provider: AgentProvider) -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    match provider {
        AgentProvider::Antigravity => {
            Some(home.join(".gemini/config/skills/kerminal-ctl/SKILL.md"))
        }
        AgentProvider::Claude => Some(home.join(".claude/skills/kerminal-ctl/SKILL.md")),
        AgentProvider::Codex => Some(home.join(".agents/skills/kerminal-ctl/SKILL.md")),
        AgentProvider::Custom => None,
    }
}

/// Generates the versioned `SKILL.md` content for CLI agents supporting skills.
pub fn skill_markdown() -> String {
    format!(
        r#"---
name: kerminal-ctl
description: Inspect and control open Kerminal terminal tabs, SSH sessions, SFTP files, and tunnels via `kerminal ctl` when `$KERMINAL_IPC_SOCKET` is set.
---
<!-- kerminal-skill-version: {KERMINAL_CTL_SKILL_VERSION} -->

# Kerminal Direct IPC (`kerminal ctl`)

Activate this skill **only** when `$KERMINAL_IPC_SOCKET` is set (meaning you are running inside Kerminal's AI Agent Sidecar).

## Environment Context
- Bound terminal ID: `$KERMINAL_BOUND_TERMINAL_ID`
- Bound terminal title: `$KERMINAL_BOUND_TERMINAL_TITLE`
- IPC socket: `$KERMINAL_IPC_SOCKET`

## When to Use `kerminal ctl`
- The user refers to **"this tab"**, **"this terminal"**, **"this server"**, or asks to inspect/run commands in their active session.
- The bound terminal is an **SSH session** (or inside a container/REPL) — do **not** run those commands on the local machine; send or inspect them via `kerminal ctl`.
- You can pipe output directly to Unix tools (`grep`, `tail`, `awk`) to keep context concise.

## Command Reference
```bash
kerminal ctl tabs [--json]
kerminal ctl snapshot [--id <tid>] [--bytes <n>] [--raw]
kerminal ctl send [--id <tid>] [--enter] [--wait-ms <ms>] <text...>
kerminal ctl create [--title <t>] [--cwd <dir>] [--cmd <cmd>] [--ssh <profile_id>]
kerminal ctl resize [--id <tid>] <cols> <rows>
kerminal ctl close [--id <tid>]
kerminal ctl profiles [--json]

kerminal ctl ssh-list [--json]
kerminal ctl ssh-groups [--json]
kerminal ctl ssh-keys [--json]
kerminal ctl ssh-exec <profile_id> <command...>
kerminal ctl ssh-upsert --name <n> --host <h> --user <u> [--port <p>] [...]
kerminal ctl ssh-delete <profile_id>
kerminal ctl ssh-group-upsert --name <n> [...]

kerminal ctl tunnel list [--json]
kerminal ctl tunnel <start|stop|delete> <tunnel_id>
kerminal ctl tunnel create --name <n> --profile <pid> --type <local|remote|dynamic> --local-port <p> [...]
kerminal ctl saved-cmd <list|upsert|delete> ...
kerminal ctl history [--id <tid>] <query...>
kerminal ctl sync <status|trigger> ...

kerminal ctl sftp <ls|stat|read|write|mkdir|mv|rm|transfer> ...

kerminal ctl help
```
"#
    )
}

/// Generates a concise, versioned system prompt for custom CLI agents without `SKILL.md` support.
pub fn system_prompt_text() -> String {
    format!(
        r#"# Kerminal Direct IPC Prompt (v{KERMINAL_CTL_SKILL_VERSION})

When `$KERMINAL_IPC_SOCKET` is set, you are running inside Kerminal's AI Agent Sidecar and bound to terminal `$KERMINAL_BOUND_TERMINAL_TITLE` (id: `$KERMINAL_BOUND_TERMINAL_ID`).

Use the `kerminal ctl` CLI via your shell tool to interact with open Kerminal tabs, SSH sessions, SFTP, and tunnels instead of running remote/tab commands locally:
- `kerminal ctl tabs` / `snapshot` / `send --enter` / `create` / `resize` / `close` / `profiles`
- `kerminal ctl ssh-list` / `ssh-groups` / `ssh-keys` / `ssh-exec` / `ssh-upsert` / `ssh-delete`
- `kerminal ctl sftp <ls|stat|read|write|mkdir|mv|rm|transfer> ...` — manage & transfer remote files
- `kerminal ctl tunnel <list|start|stop|create|delete> ...` — manage SSH tunnels
- `kerminal ctl saved-cmd <list|upsert|delete> ...` & `sync <status|trigger> ...`
- `kerminal ctl help` — full command reference
"#
    )
}

/// Parses the installed skill version from a `SKILL.md` file.
pub fn parse_installed_version(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(VERSION_MARKER_PREFIX) {
            let ver = rest.trim_end_matches("-->").trim();
            if !ver.is_empty() {
                return Some(ver.to_string());
            }
        }
    }
    None
}

/// Checks whether the `kerminal-ctl` skill is installed and up to date for `provider`.
pub fn check_skill_status(provider: AgentProvider) -> SkillStatus {
    let Some(path) = skill_path_for(provider) else {
        return SkillStatus::CustomPrompt;
    };
    let Ok(content) = std::fs::read_to_string(&path) else {
        return SkillStatus::NotInstalled;
    };
    match parse_installed_version(&content) {
        Some(ver) if ver == KERMINAL_CTL_SKILL_VERSION => SkillStatus::UpToDate,
        Some(ver) => SkillStatus::Outdated { installed: ver },
        None => SkillStatus::Outdated {
            installed: "unknown".to_string(),
        },
    }
}

/// Writes or updates the `kerminal-ctl` `SKILL.md` for `provider`.
pub fn inject_skill(provider: AgentProvider) -> Result<PathBuf, String> {
    let path = skill_path_for(provider)
        .ok_or_else(|| "Custom provider has no fixed skill path.".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create skill directory: {e}"))?;
    }
    std::fs::write(&path, skill_markdown())
        .map_err(|e| format!("Failed to write skill file: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_markdown_contains_current_version_and_parses_back() {
        let md = skill_markdown();
        assert_eq!(
            parse_installed_version(&md).as_deref(),
            Some(KERMINAL_CTL_SKILL_VERSION)
        );
        assert!(md.contains("KERMINAL_IPC_SOCKET"));
    }

    #[test]
    fn prompt_contains_current_version_and_commands() {
        let prompt = system_prompt_text();
        assert!(prompt.contains(KERMINAL_CTL_SKILL_VERSION));
        assert!(prompt.contains("kerminal ctl tabs"));
        assert!(prompt.contains("snapshot"));
    }

    #[test]
    fn custom_provider_reports_custom_prompt_status() {
        assert_eq!(
            check_skill_status(AgentProvider::Custom),
            SkillStatus::CustomPrompt
        );
    }
}
