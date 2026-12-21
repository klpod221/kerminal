// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unified CLI argument parser for `kerminal`.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuiLaunchOptions {
    pub cwd: Option<String>,
    pub command: Option<String>,
    pub title: Option<String>,
    pub new_window: bool,
    pub foreground: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadlessCommand {
    SshList {
        json: bool,
    },
    SshConnect {
        profile: String,
        command: Option<String>,
    },
    SftpLs {
        profile: String,
        path: Option<String>,
        json: bool,
    },
    SftpCat {
        profile: String,
        path: String,
    },
    SftpGet {
        profile: String,
        remote: String,
        local: Option<String>,
    },
    SftpPut {
        profile: String,
        local: String,
        remote: String,
    },
    TunnelList {
        json: bool,
    },
    TunnelStart {
        target: String,
    },
    CmdList {
        json: bool,
    },
    CmdRun {
        target: String,
    },
    SyncStatus {
        json: bool,
    },
    SyncRun {
        database_id: Option<String>,
        direction: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Help,
    Version,
    Gui(GuiLaunchOptions),
    Ctl(Vec<String>),
    Headless(HeadlessCommand),
}

pub fn version_text() -> String {
    format!("kerminal {}", env!("CARGO_PKG_VERSION"))
}

pub fn help_text() -> &'static str {
    "\
Kerminal — Fast, lightweight native terminal emulator & SSH manager

USAGE:
  kerminal [OPTIONS] [PATH] [-- COMMAND...]
  kerminal <SUBCOMMAND> [ARGS...]

GUI LAUNCHER (Linux, macOS, Windows):
  [PATH]                   Open Kerminal at PATH (or focus & open new tab)
  -C, --cwd <DIR>          Set initial working directory
  -t, --title <TITLE>      Set initial tab title
  -w, --new-window         Open a new window even if Kerminal is already running
  -f, --foreground         Stay attached to the launching terminal (do not detach)
  -e <CMD...>              Execute command in the opened tab (consumes remaining args)
  -- <CMD...>              Execute command in the opened tab (consumes remaining args)

HEADLESS CLI (Linux & macOS):
  ssh list [--json]                        List saved SSH profiles
  ssh <profile> [-- <command...>]          Open interactive SSH or run remote command
  sftp ls <profile> [path] [--json]        List remote directory via SFTP
  sftp cat <profile> <path>                Print remote file contents
  sftp get <profile> <remote> [local]      Download a remote file
  sftp put <profile> <local> <remote>      Upload a local file
  tunnel list [--json]                     List configured SSH tunnels
  tunnel start <name|id>                   Run an SSH tunnel in foreground (Ctrl+C to stop)
  cmd list [--json]                        List saved commands
  cmd run <name|id>                        Execute a saved command locally
  sync status [--json]                     Show external database sync status
  sync run [db_id] [--direction <dir>]     Trigger sync (push | pull | both)

LIVE GUI CONTROL:
  ctl <subcommand...>      Control a running Kerminal GUI instance (`kerminal ctl help`)

OPTIONS:
  -h, --help               Print this help message
  -V, --version            Print version information"
}

/// Parses CLI arguments (excluding `argv[0]`).
pub fn parse_args(args: &[String]) -> Result<CliAction, String> {
    if args.is_empty() {
        return Ok(CliAction::Gui(GuiLaunchOptions::default()));
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(CliAction::Help),
        "-V" | "--version" | "version" => Ok(CliAction::Version),
        "ctl" => Ok(CliAction::Ctl(args[1..].to_vec())),
        "ssh" => parse_ssh(&args[1..]).map(CliAction::Headless),
        "sftp" => parse_sftp(&args[1..]).map(CliAction::Headless),
        "tunnel" => parse_tunnel(&args[1..]).map(CliAction::Headless),
        "cmd" => parse_cmd(&args[1..]).map(CliAction::Headless),
        "sync" => parse_sync(&args[1..]).map(CliAction::Headless),
        _ => parse_gui_args(args).map(CliAction::Gui),
    }
}

fn parse_gui_args(args: &[String]) -> Result<GuiLaunchOptions, String> {
    let mut opts = GuiLaunchOptions::default();
    let mut positional_path: Option<String> = None;
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "-h" | "--help" => return Err("Use `kerminal --help` for usage.".to_string()),
            "-C" | "--cwd" => {
                i += 1;
                let dir = args
                    .get(i)
                    .ok_or_else(|| format!("{arg} requires a directory path"))?;
                opts.cwd = Some(resolve_path_arg(dir));
            }
            "-t" | "--title" => {
                i += 1;
                let title = args
                    .get(i)
                    .ok_or_else(|| format!("{arg} requires a title"))?;
                opts.title = Some(title.clone());
            }
            "-w" | "--new-window" => {
                opts.new_window = true;
            }
            "-f" | "--foreground" => {
                opts.foreground = true;
            }
            "-e" | "--" => {
                let rest = &args[i + 1..];
                if rest.is_empty() {
                    return Err(format!("{arg} requires a command"));
                }
                opts.command = Some(join_command_args(rest));
                break;
            }
            other if other.starts_with('-') => {
                return Err(format!("Unknown option '{other}'. Try `kerminal --help`."));
            }
            path_arg => {
                if positional_path.is_some() {
                    return Err(format!(
                        "Unexpected extra argument '{path_arg}'. Use `-e` or `--` to pass a command."
                    ));
                }
                positional_path = Some(resolve_path_arg(path_arg));
            }
        }
        i += 1;
    }

    if opts.cwd.is_none() {
        opts.cwd = positional_path;
    }

    Ok(opts)
}

fn parse_ssh(args: &[String]) -> Result<HeadlessCommand, String> {
    if args.is_empty() {
        return Err("Usage: kerminal ssh <list | <profile> [-- <command...>]>".to_string());
    }
    if args[0] == "list" {
        let json = args[1..].iter().any(|a| a == "--json");
        return Ok(HeadlessCommand::SshList { json });
    }

    let profile = args[0].clone();
    let rest = &args[1..];
    if rest.is_empty() {
        return Ok(HeadlessCommand::SshConnect {
            profile,
            command: None,
        });
    }

    let cmd_slice = if rest[0] == "--" {
        if rest.len() == 1 {
            return Err("`--` requires a remote command".to_string());
        }
        &rest[1..]
    } else {
        rest
    };

    Ok(HeadlessCommand::SshConnect {
        profile,
        command: Some(join_command_args(cmd_slice)),
    })
}

fn parse_sftp(args: &[String]) -> Result<HeadlessCommand, String> {
    let sub = args.first().map(String::as_str).ok_or_else(|| {
        "Usage: kerminal sftp <ls|cat|get|put> <profile> ...".to_string()
    })?;
    let rest = &args[1..];
    match sub {
        "ls" => {
            let mut positional = Vec::new();
            let mut json = false;
            for a in rest {
                if a == "--json" {
                    json = true;
                } else if a.starts_with('-') {
                    return Err(format!("Unknown flag for sftp ls: {a}"));
                } else {
                    positional.push(a.clone());
                }
            }
            let profile = positional
                .first()
                .cloned()
                .ok_or_else(|| "Usage: kerminal sftp ls <profile> [path] [--json]".to_string())?;
            let path = positional.get(1).cloned();
            Ok(HeadlessCommand::SftpLs {
                profile,
                path,
                json,
            })
        }
        "cat" => {
            if rest.len() < 2 {
                return Err("Usage: kerminal sftp cat <profile> <path>".to_string());
            }
            Ok(HeadlessCommand::SftpCat {
                profile: rest[0].clone(),
                path: rest[1].clone(),
            })
        }
        "get" => {
            if rest.len() < 2 {
                return Err("Usage: kerminal sftp get <profile> <remote> [local]".to_string());
            }
            Ok(HeadlessCommand::SftpGet {
                profile: rest[0].clone(),
                remote: rest[1].clone(),
                local: rest.get(2).cloned(),
            })
        }
        "put" => {
            if rest.len() < 3 {
                return Err("Usage: kerminal sftp put <profile> <local> <remote>".to_string());
            }
            Ok(HeadlessCommand::SftpPut {
                profile: rest[0].clone(),
                local: rest[1].clone(),
                remote: rest[2].clone(),
            })
        }
        other => Err(format!(
            "Unknown sftp subcommand '{other}'. Expected ls, cat, get, or put."
        )),
    }
}

fn parse_tunnel(args: &[String]) -> Result<HeadlessCommand, String> {
    let sub = args.first().map(String::as_str).ok_or_else(|| {
        "Usage: kerminal tunnel <list [--json] | start <name|id>>".to_string()
    })?;
    match sub {
        "list" => {
            let json = args[1..].iter().any(|a| a == "--json");
            Ok(HeadlessCommand::TunnelList { json })
        }
        "start" => {
            let target = args
                .get(1)
                .cloned()
                .ok_or_else(|| "Usage: kerminal tunnel start <name|id>".to_string())?;
            Ok(HeadlessCommand::TunnelStart { target })
        }
        other => Err(format!(
            "Unknown tunnel subcommand '{other}'. Expected list or start."
        )),
    }
}

fn parse_cmd(args: &[String]) -> Result<HeadlessCommand, String> {
    let sub = args.first().map(String::as_str).ok_or_else(|| {
        "Usage: kerminal cmd <list [--json] | run <name|id>>".to_string()
    })?;
    match sub {
        "list" => {
            let json = args[1..].iter().any(|a| a == "--json");
            Ok(HeadlessCommand::CmdList { json })
        }
        "run" => {
            let target = args
                .get(1)
                .cloned()
                .ok_or_else(|| "Usage: kerminal cmd run <name|id>".to_string())?;
            Ok(HeadlessCommand::CmdRun { target })
        }
        other => Err(format!(
            "Unknown cmd subcommand '{other}'. Expected list or run."
        )),
    }
}

fn parse_sync(args: &[String]) -> Result<HeadlessCommand, String> {
    let sub = args.first().map(String::as_str).ok_or_else(|| {
        "Usage: kerminal sync <status [--json] | run [db_id] [--direction push|pull|both]>"
            .to_string()
    })?;
    match sub {
        "status" => {
            let json = args[1..].iter().any(|a| a == "--json");
            Ok(HeadlessCommand::SyncStatus { json })
        }
        "run" => {
            let mut database_id: Option<String> = None;
            let mut direction: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--direction" => {
                        i += 1;
                        let val = args
                            .get(i)
                            .ok_or_else(|| "--direction requires a value (push|pull|both)".to_string())?;
                        direction = Some(val.clone());
                    }
                    other if other.starts_with('-') => {
                        return Err(format!("Unknown flag for sync run: {other}"));
                    }
                    other => {
                        if database_id.is_some() {
                            return Err(format!("Unexpected extra argument '{other}'"));
                        }
                        database_id = Some(other.to_string());
                    }
                }
                i += 1;
            }
            Ok(HeadlessCommand::SyncRun {
                database_id,
                direction,
            })
        }
        other => Err(format!(
            "Unknown sync subcommand '{other}'. Expected status or run."
        )),
    }
}

/// Resolves a user-supplied path (expanding `~` and relative segments) to an absolute directory string.
pub fn resolve_path_arg(raw: &str) -> String {
    let expanded: PathBuf = if raw == "~" {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from(raw))
    } else if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        dirs::home_dir()
            .map(|h| h.join(rest))
            .unwrap_or_else(|| PathBuf::from(raw))
    } else {
        PathBuf::from(raw)
    };

    let abs = if expanded.is_absolute() {
        expanded
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(expanded)
    } else {
        expanded
    };

    let dir_candidate = if abs.is_file() {
        abs.parent().map(Path::to_path_buf).unwrap_or(abs)
    } else {
        abs
    };

    let normalized = std::fs::canonicalize(&dir_candidate).unwrap_or(dir_candidate);
    strip_windows_verbatim(normalized).to_string_lossy().into_owned()
}

fn strip_windows_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path
}

fn join_command_args(args: &[String]) -> String {
    if args.len() == 1 {
        return args[0].clone();
    }
    args.iter()
        .map(|arg| {
            if arg.is_empty()
                || arg.contains(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '\\' | '$'))
            {
                format!("'{}'", arg.replace('\'', "'\\''"))
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parses_empty_help_version_and_ctl() {
        assert_eq!(parse_args(&[]).unwrap(), CliAction::Gui(GuiLaunchOptions::default()));
        assert_eq!(parse_args(&s(&["--help"])).unwrap(), CliAction::Help);
        assert_eq!(parse_args(&s(&["-V"])).unwrap(), CliAction::Version);
        assert_eq!(
            parse_args(&s(&["ctl", "tabs", "--json"])).unwrap(),
            CliAction::Ctl(s(&["tabs", "--json"]))
        );
    }

    #[test]
    fn parses_gui_launcher_flags_and_commands() {
        let CliAction::Gui(opts) =
            parse_args(&s(&[".", "--new-window", "--foreground", "--title", "Dev"])).unwrap()
        else {
            panic!("expected Gui");
        };
        assert!(opts.cwd.is_some());
        assert!(opts.new_window);
        assert!(opts.foreground);
        assert_eq!(opts.title.as_deref(), Some("Dev"));
        assert!(opts.command.is_none());

        let CliAction::Gui(cmd_opts) =
            parse_args(&s(&["--cwd", "/tmp", "-e", "cargo", "watch", "-x", "test"])).unwrap()
        else {
            panic!("expected Gui");
        };
        assert_eq!(cmd_opts.command.as_deref(), Some("cargo watch -x test"));

        let CliAction::Gui(dash_opts) = parse_args(&s(&["--", "htop"])).unwrap() else {
            panic!("expected Gui");
        };
        assert_eq!(dash_opts.command.as_deref(), Some("htop"));
    }

    #[test]
    fn parses_headless_subcommands() {
        assert_eq!(
            parse_args(&s(&["ssh", "list", "--json"])).unwrap(),
            CliAction::Headless(HeadlessCommand::SshList { json: true })
        );
        assert_eq!(
            parse_args(&s(&["ssh", "prod", "--", "uname", "-a"])).unwrap(),
            CliAction::Headless(HeadlessCommand::SshConnect {
                profile: "prod".to_string(),
                command: Some("uname -a".to_string()),
            })
        );
        assert_eq!(
            parse_args(&s(&["sftp", "ls", "prod", "/var/log", "--json"])).unwrap(),
            CliAction::Headless(HeadlessCommand::SftpLs {
                profile: "prod".to_string(),
                path: Some("/var/log".to_string()),
                json: true,
            })
        );
        assert_eq!(
            parse_args(&s(&["tunnel", "start", "db-tunnel"])).unwrap(),
            CliAction::Headless(HeadlessCommand::TunnelStart {
                target: "db-tunnel".to_string(),
            })
        );
        assert_eq!(
            parse_args(&s(&["cmd", "run", "deploy"])).unwrap(),
            CliAction::Headless(HeadlessCommand::CmdRun {
                target: "deploy".to_string(),
            })
        );
        assert_eq!(
            parse_args(&s(&["sync", "run", "db1", "--direction", "pull"])).unwrap(),
            CliAction::Headless(HeadlessCommand::SyncRun {
                database_id: Some("db1".to_string()),
                direction: Some("pull".to_string()),
            })
        );
    }

    #[test]
    fn rejects_unknown_gui_flags() {
        assert!(parse_args(&s(&["--unknown-flag"])).is_err());
    }
}
