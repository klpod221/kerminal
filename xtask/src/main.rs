// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

struct ArchRule {
    manifest: &'static str,
    crate_name: &'static str,
    forbidden: &'static [&'static str],
}

const ARCH_RULES: &[ArchRule] = &[
    ArchRule {
        manifest: "crates/kerminal-core/Cargo.toml",
        crate_name: "kerminal-core",
        forbidden: &["gpui", "kerminal-ui", "kerminal-term", "kerminal-app"],
    },
    ArchRule {
        manifest: "crates/kerminal-ui/Cargo.toml",
        crate_name: "kerminal-ui",
        forbidden: &["kerminal-core", "kerminal-term", "kerminal-app"],
    },
    ArchRule {
        manifest: "crates/kerminal-term/Cargo.toml",
        crate_name: "kerminal-term",
        forbidden: &["kerminal-core", "kerminal-ui", "kerminal-app"],
    },
    ArchRule {
        manifest: "crates/kerminal-mcp/Cargo.toml",
        crate_name: "kerminal-mcp",
        forbidden: &["gpui", "kerminal-ui", "kerminal-term", "kerminal-app"],
    },
    ArchRule {
        manifest: "crates/kerminal-cli/Cargo.toml",
        crate_name: "kerminal-cli",
        forbidden: &["gpui", "kerminal-ui", "kerminal-term", "kerminal-app"],
    },
];

fn find_forbidden_deps(toml_content: &str, forbidden: &[&str]) -> Vec<String> {
    let mut violations = Vec::new();
    let mut in_deps_section = false;

    for raw_line in toml_content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1];
            in_deps_section = section == "dependencies"
                || section == "dev-dependencies"
                || section == "build-dependencies"
                || section.ends_with(".dependencies")
                || section.ends_with(".dev-dependencies")
                || section.ends_with(".build-dependencies");
            continue;
        }
        if !in_deps_section {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            let dep_name = key.trim().trim_matches('"');
            if forbidden.contains(&dep_name) && !violations.contains(&dep_name.to_string()) {
                violations.push(dep_name.to_string());
            }
        }
    }

    violations
}

fn check_architecture(root: &Path) -> Result<(), String> {
    let mut errors = Vec::new();
    for rule in ARCH_RULES {
        let path = root.join(rule.manifest);
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let violations = find_forbidden_deps(&content, rule.forbidden);
        if !violations.is_empty() {
            errors.push(format!(
                "{} must not depend on: {}",
                rule.crate_name,
                violations.join(", ")
            ));
        }
    }

    if errors.is_empty() {
        println!("arch: OK ({} crates checked)", ARCH_RULES.len());
        Ok(())
    } else {
        Err(format!("arch: FAILED\n{}", errors.join("\n")))
    }
}

fn run_cargo(args: &[&str]) -> Result<(), String> {
    let status = Command::new("cargo")
        .args(args)
        .status()
        .map_err(|e| format!("Failed to spawn cargo {}: {e}", args.join(" ")))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo {} exited with {status}", args.join(" ")))
    }
}

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "arch".to_string());
    let root = Path::new(".");

    let res = match cmd.as_str() {
        "arch" => check_architecture(root),
        "ci" => check_architecture(root)
            .and_then(|_| run_cargo(&["check", "--workspace"]))
            .and_then(|_| run_cargo(&["test", "--workspace"])),
        other => Err(format!("Unknown xtask command '{other}'. Usage: cargo xtask <arch|ci>")),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_forbidden_dependency_in_deps_sections() {
        let sample = r#"
[package]
name = "kerminal-core"

[dependencies]
tokio = "1"
gpui = "0.2.2" # forbidden

[target.'cfg(unix)'.dependencies]
kerminal-ui = { path = "../kerminal-ui" }
"#;
        let found = find_forbidden_deps(sample, &["gpui", "kerminal-ui", "kerminal-app"]);
        assert_eq!(found, vec!["gpui".to_string(), "kerminal-ui".to_string()]);
    }

    #[test]
    fn ignores_non_dependency_sections_and_passes_clean_manifest() {
        let sample = r#"
[package]
name = "kerminal-term"
description = "Uses gpui"

[dependencies]
alacritty_terminal = "0.26"
gpui = "0.2.2"
"#;
        let found = find_forbidden_deps(sample, &["kerminal-core", "kerminal-ui", "kerminal-app"]);
        assert!(found.is_empty());
    }
}
