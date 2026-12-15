# Development Guide

Guide for setting up the development environment and contributing to Kerminal.

## Prerequisites

### Required Tools

| Tool | Version | Purpose |
|------|---------|---------|
| Rust | Latest stable | Workspace compiler & Cargo |

### System Dependencies (Linux)

- **Debian / Ubuntu**:
  ```bash
  sudo apt install build-essential pkg-config libssl-dev libsqlite3-dev \
    libwayland-dev libxkbcommon-dev libvulkan-dev libfontconfig1-dev
  ```
- **Arch Linux**:
  ```bash
  sudo pacman -S base-devel openssl sqlite wayland libxkbcommon vulkan-icd-loader fontconfig
  ```

## Getting Started

```bash
git clone https://github.com/klpod221/kerminal.git
cd kerminal
```

### Run in Development Mode

```bash
cargo run
```

With debug logging:

```bash
RUST_LOG=debug cargo run
```

### Run Tests & CI Checks

```bash
cargo test --workspace   # tests only
cargo xtask arch         # crate dependency-boundary guard
cargo xtask ci           # arch + cargo check + cargo test (same as GitHub Actions)
```

::: tip Performance
`cargo run` builds in debug mode, which is much slower for terminal throughput. Use `cargo run --release` when judging performance.
:::

### Build for Production

```bash
cargo build --release
```

The compiled binary will be available at `target/release/kerminal`.

## Project Structure

Kerminal is a Pure Rust Cargo Workspace under `crates/`:

```text
kerminal/
├── Cargo.toml                  # Workspace manifest & shared dependencies
├── crates/
│   ├── kerminal-core/          # Core domain: PTY, SSH/russh, SFTP, DB, Encryption, Sync, Updater
│   ├── kerminal-ui/            # Reusable GPUI UI kit & 28 theme presets
│   ├── kerminal-term/          # GPUI terminal renderer & emulation (alacritty_terminal, inline images, Kitty keyboard, OSC 133, recorder)
│   ├── kerminal-mcp/           # Dual-mode MCP server (stdio + Streamable HTTP)
│   ├── kerminal-cli/           # Unified CLI parser, `kerminal ctl` IPC client, and headless CLI (Linux & macOS)
│   └── kerminal-app/           # Main desktop binary (AppShell, TopBar, Workspace, SFTP, Modals)
├── xtask/                      # `cargo xtask arch|ci` developer tooling
├── docs/                       # VitePress documentation site
├── flatpak/                    # Flatpak packaging manifest
└── scripts/                    # Release & version scripts
```

## Documentation Site

```bash
cd docs
npm install
npm run docs:dev
```
