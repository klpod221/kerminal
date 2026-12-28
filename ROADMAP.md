# Kerminal Roadmap

This document outlines the planned direction and upcoming improvements for **Kerminal** v3.x.x . Our goal is to build a fast, lightweight, and secure native terminal emulator and SSH manager in Pure Rust and GPUI.

> [!NOTE]
> Priorities and target versions are flexible and may evolve based on community feedback and real-world usage.

---

## Recently Shipped (`v3.0.x`)

- [x] Redesigned dual-pane SFTP workspace with symmetric independent endpoints (`Local↔Local`, `Local↔Remote`, `Remote↔Remote`), per-pane searchable host picker, path history, compact action bar, and resizable panes/transfer drawer
- [x] Pure Rust + GPUI native desktop rewrite organized as a 4-crate Cargo workspace (`kerminal-core`, `kerminal-ui`, `kerminal-term`, `kerminal-app`)
- [x] Inline image protocol support (Sixel, Kitty Graphics, and iTerm2)
- [x] Native self-updater with signed update metadata and Markdown release notes
- [x] Modern Windows ConPTY bundling and frame-paced terminal redraws
- [x] Dual-pane SFTP browser with a built-in code editor and revision conflict checks
- [x] Multi-device encrypted sync (MySQL, PostgreSQL, MongoDB) with AES-256-GCM, Argon2, and OS keychain integration

---

## Stability, Safety & Core Polish

Focused on reliability, security hardening, and day-to-day polish without increasing complexity.

- [x] **Hybrid release build profile**: Use `opt-level = "z"` globally while keeping `opt-level = 3` for terminal, renderer, and cryptographic hot paths to shrink binary size without sacrificing FPS
- [x] **Reliable child process-tree cleanup**: Reap spawned subshells cleanly on tab close and app exit (process groups on Unix, `taskkill /T /F` fallback on Windows)
- [x] **SSH stack upgrade & `known_hosts` hardening**: Upgrade `russh` to `0.54` (removing deprecated `russh-keys`) and harden `known_hosts` storage with atomic writes, file locking, symlink rejection, and `@revoked` key checks
- [x] **Terminal input safety**: Add a bounded OSC input filter before the VTE parser and a Safe Multiline Paste preview dialog
- [x] **Close-tab & quit confirmation gates**: Prompt before closing tabs with active running sessions and before discarding unsaved SFTP editor buffers
- [x] **macOS native polish**: Native macOS menu bar and clean Quit action shutdown routing *(Dock reopen requires GPUI 0.3+)*
- [x] **Silent background update checks**: Check for updates quietly on startup and show a subtle update indicator in the TopBar
- [x] **Automated testing & structured logging**: Expand unit/integration test coverage across `kerminal-core` and `kerminal-term`, and adopt structured rotating file logging with `tracing`
- [x] **CI architecture guard (`xtask`)**: Automated crate dependency-boundary checks and CI workflow (`.github/workflows/ci.yml`)

---

## Power-User Terminal & SSH Experience

Leveling up keyboard ergonomics, SSH resilience, and desktop integration.

- [x] **Kitty Keyboard Protocol**: Full CSI u / Kitty keyboard flags support for modern TUIs (Neovim, Helix, Tmux, fish)
- [x] **SSH connection pooling & auto-reconnect**: Reuse live SSH/SFTP connections (with liveness guard) and automatically reconnect dropped SSH sessions (exponential backoff, up to 3 attempts)
- [x] **Shell Integration (OSC 133)**: Prompt jumping (`Ctrl+Shift+Up`/`Down`) and Copy Last Output (`Ctrl+Shift+L`)
- [x] **Pane Zoom, Vi Copy Mode & Quick Select**: Pane Zoom (`Ctrl+Shift+Z`), Vi Copy Mode (`Ctrl+Shift+X`), and Quick Select (`Ctrl+Shift+Space`)
- [x] **Multi-window & Colored Tab Groups**: Color-coded tab groups (e.g., `prod`, `staging`, `dev`) and zero-disconnect tab detach/merge across independent windows
- [x] **Asciicast recording & Keyword highlighting**: Record terminal sessions to `.cast` files (`Ctrl+Shift+R`) and highlight severity keywords (`Ctrl+Shift+H` toggle)
- [x] **Desktop integration**: Single-instance activation and OS notifications for completed file transfers
- [x] **Appearance & theming**: Light / Dark / System mode and `.itermcolors` theme import

---

## Command-Line Experience (CLI)

First-class terminal ergonomics for launching Kerminal from any shell and operating on your encrypted vault headlessly.

- [x] **Live GUI remote control (`kerminal ctl`)**: Inspect and control open tabs, SSH sessions, SFTP, tunnels, and saved commands over local IPC
- [x] **CLI launcher & single-instance forwarding**: Open Kerminal from any shell via `kerminal [path]`, `--cwd`, `-e` / `-- <cmd>`, `--title`, `--new-window`, `--help`, and `--version`, forwarding to an existing window via IPC when already running (Linux, macOS, and Windows)
- [x] **Headless CLI for SSH, SFTP, Tunnels & Sync (Linux & macOS)**: Run `kerminal ssh`, `kerminal sftp`, `kerminal tunnel`, `kerminal cmd`, and `kerminal sync` directly in the terminal without opening the GUI, reusing `kerminal-core` and OS keychain auto-unlock *(Windows stays focused on the GUI launcher to keep a single clean binary)*

---

## AI Workflows, Protocols & Remote Operations

Extending Kerminal for modern AI-assisted workflows and everyday server operations.

- [x] **Dual-mode MCP Server (`kerminal-mcp`)**: Support both headless `stdio` and local Streamable HTTP so external AI coding agents can safely interact with PTY, SSH, and SFTP sessions
- [x] **Built-in AI Agent Panel**: Dock Claude Code, Codex, Antigravity or custom CLI agents alongside the active terminal with bound session context
- [ ] **Telnet & Serial port support**: Native Telnet and Serial console sessions with a dedicated serial control toolbar for network and embedded workflows
- [ ] **ZMODEM (`rz` / `sz`)**: Upload and download files directly inside SSH sessions
- [ ] **Lightweight SSH Server Monitor**: Compact sidebar/drawer panel for CPU, memory, disk usage, and running processes
- [ ] **Optional Git-backed encrypted config sync**: Complement existing MySQL, PostgreSQL, and MongoDB sync providers
- [ ] **Shared `klpod221-vault` crypto primitives**: Reuse shared AES-256-GCM / Argon2 / OS keychain primitives from `klpod221-kit` while preserving 100% backwards compatibility with existing encrypted Kerminal vaults

---

## Design Principles & Non-Goals

To keep Kerminal fast, compact, and maintainable, we intentionally avoid:

- Embedded WebViews or browser-based UI layers
- Heavyweight remote desktop stacks (such as embedded RDP with video codec pipelines)
- Large custom plugin/marketplace runtimes when standard protocols like MCP already cover integration needs cleanly
- Unnecessary vendoring or long-lived forks of upstream crates unless required to unblock a critical bug

---

## Feedback & Contributing

Have a feature request, bug report, or feedback on these priorities? Please open an issue on [GitHub Issues](https://github.com/klpod221/kerminal/issues).
