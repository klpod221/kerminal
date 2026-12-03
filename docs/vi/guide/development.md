# Hướng dẫn Phát triển

Hướng dẫn thiết lập môi trường phát triển và đóng góp cho Kerminal.

## Yêu cầu hệ thống

### Công cụ bắt buộc

| Công cụ | Phiên bản | Mục đích |
|---------|-----------|----------|
| Rust | Stable mới nhất | Trình biên dịch & Cargo workspace |

### Thư viện hệ thống (Linux)

- **Debian / Ubuntu**:
  ```bash
  sudo apt install build-essential pkg-config libssl-dev libsqlite3-dev \
    libwayland-dev libxkbcommon-dev libvulkan-dev libfontconfig1-dev
  ```
- **Arch Linux**:
  ```bash
  sudo pacman -S base-devel openssl sqlite wayland libxkbcommon vulkan-icd-loader fontconfig
  ```

## Bắt đầu

```bash
git clone https://github.com/klpod221/kerminal.git
cd kerminal
```

### Chạy ở chế độ Development

```bash
cargo run
```

Kèm log debug:

```bash
RUST_LOG=debug cargo run
```

### Chạy kiểm thử

```bash
cargo test --workspace
```

### Build Production

```bash
cargo build --release
```

File binary sẽ được xuất ra tại `target/release/kerminal`.

## Cấu trúc Dự án

Kerminal là một Pure Rust Cargo Workspace nằm trong `crates/`:

```text
kerminal/
├── Cargo.toml                  # Workspace manifest & shared dependencies
├── crates/
│   ├── kerminal-core/          # Domain lõi: PTY, SSH/russh, SFTP, DB, Mã hóa, Sync, Updater
│   ├── kerminal-ui/            # UI kit GPUI tái sử dụng & 28 theme tích hợp
│   ├── kerminal-term/          # Terminal renderer & emulation (alacritty_terminal, Sixel, mouse, links)
│   └── kerminal-app/           # Binary desktop chính (AppShell, TopBar, Workspace, SFTP, Modals)
├── docs/                       # Trang tài liệu VitePress
├── flatpak/                    # Manifest đóng gói Flatpak
└── scripts/                    # Script phát hành & bump version
```

## Trang tài liệu

```bash
cd docs
npm install
npm run docs:dev
```
