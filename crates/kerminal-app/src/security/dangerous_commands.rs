// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Critical,
    High,
    Medium,
}

impl Severity {
    pub fn label(&self) -> &'static str {
        match self {
            Severity::Critical => "CRITICAL",
            Severity::High => "HIGH",
            Severity::Medium => "MEDIUM",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DangerousCommandPattern {
    pub id: &'static str,
    pub name: &'static str,
    pub severity: Severity,
    pub description: &'static str,
}

struct CompiledPattern {
    meta: DangerousCommandPattern,
    regex: Regex,
}

fn compiled_patterns() -> &'static [CompiledPattern] {
    static PATTERNS: OnceLock<Vec<CompiledPattern>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        vec![
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "rm-root-all",
                    name: "Recursive Force Delete Root/System",
                    severity: Severity::Critical,
                    description: "Permanently deletes files recursively across root, home, or wildcards.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)(?:sudo\s+)?rm\s+(?:-[a-zA-Z0-9_-]+\s+)*(?:-[a-zA-Z]*r[a-zA-Z]*f[a-zA-Z]*-?|-[a-zA-Z]*f[a-zA-Z]*r[a-zA-Z]*-?|--recursive|--force)\s+(?:-[a-zA-Z0-9_-]+\s+)*(?:/\*?|~(?:/\*?)?|\*|\.\*|\.\./)(?:\s+.*)?$",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "mkfs-raw",
                    name: "Format Disk / Filesystem",
                    severity: Severity::Critical,
                    description: "Creates a new filesystem on a partition or disk, destroying all existing data.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)(?:sudo\s+)?mkfs(?:\.[a-zA-Z0-9]+)?\s+/dev/[a-zA-Z0-9_-]+",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "dd-disk-overwrite",
                    name: "Raw Disk Direct Write (dd)",
                    severity: Severity::Critical,
                    description: "Writes raw stream directly to storage device, corrupting partition tables and data.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)(?:sudo\s+)?dd\s+.*of=/dev/(?:sd[a-z]|nvme[0-9]n[0-9]|hd[a-z]|vd[a-z]|loop[0-9]|mmcblk[0-9])",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "shutdown-reboot",
                    name: "System Shutdown / Reboot",
                    severity: Severity::High,
                    description: "Halts, powers off, or reboots the operating system immediately.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)(?:sudo\s+)?(?:shutdown(?:\s+-[a-zA-Z0-9]+)?|\breboot\b|\bpoweroff\b|\binit\s+0\b|\binit\s+6\b)",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "chmod-777-root",
                    name: "Full Permissive Permissions (chmod 777)",
                    severity: Severity::High,
                    description: "Gives unrestricted read/write/execute permissions to all users across system directories.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)(?:sudo\s+)?chmod\s+(?:-[a-zA-Z]*R[a-zA-Z]*\s+)?(?:777|0777|a\+rwx)(?:\s+-[a-zA-Z]*R[a-zA-Z]*)?\s+(?:/(?:\s|$)|~(?:\s|$)|(?:/etc|/usr|/var|/bin|/sbin)(?:/|\s|$))",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "fork-bomb",
                    name: "Shell Fork Bomb",
                    severity: Severity::Critical,
                    description: "Spawns infinite recursive background processes, exhausting OS process table (DoS).",
                },
                regex: Regex::new(r"(?:^|[;&|]\s*):\(\)\s*\{\s*:\|:&\s*\};:").unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "kubectl-delete-all",
                    name: "Kubernetes Mass Delete",
                    severity: Severity::High,
                    description: "Destroys all Kubernetes resources, entire namespaces, or cluster nodes.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)kubectl\s+delete\s+(?:all|namespace|namespaces|ns|node|nodes)\b",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "drop-database",
                    name: "Database Drop Table/Database",
                    severity: Severity::High,
                    description: "Irrevocably deletes entire database schema or table data.",
                },
                regex: Regex::new(
                    r"(?i)(?:^|[;&|]\s*)(?:drop\s+database|drop\s+table\s+.*cascade|truncate\s+table)\b",
                )
                .unwrap(),
            },
            CompiledPattern {
                meta: DangerousCommandPattern {
                    id: "git-reset-hard",
                    name: "Git Hard Reset Without Stash",
                    severity: Severity::Medium,
                    description: "Discards all uncommitted changes and resets branch head, losing unstaged work.",
                },
                regex: Regex::new(r"(?i)(?:^|[;&|]\s*)git\s+reset\s+--hard\b").unwrap(),
            },
        ]
    })
}

fn named_fork_bomb_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?:^|[;&|]\s*)([a-zA-Z_0-9]+)\(\)\s*\{\s*([a-zA-Z_0-9]+)\s*\|\s*([a-zA-Z_0-9]+)\s*&\s*\}\s*;\s*([a-zA-Z_0-9]+)",
        )
        .unwrap()
    })
}

/// Token-based check for `rm` invocations that combine recursive+force flags (possibly split across
/// several flags such as `-r -f`) and target root/home/wildcards. Also handles `/bin/rm`, `\rm`,
/// `sudo`, `env`, `command` prefixes.
fn is_rm_recursive_force_on_root(command: &str) -> bool {
    for segment in command.split([';', '&', '|']) {
        let mut tokens = segment.split_whitespace().peekable();
        while let Some(t) = tokens.peek() {
            if matches!(*t, "sudo" | "env" | "command" | "nohup" | "doas") {
                tokens.next();
            } else {
                break;
            }
        }
        let Some(first) = tokens.next() else { continue };
        let base = first.trim_start_matches('\\');
        let base = base.rsplit('/').next().unwrap_or(base);
        if base != "rm" {
            continue;
        }
        let (mut recursive, mut force, mut root_target) = (false, false, false);
        for tok in tokens {
            if let Some(long) = tok.strip_prefix("--") {
                match long {
                    "recursive" => recursive = true,
                    "force" => force = true,
                    _ => {}
                }
            } else if let Some(short) = tok.strip_prefix('-') {
                recursive |= short.contains(['r', 'R']);
                force |= short.contains('f');
            } else if matches!(tok, "/" | "/*" | "~" | "~/" | "~/*" | "*" | ".*" | "../") {
                root_target = true;
            }
        }
        if recursive && force && root_target {
            return true;
        }
    }
    false
}

/// Checks if a raw command line matches any of the dangerous command rules.
pub fn detect_dangerous_command(raw_command_line: &str) -> Option<DangerousCommandPattern> {
    let trimmed = raw_command_line.trim();
    if trimmed.len() < 3 {
        return None;
    }

    for entry in compiled_patterns() {
        if entry.regex.is_match(trimmed) {
            return Some(entry.meta.clone());
        }
    }

    if is_rm_recursive_force_on_root(trimmed) {
        return Some(compiled_patterns()[0].meta.clone());
    }

    // Named fork bomb check (Rust `regex` has no backreferences)
    if let Some(caps) = named_fork_bomb_regex().captures(trimmed) {
        if let (Some(a), Some(b), Some(c), Some(d)) =
            (caps.get(1), caps.get(2), caps.get(3), caps.get(4))
        {
            if a.as_str() == b.as_str() && b.as_str() == c.as_str() && c.as_str() == d.as_str() {
                return Some(DangerousCommandPattern {
                    id: "fork-bomb",
                    name: "Shell Fork Bomb",
                    severity: Severity::Critical,
                    description: "Spawns infinite recursive background processes, exhausting OS process table (DoS).",
                });
            }
        }
    }

    None
}

const MAX_BUFFER_CHARS: usize = 4096;

/// Tracks user-typed command lines per terminal (up to 4096 chars) for pre-execution inspection.
#[derive(Debug, Default)]
pub struct CommandLineBuffer {
    buf: String,
    char_count: usize,
    in_escape: bool,
    in_csi: bool,
}

impl CommandLineBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.char_count = 0;
        self.in_escape = false;
        self.in_csi = false;
    }

    /// Feeds outgoing PTY bytes/chars into the line buffer.
    /// Returns `Some(trimmed_command)` when Enter (`\r` or `\n`) is encountered.
    /// NOTE: processing stops at the first Enter; callers must feed multi-line input one line at a
    /// time (see `split_lines_inclusive`). Caller should call `clear()` once the command is handled.
    pub fn push_input(&mut self, data: &str) -> Option<String> {
        for ch in data.chars() {
            if self.in_escape {
                if self.in_csi {
                    if ('@'..='~').contains(&ch) {
                        self.in_escape = false;
                        self.in_csi = false;
                    }
                    continue;
                }
                if ch == '[' {
                    self.in_csi = true;
                    continue;
                }
                self.in_escape = false;
                continue;
            }

            match ch {
                '\x1b' => {
                    self.in_escape = true;
                    self.in_csi = false;
                }
                '\x03' | '\x15' => {
                    // Ctrl+C or Ctrl+U clears the current line
                    self.buf.clear();
                    self.char_count = 0;
                }
                '\x7f' | '\x08' => {
                    // Backspace
                    if self.buf.pop().is_some() {
                        self.char_count -= 1;
                    }
                }
                '\r' | '\n' => {
                    let trimmed = self.buf.trim().to_string();
                    if trimmed.is_empty() {
                        self.buf.clear();
                        self.char_count = 0;
                        return None;
                    }
                    return Some(trimmed);
                }
                c if !c.is_control() => {
                    if self.char_count < MAX_BUFFER_CHARS {
                        self.buf.push(c);
                        self.char_count += 1;
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// Splits input into segments that each end at (and include) one `\r` or `\n`, so a multi-line
/// paste can be inspected line by line.
pub fn split_lines_inclusive(data: &str) -> impl Iterator<Item = &str> {
    data.split_inclusive(['\r', '\n'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_nine_dangerous_patterns() {
        let cases = [
            ("rm -rf /", "rm-root-all"),
            ("sudo rm -fr ~/*", "rm-root-all"),
            ("sudo mkfs.ext4 /dev/sda1", "mkfs-raw"),
            ("sudo dd if=/dev/zero of=/dev/nvme0n1 bs=1M", "dd-disk-overwrite"),
            ("sudo shutdown -h now", "shutdown-reboot"),
            ("reboot", "shutdown-reboot"),
            ("sudo chmod -R 777 /etc", "chmod-777-root"),
            (":(){ :|:& };:", "fork-bomb"),
            ("bomb(){ bomb|bomb& };bomb", "fork-bomb"),
            ("kubectl delete ns production", "kubectl-delete-all"),
            ("DROP DATABASE prod;", "drop-database"),
            ("git reset --hard HEAD~1", "git-reset-hard"),
        ];

        for (cmd, expected_id) in cases {
            let found = detect_dangerous_command(cmd)
                .unwrap_or_else(|| panic!("Expected '{cmd}' to match {expected_id}"));
            assert_eq!(found.id, expected_id, "mismatch for {cmd}");
        }
    }

    #[test]
    fn allows_safe_commands() {
        for safe in ["ls -la", "rm -rf ./target", "git status", "cargo test"] {
            assert!(detect_dangerous_command(safe).is_none(), "false positive: {safe}");
        }
    }

    #[test]
    fn detects_separate_flags_and_path_variants() {
        for cmd in ["rm -r -f /", "/bin/rm -rf /", "\\rm -rf ~", "env rm -fr *", "echo ok; rm -r -f /"] {
            assert!(detect_dangerous_command(cmd).is_some(), "missed: {cmd}");
        }
    }

    #[test]
    fn multiline_input_is_inspected_per_line() {
        let mut buf = CommandLineBuffer::new();
        let mut found = None;
        for seg in split_lines_inclusive("echo ok\nrm -rf /\n") {
            if let Some(cmd) = buf.push_input(seg) {
                if detect_dangerous_command(&cmd).is_some() {
                    found = Some(cmd);
                    break;
                }
                buf.clear();
            }
        }
        assert_eq!(found.as_deref(), Some("rm -rf /"));
    }

    #[test]
    fn line_buffer_handles_editing_and_escapes() {
        let mut buf = CommandLineBuffer::new();
        assert_eq!(buf.push_input("rm -rf /tmp\x15"), None);
        assert_eq!(buf.push_input("git reset --harx\x7fd\x1b[A\r"), Some("git reset --hard".into()));
        buf.clear();
        assert_eq!(buf.push_input("\x03ls\r"), Some("ls".into()));
    }
}
