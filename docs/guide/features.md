# Features

Kerminal comes packed with features designed to enhance your terminal experience and streamline SSH management.

## 💻 Terminal Emulator

### Multiple Tabs & Split Panes
- Open multiple terminal sessions in tabs
- Split your workspace horizontally or vertically
- Drag and drop tabs to reorganize
- Zoom a single pane to fill the workspace (`Ctrl+Shift+Z`)
- Color-code tabs (e.g. red for prod, green for dev) from the tab right-click menu
- Native shell integration (bash, zsh, fish, PowerShell, etc.)

### Multi-Window (Zero-Disconnect Detach)
- Right-click a tab → **Detach to New Window**, or drag a tab onto the TopBar
- The PTY/SSH session keeps running — nothing is reconnected
- Click **Re-attach** in the detached window to move the tab back

### Hardware-Accelerated Canvas 2D Rendering
- Hardware-accelerated terminal rendering via Canvas 2D
- Smooth scrolling and high-efficiency rendering without compositor stalls
- Unicode 11 support with proper emoji rendering
- Customizable fonts and colors

### Productivity Features
- Full-text search within terminal output
- Clickable links detection
- Clipboard integration (copy/paste) with a Safe Multiline Paste preview
- Keyboard shortcuts for all common actions
- Right-click context menu with Copy, Paste, Quick Select, Vi Copy Mode, Copy Last Output, Keyword Highlighting, Recording, and Export Scrollback

### Vi Copy Mode
- Press `Ctrl+Shift+X` to move the cursor with `hjkl`, `w`/`b`, `0`/`$`, `g`/`G`
- `v` for character selection, `V` for line selection, `y` or `Enter` to yank, `Esc` to leave

### Quick Select
- Press `Ctrl+Shift+Space` to label visible URLs, paths, IPv4 addresses, UUIDs, and git hashes with `A`–`Z` hints
- Press the hint letter (or click it) to copy the match; `Esc` cancels

### Shell Integration (OSC 133)
- Jump between prompts with `Ctrl+Shift+Up` / `Ctrl+Shift+Down`
- Copy the output of the last command with `Ctrl+Shift+L`
- Browse recent commands, exit codes, and copy any command's output from **Terminal Tools → Commands**

### Keyword Highlighting
- Highlights severity keywords (`ERROR`, `WARN`, success) in terminal output
- Toggle with `Ctrl+Shift+H` or from the right-click menu

### Session Recording & Export
- Right-click a terminal → **Record Terminal (.cast)** (Asciicast v2, play with `asciinema play`) or **Record Plain Text (.log)**
- Toggle recording with `Ctrl+Shift+R`; the tab shows a red recording indicator
- **Export Scrollback (.log)** saves the whole buffer on demand
- Manage files in the **Terminal Tools** drawer (TopBar video icon → Recordings)

### Modern Keyboard Support
- Kitty Keyboard Protocol (CSI u) for TUIs such as Neovim, Helix, tmux, and fish

### Inline Images (Sixel, Kitty Graphics, iTerm2)
- Display inline images directly in the terminal
- Supported by tools like `img2sixel`, `lsix`, `viu`, `kitten icat`, `imgcat`, and more
- Sixel, Kitty Graphics, and iTerm2 protocols
- Perfect for visualizing charts, diagrams, and image previews

## 📡 SSH Management & Tunneling

### Profile Organization
- Group connections by project, environment, or team
- Color-code profiles for quick identification
- Add descriptions and notes to each profile
- Import/export profiles for backup or sharing

### Authentication Methods
- Password authentication
- SSH key authentication (RSA, Ed25519, ECDSA)
- Certificate-based authentication
- Agent forwarding support (coming soon)
- PKCS11 and Kerberos support (coming soon)

### SSH Key Manager
- Generate new SSH keys
- Import existing keys
- Export keys for backup
- Test connections before saving

### Proxy Support
- HTTP proxy
- SOCKS4 proxy
- SOCKS5 proxy
- Automatic proxy detection

### Jump Host Chain
- Connect through multiple bastion hosts
- Automatic authentication at each hop
- Visual chain representation
- Save complex multi-hop configurations

### Connection Resilience & Host Key Safety
- Dropped SSH sessions reconnect automatically (exponential backoff, up to 3 attempts)
- `known_hosts` is written atomically with locking, rejects symlinks, and honors `@revoked` entries
- Unknown or changed host keys prompt for trust before connecting (SSH and SFTP)

### Port Forwarding
- **Local Forwarding**: Access remote services locally
- **Remote Forwarding**: Expose local services remotely
- **Dynamic SOCKS**: Create a SOCKS proxy through SSH
- Auto-start forwarding on connection
- Real-time status monitoring

## 💾 Saved Commands & SFTP

### Dual-Pane SFTP
- Each pane independently connects to **Local** or any SSH host
- Supports `Local↔Local`, `Local↔Remote`, and `Remote↔Remote` transfers
- Built-in code editor with revision conflict checks and an unsaved-changes warning
- OS notification when a transfer completes

### Command Library
- Save frequently used commands
- Organize with groups and categories
- Track usage statistics
- Mark favorites for quick access
- Variable substitution (e.g., `${username}`, `${hostname}`)

## 🔄 Multi-Device Sync & Security

### Cloud Synchronization
- Sync profiles across devices
- Support for MySQL, PostgreSQL, and MongoDB
- AES-256-GCM encryption for all synced data
- Conflict resolution strategies
- Device management with revocation

### Auto-Sync
- Automatic background synchronization
- Sync on startup option
- Manual sync trigger
- Sync status indicators

## 🔒 Security

### Master Password
- Encrypt all sensitive data with a master password
- Never stored - only verification hash is kept
- Required on startup (configurable)

### Device-Specific Encryption
- Each device has unique encryption keys
- Data cannot be accessed from other devices
- Secure key derivation with Argon2

### Platform Keychain Integration
- Store master password in system keychain
- Auto-unlock on login (optional)
- Secure credential storage

### Session Security
- Automatic session locking after inactivity
- Configurable lock timeout
- Require password to unlock

### SSH Key Protection
- Private keys never leave device unencrypted
- Encrypted storage at rest
- Passphrase protection support

## 🎨 User Interface

### Light, Dark & System Appearance
- Choose **Dark**, **Light**, or **System** in Settings → Themes
- Consistent design language across all modals, drawers, and views

### Customization
- 28 built-in terminal themes plus `.itermcolors` import (Settings → Themes → Import)
- Font selection and sizing, UI scaling
- Customizable keyboard shortcuts

### Desktop Integration
- Single-instance activation (set `KERMINAL_ALLOW_MULTI_INSTANCE=1` to allow multiple)
- Confirmation before closing busy tabs
- Structured rotating log files for troubleshooting

### Status Indicators
- Real-time connection status
- Broadcast input indicator
- Port forwarding status

### Keyboard Shortcuts
- Comprehensive keyboard navigation
- Customizable shortcuts
- Quick command palette

## 🤖 AI Agent, Direct IPC & MCP

### Built-in AI Agent Sidecar
- Open the resizable sidecar from the TopBar bot icon to run **Antigravity CLI (`agy`)**, **Claude Code (`claude`)**, **Codex CLI (`codex`)**, or any **Custom** CLI alongside your terminal
- Automatically binds to your active terminal tab and exports `KERMINAL_IPC_SOCKET` and `KERMINAL_BOUND_TERMINAL_ID`
- **Send Context**: Left-click for Smart context (Selection → Last Command Output → Screen Snapshot), or right-click to choose a specific mode
- **Session History**: Filter by Current Tab or All, rename, delete, or click to resume recent sessions

### Direct Local IPC (`kerminal ctl`)
- Kerminal runs a lightweight local IPC server (`$TMPDIR/kerminal-<user>/kerminal.sock` with `0700`/`0600` permissions on Unix; authenticated `127.0.0.1` loopback on Windows)
- Both the AI Agent sidecar and external scripts can control Kerminal directly and pipe clean plain-text output through standard Unix tools (`grep`, `tail`, `awk`):
  - `kerminal ctl tabs` / `snapshot` / `send --enter <cmd>` / `create` / `resize` / `close` / `profiles`
  - `kerminal ctl ssh-list` / `ssh-groups` / `ssh-keys` / `ssh-exec` / `ssh-upsert` / `ssh-delete` / `ssh-group-upsert`
  - `kerminal ctl sftp <ls|stat|read|write|mkdir|mv|rm|transfer> ...`
  - `kerminal ctl tunnel <list|start|stop|create|delete> ...`
  - `kerminal ctl saved-cmd <list|upsert|delete> ...` & `sync <status|trigger> ...`
  - `kerminal ctl help` for the full command reference
- Use the **Inject Skill** / **Update Skill** button on the AI Agent panel to install or upgrade the versioned `kerminal-ctl` skill (or copy `SKILL.md` / System Prompt for custom CLIs)

### External MCP Server (`kerminal-mcp`)
- Enable in **Settings → MCP Server** to expose live PTY, SSH, SFTP, and Tunnel tools to external clients (Cursor, Claude Desktop, Antigravity IDE) over local Streamable HTTP (`127.0.0.1` with Bearer auth) or headless `kerminal-mcp --stdio`
- Automatically strips ANSI sequences, redacts secrets, isolates internal Agent Sidecar PTYs, and gates destructive CRUD/sync management tools behind a dedicated toggle

## ⌨️ Command-Line Launcher & Headless CLI (`kerminal-cli`)

- **GUI Launcher (Linux, macOS, Windows)**: Launch Kerminal from any shell via `kerminal [path]`, `--cwd <dir>`, `-e <cmd>` / `-- <cmd>`, `--title`, and `--new-window`; forwards to the existing window over IPC when already running
- **Headless CLI (Linux & macOS)**: Run `kerminal ssh`, `kerminal sftp`, `kerminal tunnel`, `kerminal cmd`, and `kerminal sync` directly in your terminal without launching the GUI, using OS keychain auto-unlock or interactive TTY password unlock *(Windows focuses on the GUI launcher and `kerminal ctl`)*
