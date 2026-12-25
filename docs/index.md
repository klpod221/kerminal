---
layout: home
title: Kerminal - Modern Terminal Emulator & SSH Manager
titleTemplate: false

hero:
  name: Kerminal
  text: Modern Terminal Emulator & SSH Manager
  tagline: A powerful, GPU-accelerated terminal emulator with advanced SSH management, dual-pane SFTP, multi-device sync, and enterprise-grade encryption built in Pure Rust with GPUI.
  image:
    src: /logo.png
    alt: Kerminal
  actions:
    - theme: brand
      text: Get Started
      link: /guide/getting-started
    - theme: alt
      text: View on GitHub
      link: https://github.com/klpod221/kerminal

features:
  - icon: 💻
    title: Terminal Emulator
    details: Multiple tabs, split panes, GPUI + alacritty_terminal GPU rendering, selective-tab Broadcast Input, Sixel support, and Command Palette.
  - icon: 📡
    title: SSH Management
    details: Profile organization, SSH key manager, proxy support, Jump Host Chains, and port forwarding (Local/Remote/Dynamic).
  - icon: 💾
    title: Saved Commands & SFTP
    details: Saved commands library with syntax highlighting, dual-pane SFTP browser, and built-in code editor.
  - icon: 🔄
    title: Multi-Device Sync
    details: Sync via MySQL/PostgreSQL/MongoDB with AES-256-GCM encryption. Conflict resolution and auto-sync.
  - icon: 🔒
    title: Security First
    details: Master password protection, Dangerous Command Guard, OS keychain integration, and session auto-lock.
  - icon: 🎨
    title: Modern Native UI
    details: 28 built-in themes, custom fonts, keyboard shortcuts, and a unified Settings modal.
---

## 📸 Screenshots

### Main Interface
![Main Interface](/screenshots/MainInterface.png)

### Dual-Pane SFTP
![Dual-Pane SFTP](/screenshots/SftpWorkspace.png)

### Demo
<video controls autoplay loop muted style="width: 100%; border-radius: 8px; margin-top: 16px;">
  <source src="/screencast/basic.webm" type="video/webm">
  Your browser does not support the video tag.
</video>

## 📥 Ready to Get Started?

Download Kerminal for your operating system.

### Quick Download

- **🐧 Linux**: [AppImage, deb, rpm](https://github.com/klpod221/kerminal/releases/latest)
- **🪟 Windows**: [exe, msi installer](https://github.com/klpod221/kerminal/releases/latest)
- **🍎 macOS**: [dmg (unsigned)](https://github.com/klpod221/kerminal/releases/latest)

::: warning macOS Users
App is unsigned. Run the following command after download:
```bash
xattr -rd com.apple.quarantine /path/to/Kerminal.app
```
[Learn more](https://github.com/klpod221/kerminal#-known-issues)
:::

### 🛠️ Alternative Installation
#### 📦 Flatpak (Linux)

Download the `.flatpak` file from the [Releases](https://github.com/klpod221/kerminal/releases/latest) page and run:
```bash
flatpak install /path/to/kerminal_*.flatpak
```

#### 🐧 Arch Linux (AUR)

```bash
yay -S kerminal
# or kerminal-bin for binary
```

#### ⚙️ Build from Source

[View full guide](/guide/development)

```bash
git clone https://github.com/klpod221/kerminal.git
cd kerminal
cargo build --release
```
