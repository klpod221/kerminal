# Tính năng

Kerminal được trang bị đầy đủ các tính năng được thiết kế để nâng cao trải nghiệm terminal và đơn giản hóa quản lý SSH.

## 💻 Terminal Emulator

### Nhiều Tab & Chia màn hình
- Mở nhiều phiên terminal trong các tab
- Chia không gian làm việc theo chiều ngang hoặc dọc
- Kéo thả tab để sắp xếp lại
- Phóng to một pane để chiếm toàn bộ không gian làm việc (`Ctrl+Shift+Z`)
- Gán màu cho tab (ví dụ: đỏ cho prod, xanh lá cho dev) từ menu chuột phải của tab
- Tích hợp shell gốc (bash, zsh, fish, PowerShell, v.v.)

### Multi-Window (Detach không ngắt kết nối)
- Nhấp chuột phải tab → **Detach to New Window**, hoặc kéo tab lên TopBar
- Phiên PTY/SSH vẫn tiếp tục chạy — không cần kết nối lại
- Nhấp **Re-attach** trong cửa sổ đã tách để đưa tab trở lại

### Render tăng tốc phần cứng Canvas 2D
- Render terminal tăng tốc phần cứng thông qua Canvas 2D
- Cuộn mượt mà và tiết kiệm tài nguyên, không bị giật lag compositor
- Hỗ trợ Unicode 11 với render emoji đúng
- Tùy chỉnh font và màu sắc

### Tính năng năng suất
- Tìm kiếm toàn văn trong output terminal
- Phát hiện liên kết có thể click
- Tích hợp clipboard (sao chép/dán) kèm preview Safe Multiline Paste
- Phím tắt cho tất cả hành động phổ biến
- Menu chuột phải với Copy, Paste, Quick Select, Vi Copy Mode, Copy Last Output, Keyword Highlighting, Recording và Export Scrollback

### Vi Copy Mode
- Nhấn `Ctrl+Shift+X` để di chuyển con trỏ bằng `hjkl`, `w`/`b`, `0`/`$`, `g`/`G`
- `v` để chọn theo ký tự, `V` để chọn theo dòng, `y` hoặc `Enter` để yank, `Esc` để thoát

### Quick Select
- Nhấn `Ctrl+Shift+Space` để gắn nhãn `A`–`Z` cho các URL, đường dẫn, địa chỉ IPv4, UUID và git hash đang hiển thị
- Nhấn phím nhãn (hoặc nhấp vào nhãn) để sao chép; `Esc` để hủy

### Shell Integration (OSC 133)
- Nhảy giữa các prompt bằng `Ctrl+Shift+Up` / `Ctrl+Shift+Down`
- Sao chép output của lệnh cuối cùng bằng `Ctrl+Shift+L`
- Xem các lệnh gần đây, exit code và sao chép output của bất kỳ lệnh nào từ **Terminal Tools → Commands**

### Keyword Highlighting
- Tô sáng các từ khóa mức độ nghiêm trọng (`ERROR`, `WARN`, success) trong output terminal
- Bật/tắt bằng `Ctrl+Shift+H` hoặc từ menu chuột phải

### Ghi Session & Export
- Nhấp chuột phải terminal → **Record Terminal (.cast)** (Asciicast v2, phát bằng `asciinema play`) hoặc **Record Plain Text (.log)**
- Bật/tắt ghi bằng `Ctrl+Shift+R`; tab hiển thị chỉ báo ghi màu đỏ
- **Export Scrollback (.log)** lưu toàn bộ buffer theo yêu cầu
- Quản lý file trong drawer **Terminal Tools** (biểu tượng video trên TopBar → Recordings)

### Hỗ trợ bàn phím hiện đại
- Kitty Keyboard Protocol (CSI u) cho các TUI như Neovim, Helix, tmux và fish

### Hình ảnh Inline (Sixel, Kitty Graphics, iTerm2)
- Hiển thị hình ảnh trực tiếp trong terminal
- Hỗ trợ các công cụ như `img2sixel`, `lsix`, `viu`, `kitten icat`, `imgcat`, v.v.
- Hỗ trợ các giao thức Sixel, Kitty Graphics và iTerm2
- Hoàn hảo để xem biểu đồ, sơ đồ và preview hình ảnh

## 📡 Quản lý SSH & Tunneling

### Tổ chức Profile
- Nhóm kết nối theo dự án, môi trường hoặc team
- Gán màu sắc cho profile để nhận dạng nhanh
- Thêm mô tả và ghi chú cho mỗi profile
- Import/export profile để backup hoặc chia sẻ

### Phương thức xác thực
- Xác thực bằng password
- Xác thực SSH key (RSA, Ed25519, ECDSA)
- Xác thực dựa trên certificate
- Hỗ trợ agent forwarding (sắp ra mắt)
- Hỗ trợ PKCS11 và Kerberos (sắp ra mắt)

### Quản lý SSH Key
- Tạo SSH key mới
- Import key hiện có
- Export key để backup
- Kiểm tra kết nối trước khi lưu

### Hỗ trợ Proxy
- HTTP proxy
- SOCKS4 proxy
- SOCKS5 proxy
- Phát hiện proxy tự động

### Jump Host Chain
- Kết nối qua nhiều bastion host
- Xác thực tự động tại mỗi hop
- Hiển thị chuỗi kết nối trực quan
- Lưu cấu hình multi-hop phức tạp

### Khả năng phục hồi kết nối & An toàn Host Key
- Phiên SSH bị ngắt sẽ tự động kết nối lại (exponential backoff, tối đa 3 lần thử)
- `known_hosts` được ghi nguyên tử có khóa file, từ chối symlink và tuân theo các mục `@revoked`
- Host key chưa biết hoặc đã thay đổi sẽ hỏi xác nhận tin cậy trước khi kết nối (SSH và SFTP)

### Port Forwarding
- **Local Forwarding**: Truy cập dịch vụ remote trên máy local
- **Remote Forwarding**: Expose dịch vụ local ra remote
- **Dynamic SOCKS**: Tạo SOCKS proxy qua SSH
- Tự động khởi động forwarding khi kết nối
- Theo dõi trạng thái thời gian thực

## 💾 Lệnh đã lưu & Ghi Session

### SFTP hai pane
- Mỗi pane kết nối độc lập tới **Local** hoặc bất kỳ SSH host nào
- Hỗ trợ truyền `Local↔Local`, `Local↔Remote` và `Remote↔Remote`
- Code editor tích hợp với kiểm tra xung đột revision và cảnh báo thay đổi chưa lưu
- Thông báo OS khi truyền file hoàn tất

### Thư viện lệnh
- Lưu các lệnh thường dùng
- Tổ chức theo nhóm và danh mục
- Theo dõi thống kê sử dụng
- Đánh dấu yêu thích để truy cập nhanh
- Thay thế biến (ví dụ: `${username}`, `${hostname}`)

### Ghi Session
- Ghi session terminal theo định dạng asciicast v2
- Phát lại với điều khiển (play, pause, tốc độ)
- Export bản ghi để chia sẻ
- Tương thích với asciinema.org

## 🔄 Đồng bộ đa thiết bị & Bảo mật

### Đồng bộ Cloud
- Sync profile giữa các thiết bị
- Hỗ trợ MySQL, PostgreSQL và MongoDB
- Mã hóa AES-256-GCM cho tất cả dữ liệu sync
- Chiến lược giải quyết xung đột
- Quản lý thiết bị với thu hồi quyền

### Tự động Sync
- Đồng bộ hóa nền tự động
- Tùy chọn sync khi khởi động
- Kích hoạt sync thủ công
- Hiển thị trạng thái sync

## 🔒 Bảo mật

### Master Password
- Mã hóa tất cả dữ liệu nhạy cảm bằng master password
- Không bao giờ lưu trữ - chỉ giữ hash xác minh
- Yêu cầu khi khởi động (có thể cấu hình)

### Mã hóa riêng theo thiết bị
- Mỗi thiết bị có khóa mã hóa riêng
- Dữ liệu không thể truy cập từ thiết bị khác
- Dẫn xuất khóa an toàn với Argon2

### Tích hợp Keychain hệ thống
- Lưu master password trong keychain hệ thống
- Tự động mở khóa khi đăng nhập (tùy chọn)
- Lưu trữ thông tin xác thực an toàn

### Bảo mật Session
- Tự động khóa session sau khi không hoạt động
- Thời gian khóa có thể cấu hình
- Yêu cầu password để mở khóa

### Bảo vệ SSH Key
- Private key không bao giờ rời thiết bị không mã hóa
- Lưu trữ mã hóa khi nghỉ
- Hỗ trợ bảo vệ passphrase

## 🎨 Giao diện người dùng

### Giao diện Light, Dark & System
- Chọn **Dark**, **Light** hoặc **System** trong Settings → Themes
- Ngôn ngữ thiết kế nhất quán trên mọi modal, drawer và view

### Tùy chỉnh
- 28 theme terminal tích hợp cùng import `.itermcolors` (Settings → Themes → Import)
- Chọn font và kích thước, UI scaling
- Phím tắt có thể tùy chỉnh

### Tích hợp Desktop
- Kích hoạt single-instance (đặt `KERMINAL_ALLOW_MULTI_INSTANCE=1` để cho phép nhiều instance)
- Xác nhận trước khi đóng tab đang bận
- File log xoay vòng có cấu trúc để xử lý sự cố

### Hiển thị trạng thái
- Trạng thái kết nối thời gian thực
- Trạng thái sync
- Hiển thị đang ghi
- Trạng thái port forwarding

### Phím tắt
- Điều hướng bàn phím toàn diện
- Phím tắt có thể tùy chỉnh
- Command palette nhanh

## 🤖 AI Agent, Direct IPC & MCP

### AI Agent Sidecar tích hợp
- Mở sidecar có thể kéo chỉnh độ rộng từ biểu tượng bot trên TopBar để chạy **Antigravity CLI (`agy`)**, **Claude Code (`claude`)**, **Codex CLI (`codex`)**, hoặc bất kỳ **Custom** CLI nào ngay cạnh terminal
- Tự động gắn với tab terminal đang active và truyền sẵn `KERMINAL_IPC_SOCKET`, `KERMINAL_BOUND_TERMINAL_ID`
- **Send Context**: Nhấp trái để gửi ngữ cảnh thông minh (Selection → Last Command Output → Screen Snapshot), hoặc nhấp phải để chọn chế độ cụ thể
- **Lịch sử Session**: Lọc theo Current Tab hoặc All, đổi tên, xóa hoặc nhấp để resume phiên gần đây

### Direct Local IPC (`kerminal ctl`)
- Kerminal chạy một IPC server nội bộ gọn nhẹ (`$TMPDIR/kerminal-<user>/kerminal.sock` quyền `0700`/`0600` trên Unix; loopback `127.0.0.1` có nonce xác thực trên Windows)
- Cả AI Agent sidecar lẫn shell script bên ngoài đều có thể điều khiển Kerminal trực tiếp và pipe output plain-text qua `grep`, `tail`, `awk`:
  - `kerminal ctl tabs` / `snapshot` / `send --enter <cmd>` / `create` / `resize` / `close` / `profiles`
  - `kerminal ctl ssh-list` / `ssh-groups` / `ssh-keys` / `ssh-exec` / `ssh-upsert` / `ssh-delete` / `ssh-group-upsert`
  - `kerminal ctl sftp <ls|stat|read|write|mkdir|mv|rm|transfer> ...`
  - `kerminal ctl tunnel <list|start|stop|create|delete> ...`
  - `kerminal ctl saved-cmd <list|upsert|delete> ...` & `sync <status|trigger> ...`
  - Chạy `kerminal ctl help` để xem danh sách đầy đủ
- Dùng nút **Inject Skill** / **Update Skill** trên AI Agent panel để cài đặt hoặc nâng cấp skill `kerminal-ctl` theo phiên bản (hoặc mở modal copy `SKILL.md` / System Prompt cho Custom CLI)

### MCP Server cho IDE ngoài (`kerminal-mcp`)
- Bật trong **Settings → MCP Server** để cung cấp công cụ PTY, SSH, SFTP và Tunnel cho các client bên ngoài (Cursor, Claude Desktop, Antigravity IDE) qua Streamable HTTP nội bộ (`127.0.0.1` kèm Bearer auth) hoặc `kerminal-mcp --stdio`
- Tự động loại bỏ mã ANSI, che secret, cô lập PTY nội bộ của Agent Sidecar và tách riêng nhóm management tools (CRUD/Sync) bằng nút bật/tắt độc lập

## ⌨️ Trình khởi chạy & Headless CLI (`kerminal-cli`)

- **GUI Launcher (Linux, macOS, Windows)**: Mở Kerminal từ bất kỳ shell nào qua `kerminal [path]`, `--cwd <dir>`, `-e <cmd>` / `-- <cmd>`, `--title`, `--new-window`; tự động chuyển tiếp qua IPC vào cửa sổ đang mở nếu app đã chạy sẵn
- **Headless CLI (Linux & macOS)**: Chạy `kerminal ssh`, `kerminal sftp`, `kerminal tunnel`, `kerminal cmd`, và `kerminal sync` trực tiếp trong terminal không cần mở GUI, dùng chung vault `kerminal-core` với tự mở khóa qua OS keychain hoặc nhập mật khẩu trên TTY *(Windows tập trung vào GUI launcher và `kerminal ctl`)*
