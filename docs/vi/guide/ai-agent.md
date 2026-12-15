# AI Agent, Direct IPC & MCP

Kerminal tích hợp sẵn **AI Agent Sidecar**, **Direct Local IPC CLI (`kerminal ctl`)** và **MCP Server (`kerminal-mcp`)** giúp các AI assistant quan sát và điều khiển trực tiếp terminal, phiên SSH, SFTP và tunnel của bạn.

## AI Agent Sidecar tích hợp

Mở sidecar có thể kéo chỉnh độ rộng từ biểu tượng **Bot** trên TopBar:

- **CLI hỗ trợ**: **Antigravity CLI (`agy`)**, **Claude Code (`claude`)**, **Codex CLI (`codex`)**, hoặc bất kỳ **Custom** CLI nào.
- **Cài đặt 1 chạm**: Nếu CLI chưa có trong `PATH`, Kerminal hiển thị lệnh cài chính thức kèm nút **Copy** và **Install in Terminal**, đồng thời tự động nhận diện ngay khi cài xong.
- **Gắn Tab & Send Context**: Sidecar tự gắn với tab terminal đang active (`$KERMINAL_BOUND_TERMINAL_ID`) mà không làm mất focus. Nhấp trái **Send Context** để gửi ngữ cảnh thông minh (Selection → Last Command Output → Screen Snapshot) hoặc nhấp phải để chọn chế độ cụ thể.
- **Lịch sử Session**: Lọc theo **Current Tab** hoặc **All**, đổi tên, xóa hoặc nhấp để resume phiên gần đây.

## MCP Server & Auto-Inject

Bật Streamable HTTP MCP Server trong **Settings → MCP Server** (`127.0.0.1` kèm Bearer token) hoặc dùng `kerminal-mcp --stdio` từ các IDE ngoài (Cursor, Claude Desktop, Antigravity IDE).

- **Auto-Inject into AI Agent Sidecar** *(mặc định bật)*: Khi MCP Server đang chạy và tùy chọn này được bật, Kerminal tự động gắn MCP Server vào `Antigravity`, `Claude` và `Codex` lúc khởi chạy sidecar để agent tự nhận diện đầy đủ tool.
- **Management Tools (CRUD & Sync)**: Tùy chọn trong MCP Settings để cho phép MCP client tạo/sửa/xóa SSH profile, tunnel, saved command và kích hoạt sync.

## Direct Local IPC (`kerminal ctl`)

Kerminal luôn mở một IPC server nội bộ theo user (`$TMPDIR/kerminal-<user>/kerminal.sock` quyền `0700`/`0600` trên Unix; loopback `127.0.0.1` có nonce xác thực trên Windows), cung cấp đủ 33 tool qua `kerminal ctl` với output plain-text sạch để pipe qua `grep`, `tail`, `awk`.

- **Terminals**: `tabs`, `snapshot`, `send`, `create`, `resize`, `close`, `profiles`
- **SSH & Quản trị**: `ssh-list`, `ssh-groups`, `ssh-keys`, `ssh-exec`, `ssh-upsert`, `ssh-delete`, `ssh-group-upsert`
- **SFTP**: `sftp <ls|stat|read|write|mkdir|mv|rm|transfer>`
- **Tunnels, Saved Commands & Sync**: `tunnel <list|start|stop|create|delete>`, `saved-cmd <list|upsert|delete>`, `history`, `sync <status|trigger>`
- **Raw call & help**: `call <tool_name> [json_args]`, `help`

## Agent Skill & System Prompt (`v1.0.0`)

Khi provider đang ở trạng thái **Ready**, bấm **Inject Skill** (hoặc **Update Skill** / nút **Re-inject** cạnh badge) trên Agent panel để ghi file `kerminal-ctl/SKILL.md` theo phiên bản:

- **Antigravity CLI**: `~/.gemini/config/skills/kerminal-ctl/SKILL.md`
- **Claude Code**: `~/.claude/skills/kerminal-ctl/SKILL.md`
- **Codex CLI**: `~/.agents/skills/kerminal-ctl/SKILL.md`
- **Custom**: Bấm **Skill / Prompt** để mở modal xem và copy định dạng phù hợp.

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
