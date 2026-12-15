# Command-Line Interface (CLI)

Kerminal ships a unified `kerminal` binary (powered by `kerminal-cli`) that lets you launch GUI tabs from any shell, control a running GUI instance, and operate on your encrypted vault headlessly.

## GUI Launcher (Linux, macOS, Windows)

Open Kerminal directly at a directory or run a command inside a new tab:

```bash
kerminal .                          # Open current directory in Kerminal
kerminal /path/to/project           # Open a specific directory
kerminal --cwd ~/app -e nvim        # Open ~/app and run nvim
kerminal --title "Logs" -- tail -f /var/log/syslog
kerminal --new-window .             # Force a new desktop window
```

If Kerminal is already running, `kerminal` forwards the request over local IPC to focus the existing window and open a new tab (unless `--new-window` is passed).

## Headless CLI (Linux & macOS)

Run SSH, SFTP, tunnels, saved commands, and sync directly in your current terminal without opening the GUI. Kerminal automatically unlocks your vault via the OS keychain (or prompts for your master password on a TTY if needed):

```bash
# SSH
kerminal ssh list [--json]
kerminal ssh prod                   # Interactive raw-TTY SSH session
kerminal ssh prod -- uname -a       # Execute a remote command

# SFTP
kerminal sftp ls prod /var/log [--json]
kerminal sftp cat prod /etc/hosts
kerminal sftp get prod /var/log/app.log ./app.log
kerminal sftp put prod ./build.tar.gz /tmp/build.tar.gz

# Tunnels (runs in foreground until Ctrl+C)
kerminal tunnel list [--json]
kerminal tunnel start db-tunnel

# Saved Commands & Sync
kerminal cmd list [--json]
kerminal cmd run deploy
kerminal sync status [--json]
kerminal sync run [db_id] --direction pull
```

## Live GUI Control (`kerminal ctl`)

Control an already-running Kerminal GUI instance over local IPC:

```bash
kerminal ctl help
kerminal ctl tabs --json
kerminal ctl snapshot --bytes 4096
kerminal ctl send --enter "git status"
```

## Platform Support Note (Windows)

::: warning Windows CLI Limitation
To keep Kerminal as a single clean desktop binary (`windows_subsystem = "windows"`) without maintaining a separate console shim, **Windows** supports the GUI launcher (`kerminal [path]`, `--cwd`, `-e <cmd>`, `--new-window`) and `kerminal ctl`, while headless CLI subcommands (`ssh`, `sftp`, `tunnel`, `cmd`, `sync`) and direct terminal stdout/stderr output are supported on **Linux and macOS**.
:::
