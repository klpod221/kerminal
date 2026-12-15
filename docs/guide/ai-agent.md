# AI Agent, Direct IPC & MCP

Kerminal includes a built-in **AI Agent Sidecar**, a **Direct Local IPC CLI (`kerminal ctl`)**, and a **Model Context Protocol (`kerminal-mcp`)** server so AI assistants can safely inspect and control your local terminals, SSH sessions, SFTP transfers, and tunnels.

## Built-in AI Agent Sidecar

Open the resizable sidecar from the **Bot** icon in the TopBar:

- **Supported CLIs**: **Antigravity CLI (`agy`)**, **Claude Code (`claude`)**, **Codex CLI (`codex`)**, or any **Custom** CLI command.
- **One-Click Install**: If a built-in CLI is missing from `PATH`, Kerminal shows its official install command with **Copy** and **Install in Terminal** buttons, and automatically detects the binary once installation finishes.
- **Bound Terminal & Send Context**: The sidecar binds to your active terminal tab (`$KERMINAL_BOUND_TERMINAL_ID`) without stealing tab focus. Left-click **Send Context** for Smart mode (Selection → Last Command Output → Screen Snapshot) or right-click to pick a specific mode.
- **Session History**: Filter by **Current Tab** or **All**, rename, delete, or click to resume recent sessions.

## MCP Server & Auto-Inject

Enable the local Streamable HTTP MCP server in **Settings → MCP Server** (`127.0.0.1` with Bearer token auth) or use headless `kerminal-mcp --stdio` from external IDEs (Cursor, Claude Desktop, Antigravity IDE).

- **Auto-Inject into AI Agent Sidecar** *(enabled by default)*: When the MCP server is running and this toggle is on, Kerminal automatically wires the MCP server into `Antigravity`, `Claude`, and `Codex` when launching the sidecar so the agent can discover all tools natively.
- **Management Tools (CRUD & Sync)**: Optional toggle in MCP Settings to allow external MCP clients to create/edit/delete SSH profiles, tunnels, saved commands, and trigger sync.

## Direct Local IPC (`kerminal ctl`)

Kerminal always runs a lightweight per-user IPC server (`$TMPDIR/kerminal-<user>/kerminal.sock` with `0700`/`0600` permissions on Unix; authenticated `127.0.0.1` loopback on Windows) exposing all 33 tools via `kerminal ctl` with clean plain-text output for Unix piping (`grep`, `tail`, `awk`).

- **Terminals**: `tabs`, `snapshot`, `send`, `create`, `resize`, `close`, `profiles`
- **SSH & Management**: `ssh-list`, `ssh-groups`, `ssh-keys`, `ssh-exec`, `ssh-upsert`, `ssh-delete`, `ssh-group-upsert`
- **SFTP**: `sftp <ls|stat|read|write|mkdir|mv|rm|transfer>`
- **Tunnels, Saved Commands & Sync**: `tunnel <list|start|stop|create|delete>`, `saved-cmd <list|upsert|delete>`, `history`, `sync <status|trigger>`
- **Raw call & help**: `call <tool_name> [json_args]`, `help`

## Agent Skill & System Prompt (`v1.0.0`)

When a built-in provider is **Ready**, click **Inject Skill** (or **Update Skill** / the **Re-inject** icon) in the Agent panel to write the versioned `kerminal-ctl/SKILL.md` file:

- **Antigravity CLI**: `~/.gemini/config/skills/kerminal-ctl/SKILL.md`
- **Claude Code**: `~/.claude/skills/kerminal-ctl/SKILL.md`
- **Codex CLI**: `~/.agents/skills/kerminal-ctl/SKILL.md`
- **Custom**: Click **Skill / Prompt** to open the modal and copy either format.

### `SKILL.md` (`v1.0.0`)

```markdown
---
name: kerminal-ctl
description: Inspect and control open Kerminal terminal tabs, SSH sessions, SFTP files, and tunnels via `kerminal ctl` when `$KERMINAL_IPC_SOCKET` is set.
---
<!-- kerminal-skill-version: 1.0.0 -->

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
```

### System Prompt (`v1.0.0`)

```markdown
# Kerminal Direct IPC Prompt (v1.0.0)

When `$KERMINAL_IPC_SOCKET` is set, you are running inside Kerminal's AI Agent Sidecar and bound to terminal `$KERMINAL_BOUND_TERMINAL_TITLE` (id: `$KERMINAL_BOUND_TERMINAL_ID`).

Use the `kerminal ctl` CLI via your shell tool to interact with open Kerminal tabs, SSH sessions, SFTP, and tunnels instead of running remote/tab commands locally:
- `kerminal ctl tabs` / `snapshot` / `send --enter` / `create` / `resize` / `close` / `profiles`
- `kerminal ctl ssh-list` / `ssh-groups` / `ssh-keys` / `ssh-exec` / `ssh-upsert` / `ssh-delete`
- `kerminal ctl sftp <ls|stat|read|write|mkdir|mv|rm|transfer> ...` — manage & transfer remote files
- `kerminal ctl tunnel <list|start|stop|create|delete> ...` — manage SSH tunnels
- `kerminal ctl saved-cmd <list|upsert|delete> ...` & `sync <status|trigger> ...`
- `kerminal ctl help` — full command reference
```
