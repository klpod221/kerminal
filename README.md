<div align="center">
    <h1>Kerminal: Modern Terminal Emulator & SSH Manager</h1>
    <p>A powerful, GPU-accelerated terminal emulator with advanced SSH management, dual-pane SFTP browser, multi-device sync, and enterprise-grade encryption built in Pure Rust with GPUI.</p>
    <img src="https://img.shields.io/github/last-commit/klpod221/kerminal?style=for-the-badge&color=74c7ec&labelColor=111827" alt="Last Commit">
    <img src="https://img.shields.io/github/stars/klpod221/kerminal?style=for-the-badge&color=facc15&labelColor=111827" alt="GitHub Stars">
    <img src="https://img.shields.io/github/repo-size/klpod221/kerminal?style=for-the-badge&color=a78bfa&labelColor=111827" alt="Repo Size">
    <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg?style=for-the-badge&color=34d399&labelColor=111827" alt="License">
    <br/>
    <a href="https://github.com/sponsors/klpod221">
        <img src="https://img.shields.io/badge/Sponsor-GitHub-ea4aaa?style=for-the-badge&logo=github&labelColor=111827" alt="GitHub Sponsors">
    </a>
    <a href="https://www.buymeacoffee.com/klpod221">
        <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black&labelColor=111827" alt="Buy Me a Coffee">
    </a>
</div>

## 📝 Description

**Kerminal** is a modern, GPU-accelerated terminal emulator that combines the power of a full-featured local terminal with advanced SSH connection management. Built in **Pure Rust** using **GPUI** and **`alacritty_terminal`**, Kerminal offers everything from multi-pane local shells and selective-tab broadcast input to encrypted SSH profiles, port forwarding, dual-pane SFTP with a built-in code editor, and multi-device synchronization—all in a fast native desktop application.

Perfect for developers, DevOps engineers, system administrators, and anyone who lives in the terminal and values security, organization, and productivity.

## 🚀 Table Of Content

- [📝 Description](#-description)
- [🚀 Table Of Content](#-table-of-content)
- [📸 Screenshots](#-screenshots)
  - [Main Interface](#main-interface)
  - [Dual-Pane SFTP](#dual-pane-sftp)
  - [Demo](#demo)
- [✨ Features](#-features)
  - [💻 Terminal Emulator](#-terminal-emulator)
  - [📡 SSH Management \& Tunneling](#-ssh-management--tunneling)
  - [💾 Session \& File Management](#-session--file-management)
  - [🔄 Security \& Synchronization](#-security--synchronization)
  - [🤖 AI Agent, Direct IPC \& MCP](#-ai-agent-direct-ipc--mcp)
  - [🎨 User Interface](#-user-interface)
- [📦 Installation Guide](#-installation-guide)
  - [Flatpak (Linux)](#flatpak-linux)
  - [Arch Linux (install from AUR)](#arch-linux-install-from-aur)
  - [Other Platforms (Windows, macOS, Linux)](#other-platforms-windows-macos-linux)
- [🚀 Development](#-development)
  - [Prerequisites](#prerequisites)
  - [Installation](#installation)
  - [Project Structure](#project-structure)
  - [Key Technologies](#key-technologies)
- [🔒 Security Considerations](#-security-considerations)
- [🤝 Contributing](#-contributing)
- [❗ Known Issues](#-known-issues)
- [📝 License](#-license)
- [👤 Author](#-author)
- [🙏 Acknowledgments](#-acknowledgments)
- [📮 Support](#-support)
- [👥 Contributors](#-contributors)
- [⭐ Star History](#-star-history)

## 📸 Screenshots

### Main Interface

![Kerminal Main Interface](docs/public/screenshots/MainInterface.png)

### Dual-Pane SFTP

![Kerminal Dual-Pane SFTP](docs/public/screenshots/SftpWorkspace.png)

### Demo

[Kerminal Basic Demo](https://github.com/user-attachments/assets/a79f7777-69f5-4ca6-8961-204e066108ff)

## ✨ Features

### 💻 Terminal Emulator
- Multiple tabs and recursive split panes with drag & drop, **Pane Zoom** (`Ctrl+Shift+Z`), and **color-coded tabs**
- **Zero-disconnect multi-window**: detach a tab into its own window (right-click or drag it onto the TopBar) and re-attach it later without dropping the PTY/SSH session
- Native shell integration (bash, zsh, fish, PowerShell, etc.)
- GPU-accelerated rendering via GPUI + `alacritty_terminal`
- Inline images (Sixel, Kitty Graphics, and iTerm2) and **Kitty Keyboard Protocol** for modern TUIs
- **OSC 133 shell integration**: prompt jumping (`Ctrl+Shift+Up`/`Down`), Copy Last Output (`Ctrl+Shift+L`), and a command history tab with exit codes
- **Vi Copy Mode** (`Ctrl+Shift+X`), on-terminal **Quick Select** hints for URLs/paths/IPs/UUIDs/hashes (`Ctrl+Shift+Space`), and severity **keyword highlighting** (`Ctrl+Shift+H`)
- **Session recording** to Asciicast (`.cast`) or plain text (`.log`), plus scrollback export, from the terminal right-click menu (`Ctrl+Shift+R`)
- Selective-tab Broadcast Input, Dangerous Command Guard, and Safe Multiline Paste preview
- Clickable URL links, mouse reporting (SGR/X10), history search, and Command Palette

### 📡 SSH Management & Tunneling
- Profile organization with groups, colors, and descriptions
- Authentication via password and SSH keys
- Hardened `known_hosts` handling (atomic writes, file locking, `@revoked` key checks) and automatic reconnect with exponential backoff for dropped SSH sessions
- Built-in SSH key manager (import, export, connection testing)
- Proxy support (HTTP, SOCKS4/5)
- Jump Host Chain for connecting through multiple bastion hosts
- Port forwarding (Local, Remote, Dynamic SOCKS)
- Automatic parsing of `~/.ssh/config`

### 💾 Session & File Management
- Saved commands library with groups, secret masking, and syntax highlighting
- Symmetric dual-pane SFTP workspace: each side can independently be **Local** or any SSH host (`Local↔Local`, `Local↔Remote`, `Remote↔Remote`), with drag & drop, search, sync compare, and a transfer queue
- OS notifications when file transfers complete
- Built-in Code Editor for editing remote and local files with revision conflict checks

### 🔄 Security & Synchronization
- Multi-device sync via MySQL/PostgreSQL/MongoDB
- AES-256-GCM encryption with master password
- Device-specific keys and OS keychain integration
- Configurable session auto-lock

### 🤖 AI Agent, Direct IPC & MCP
- **Built-in AI Agent Sidecar**: Toggleable, resizable sidecar pane (`Antigravity CLI`, `Claude Code`, `Codex CLI`, or any `Custom` CLI) with one-click **Install in Terminal**, **Inject / Update Skill** (`v1.0.0`), session history (rename, filter, resume), and **Send Context** (Selection, Last Command Output, or Screen Snapshot)
- **Direct Local IPC (`kerminal ctl`)**: Built-in Unix domain socket (`$TMPDIR/kerminal-<user>/kerminal.sock`, `0700`/`0600`) / Windows loopback IPC exposing all 33 terminal, SSH, SFTP, tunnel, saved command, and sync tools directly (`kerminal ctl help`)
- **External MCP Server**: Dual-mode Model Context Protocol server (`kerminal-mcp --stdio` and local Streamable HTTP on `127.0.0.1` with Bearer auth & secret redaction) in **Settings → MCP Server**, with an **Auto-Inject into AI Agent Sidecar** toggle for native MCP tool discovery — see the [AI Agent & MCP Guide](docs/guide/ai-agent.md) for templates and prompts

### 🎨 User Interface
- 28 built-in terminal themes, `.itermcolors` import, custom fonts, and UI scaling
- **Light / Dark / System** appearance mode and customizable keyboard shortcuts
- Unified Settings modal with integrated Sync, Backup & Restore, and Update checker
- Single-instance activation, structured rotating log files, and close-tab / unsaved-editor confirmation prompts

See the [Roadmap](ROADMAP.md) for what is planned next.

## 📦 Installation Guide

### Flatpak (Linux)

You can download the `.flatpak` file from the [Releases](https://github.com/klpod221/kerminal/releases/latest) page and install it using:
```bash
flatpak install /path/to/kerminal_*.flatpak
```

### Arch Linux (install from AUR)

- Using an AUR helper (e.g., yay):
```bash
yay -S kerminal # or kerminal-bin
```

- Manually:
```bash
git clone https://aur.archlinux.org/kerminal.git # or kerminal-bin.git
cd kerminal
makepkg -si
```

### Other Platforms (Windows, macOS, Linux)

1. Download the latest release from the [Releases](https://github.com/klpod221/kerminal/releases/latest) page
2. Follow the installation instructions for your operating system

## 🚀 Development

### Prerequisites
- **Rust** (latest stable, with `cargo`)
- **System libraries** (Linux): Wayland/X11, Vulkan/OpenGL, OpenSSL, SQLite, and fontconfig development headers

### Installation

1. Clone the repository
```bash
git clone https://github.com/klpod221/kerminal.git
cd kerminal
```

2. Run in development mode

```bash
cargo run
```

3. Run the full CI check (architecture guard + `cargo check` + tests)

```bash
cargo xtask ci
```

Or only the tests:

```bash
cargo test --workspace
```

4. Build for production

```bash
cargo build --release
```

The compiled binary will be available at `target/release/kerminal`.

### Project Structure

Kerminal is organized as a Pure Rust Cargo Workspace under `crates/`:

- **`crates/kerminal-core`**: Core business domain (PTY, SSH/`russh`, SFTP, multi-engine Database, Encryption, Sync, History, Saved Commands, Updater) without UI dependencies.
- **`klpod221-kit` (`klpod221-core`, `klpod221-ui`, `klpod221-gpui`)**: Shared ecosystem crates from crates.io (logging, paths, bundled Lucide icons, `CompositeAssetSource`, `Modal`, `Drawer`, `Button`, `TextInput`, `Select`, `CodeEditor`, `ContextMenu`, `Toast`, `TokioRuntime`).
- **`crates/kerminal-term`**: GPUI terminal renderer & emulation (`alacritty_terminal` session, `TerminalElement`, SGR/X10 mouse, URL links, inline image decoders, Kitty keyboard, OSC 133, session recorder).
- **`crates/kerminal-mcp`**: Dual-mode MCP server (`stdio` and Streamable HTTP) for external AI coding agents.
- **`crates/kerminal-cli`**: Unified CLI parser, IPC client (`kerminal ctl`), and headless CLI (`ssh`, `sftp`, `tunnel`, `cmd`, `sync` on Linux & macOS) without UI dependencies.
- **`crates/kerminal-app`**: Main desktop binary (`kerminal`) composing `AppShell`, `TopBar`, split-pane workspace, SFTP browser, SSH/Tunnel/Sync/Settings modals.
- **`xtask`**: Developer tooling (`cargo xtask arch` enforces crate dependency boundaries, `cargo xtask ci` runs the full local CI).

### Key Technologies

| Layer | Technology | Purpose |
|-------|-----------|---------|
| UI Framework | GPUI | GPU-accelerated native desktop UI |
| Terminal | `alacritty_terminal` | Terminal emulation & grid state |
| Core & Async | Rust + Tokio | Native performance and concurrency |
| SSH & SFTP | `russh` + `russh-sftp` | SSH protocol, tunnels, and SFTP |
| Database | SQLite, MySQL, PostgreSQL, MongoDB | Local and multi-device sync storage |
| Encryption | AES-256-GCM + Argon2 | Data encryption and key derivation |

## 🔒 Security Considerations

- All sensitive data encrypted at rest with AES-256-GCM
- Master password never stored, only verification hash
- Device-specific encryption keys prevent data access from other devices
- SSH private keys never leave the device unencrypted
- Sync data encrypted before transmission
- Automatic session locking after inactivity
- Platform keychain integration for secure auto-unlock

## 🤝 Contributing

Contributions are welcome! Please follow these guidelines:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## ❗ Known Issues

- Limited support for some SSH authentication methods
- **Windows CLI limitations**: To keep Kerminal as a single clean desktop binary without an extra console shim, Windows focuses on the GUI launcher (`kerminal [path]`, `--cwd`, `-e <cmd>`) and `kerminal ctl` (over local IPC). Full headless CLI subcommands (`ssh`, `sftp`, `tunnel`, `cmd`, `sync`) and direct terminal stdout/stderr output are supported on **Linux and macOS**.
- MacOS version is **not signed/notarized yet** due to Apple Developer Program restrictions (it takes **99 USD/year!**) So please build from source if you want to use on MacOS or run unsigned app with `xattr -rd com.apple.quarantine /path/to/Kerminal.app` after first launch.

## 📝 License

This project is licensed under the [GPL-3.0 License](https://www.gnu.org/licenses/gpl-3.0.html) - see the [LICENSE](LICENSE) file for details.

## 👤 Author

**Bùi Thanh Xuân (klpod221)**

- Website: [klpod221.com](https://klpod221.com)
- GitHub: [@klpod221](https://github.com/klpod221)
- Email: [klpod221@gmail.com](mailto:klpod221@gmail.com)

## 🙏 Acknowledgments

- **GPUI** - For the GPU-accelerated Rust UI framework
- **Alacritty** - For `alacritty_terminal` emulation core
- **russh** - For the robust SSH implementation in Rust
- **Lucide** - For the beautiful icon set

## 📮 Support

If you encounter any issues or have questions:

1. Check existing [Issues](https://github.com/klpod221/kerminal/issues)
2. Create a new issue with detailed information
3. Contact via email: klpod221@gmail.com


## 👥 Contributors

Thanks to all the amazing people who have contributed to this project! 🎉

<!-- readme: collaborators,contributors -start -->
<table>
	<tbody>
		<tr>
            <td align="center">
                <a href="https://github.com/klpod221">
                    <img src="https://avatars.githubusercontent.com/u/62713126?v=4" width="100;" alt="klpod221"/>
                    <br />
                    <sub><b>Bùi Thanh Xuân</b></sub>
                </a>
            </td>
            <td align="center">
                <a href="https://github.com/vthuan1889">
                    <img src="https://avatars.githubusercontent.com/u/84111292?v=4" width="100;" alt="vthuan1889"/>
                    <br />
                    <sub><b>Thuan Vo</b></sub>
                </a>
            </td>
            <td align="center">
                <a href="https://github.com/vetash">
                    <img src="https://avatars.githubusercontent.com/u/8321589?v=4" width="100;" alt="vetash"/>
                    <br />
                    <sub><b>Vitaly Barakov</b></sub>
                </a>
            </td>
		</tr>
	<tbody>
</table>
<!-- readme: collaborators,contributors -end -->

## ⭐ Star History

<a href="https://www.star-history.com/?repos=klpod221%2Fkerminal&type=date&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=klpod221/kerminal&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=klpod221/kerminal&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=klpod221/kerminal&type=date&legend=top-left" />
 </picture>
</a>

---

<div align="center">
    <p>Made with ❤️ by klpod221</p>
    <p>⭐ Star this repository if you find it helpful!</p>
</div>
