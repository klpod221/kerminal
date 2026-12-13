# SFTP File Browser

Transfer files securely with Kerminal's built-in SFTP file browser.

## Opening SFTP

1. Press `Ctrl+Shift+F` or click the folder icon in the TopBar
2. Pick an endpoint for each pane: **Local** or any SSH host (search by name in the pane header)

::: tip
If an SSH host is not trusted yet, Kerminal shows the host key prompt first and retries the SFTP connection automatically once you accept.
:::

## Dual-Pane Workspace

The two panes are fully independent, so you can transfer between any combination:

| Left pane | Right pane | Use case |
|-----------|------------|----------|
| Local | Remote | Upload / download |
| Remote | Remote | Copy between two servers |
| Local | Local | Plain local file management |

Transfers between two remote hosts are streamed through your machine; completion triggers an OS notification.

## Interface Overview

Each pane provides a familiar interface:
- **Endpoint selector** - Switch the pane between Local and SSH hosts
- **Path bar** - Current directory with editable path
- **File list** - Files and folders with details
- **Toolbar** - Navigation, upload, and view options

## File Operations

| Action | How |
|--------|-----|
| Navigate | Click folder or edit path bar |
| Go back | `←` button or `Backspace` |
| Go up | Click parent folder in path |
| Refresh | Click refresh button |
| Upload | Drag & drop or click Upload |
| Download | Right-click → Download |
| New folder | Right-click → New Folder |
| Rename | Right-click → Rename |
| Delete | Right-click → Delete |

## Path Bar

- **Edit**: Click the path bar to type manually
- **Navigate**: Type path and press `Enter`
- **Autocomplete**: Use `Tab` for suggestions
- **Cancel**: Press `Escape`

## Keyboard Navigation

| Key | Action |
|-----|--------|
| `↑` / `↓` | Navigate files |
| `Enter` | Open folder / Preview file |
| `Backspace` | Go to parent folder |
| `Ctrl+F` | Search in directory |
| `Delete` | Delete selected |
| `F2` | Rename selected |
| `Ctrl+Shift+N` | New folder |

## Drag and Drop

### Upload
- Drag files from your computer into the browser
- Progress indicator shows upload status
- Multiple files supported

### Download
- Drag files from browser to your desktop
- Or right-click → Download

## File Preview

Double-click files to preview:
- **Text files** - Syntax-highlighted view
- **Images** - Preview with zoom controls
- **Others** - Download prompt

## Transfer Queue

When transferring multiple files:
- View progress in the transfer queue
- Cancel individual transfers
- Resume interrupted transfers

## Best Practices

1. **Use drag and drop** for quick uploads
2. **Keyboard navigation** for power users
3. **Preview before download** for text files
4. **Create folders** to organize remote files

