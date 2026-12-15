# Giao diện Dòng lệnh (CLI)

Kerminal tích hợp sẵn trong một file binary `kerminal` duy nhất (qua crate `kerminal-cli`), cho phép mở tab GUI từ bất kỳ shell nào, điều khiển cửa sổ đang chạy, và thao tác trực tiếp trên vault mã hóa ở chế độ headless.

## Trình khởi chạy GUI (Linux, macOS, Windows)

Mở Kerminal tại một thư mục hoặc chạy lệnh ngay trong tab mới:

```bash
kerminal .                          # Mở thư mục hiện tại trong Kerminal
kerminal /path/to/project           # Mở một thư mục cụ thể
kerminal --cwd ~/app -e nvim        # Mở ~/app và chạy nvim
kerminal --title "Logs" -- tail -f /var/log/syslog
kerminal --new-window .             # Mở một cửa sổ mới
```

Nếu Kerminal đang chạy sẵn, `kerminal` sẽ tự động chuyển tiếp yêu cầu qua IPC để focus cửa sổ hiện tại và mở thêm tab mới (trừ khi bạn truyền `--new-window`).

## Headless CLI (Linux & macOS)

Chạy SSH, SFTP, tunnel, lệnh đã lưu và đồng bộ ngay trong terminal hiện tại mà không cần bật giao diện GUI. Kerminal sẽ tự mở khóa vault qua OS keychain (hoặc hỏi master password trên TTY nếu cần):

```bash
# SSH
kerminal ssh list [--json]
kerminal ssh prod                   # Mở phiên SSH tương tác (raw TTY)
kerminal ssh prod -- uname -a       # Chạy nhanh một lệnh từ xa

# SFTP
kerminal sftp ls prod /var/log [--json]
kerminal sftp cat prod /etc/hosts
kerminal sftp get prod /var/log/app.log ./app.log
kerminal sftp put prod ./build.tar.gz /tmp/build.tar.gz

# Tunnels (chạy foreground, nhấn Ctrl+C để dừng)
kerminal tunnel list [--json]
kerminal tunnel start db-tunnel

# Lệnh đã lưu & Đồng bộ
kerminal cmd list [--json]
kerminal cmd run deploy
kerminal sync status [--json]
kerminal sync run [db_id] --direction pull
```

## Điều khiển GUI đang chạy (`kerminal ctl`)

Điều khiển trực tiếp một phiên Kerminal GUI đang mở qua IPC nội bộ:

```bash
kerminal ctl help
kerminal ctl tabs --json
kerminal ctl snapshot --bytes 4096
kerminal ctl send --enter "git status"
```

## Ghi chú hỗ trợ nền tảng (Windows)

::: warning Giới hạn CLI trên Windows
Để giữ Kerminal là một binary desktop gọn nhẹ duy nhất (`windows_subsystem = "windows"`) mà không cần duy trì console shim phụ, **Windows** hỗ trợ GUI launcher (`kerminal [path]`, `--cwd`, `-e <cmd>`, `--new-window`) và `kerminal ctl`. Toàn bộ nhóm lệnh headless CLI (`ssh`, `sftp`, `tunnel`, `cmd`, `sync`) và output trực tiếp ra terminal được hỗ trợ trên **Linux và macOS**.
:::
