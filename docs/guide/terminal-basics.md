# Terminal Basics

Learn the fundamentals of working with Kerminal's terminal emulator.

## Quick Start

1. **Launch Kerminal** - Opens with a terminal workspace ready to use
2. **Take the Tour** - Press `Ctrl+Shift+/` for an interactive feature tour
3. **Command Palette** - Press `Ctrl+Shift+P` to discover all commands

::: tip macOS Users
Replace `Ctrl` with `Cmd (⌘)` for all shortcuts.
:::

## Working with Tabs

### Creating Tabs

| Action | How |
|--------|-----|
| New local terminal | `Ctrl+T` or click `+` button |
| SSH connection | Double-click a profile in SSH drawer |
| Duplicate tab | Right-click tab → Duplicate |

### Managing Tabs

- **Switch**: Click or `Ctrl+1` through `Ctrl+9`
- **Reorder**: Drag and drop
- **Close**: `Ctrl+W` or click `×`
- **Close others**: Right-click → Close Other Tabs

### Tab Context Menu

Right-click any tab for:
- Duplicate / Include in Broadcast
- Start / Stop Recording
- **Detach to New Window** (keeps the session alive; use **Re-attach** to bring it back, or drag a tab onto the TopBar)
- Move to New Panel / Close Others / Close to Right
- Color tab (Red, Amber, Green, Blue, Purple, Cyan) / Clear Tab Color

## Split Panels

### Creating Splits

| Shortcut | Result |
|----------|--------|
| `Ctrl+K` | Split vertically (side by side) |
| `Ctrl+L` | Split horizontally (stacked) |

### Navigation & Resizing

- **Focus panels**: `Ctrl+←` / `Ctrl+→` or click directly
- **Resize**: Drag the divider between panels
- **Reset size**: Double-click the divider
- **Close**: Type `exit` or right-click tab → Close

## Terminal Right-Click Menu

Right-click inside a terminal (hold `Shift` if the running app captures the mouse) for:

| Item | Shortcut |
|------|----------|
| Copy / Paste | `Ctrl+Shift+C` / `Ctrl+Shift+V` |
| Quick Select | `Ctrl+Shift+Space` |
| Vi Copy Mode | `Ctrl+Shift+X` |
| Copy Last Output | `Ctrl+Shift+L` |
| Keyword Highlighting | `Ctrl+Shift+H` |
| Record Terminal (.cast) / Record Plain Text (.log) / Stop Recording | `Ctrl+Shift+R` |
| Export Scrollback (.log) | — |
| Terminal Tools... | — |

### Recordings & Terminal Tools

Open **Terminal Tools** from the TopBar video icon or the right-click menu. **Recordings** lists active recordings (with Stop/Focus) and saved `.cast` / `.log` files (copy the `asciinema play` command, open, or delete with confirmation). **Commands** lists recent shell-integration (OSC 133) commands with exit codes and a Copy button for their output.

::: tip Shell integration
Prompt jumping (`Ctrl+Shift+Up` / `Ctrl+Shift+Down`), Copy Last Output, and the Commands tab need a shell that emits OSC 133 markers.
:::

### Pane Zoom

Press `Ctrl+Shift+Z` (or use the zoom button on the tab bar) to maximize the active pane; press it again to restore the layout.

## Search & Find

### Find in Terminal

1. Press `Ctrl+Shift+F` or `F3`
2. Type your search term
3. `Enter` = find next, `Shift+Enter` = find previous
4. `Escape` to close

**Options**: Case sensitive, Regex, Whole word

### Command History

1. Press `Ctrl+H`
2. Type to filter history
3. Select and press `Enter` to execute

## Tips & Best Practices

### Productivity

- **Command Palette** (`Ctrl+Shift+P`) - Quick access to everything
- **Learn shortcuts** - See [Keyboard Shortcuts](/guide/keyboard-shortcuts)
- **Color-code tabs** - Red for prod, green for dev
- **Rename tabs** - Right-click → Rename for clarity

### Layout Tips

- `Ctrl+K` × 3 = three-column layout
- `Ctrl+L` × 2 = three-row layout
- Combine for complex grid layouts

