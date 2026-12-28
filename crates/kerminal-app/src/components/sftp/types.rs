// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::palette::StatusPalette;
use crate::theme::Theme;
use chrono::{DateTime, Local, Utc};
use gpui::Rgba;
use kerminal_core::models::sftp::file_entry::{FileEntry, FileType};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaneSide {
    Left,
    Right,
}

impl PaneSide {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEndpoint {
    Local,
    Remote {
        profile_id: String,
        profile_name: String,
        session_id: String,
    },
    Disconnected,
}

impl PaneEndpoint {
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local)
    }

    pub fn is_remote(&self) -> bool {
        matches!(self, Self::Remote { .. })
    }

    pub fn is_connected(&self) -> bool {
        !matches!(self, Self::Disconnected)
    }

    pub fn session_id(&self) -> Option<&str> {
        match self {
            Self::Remote { session_id, .. } => Some(session_id.as_str()),
            _ => None,
        }
    }

    pub fn display_label(&self) -> String {
        match self {
            Self::Local => "Local".to_string(),
            Self::Remote { profile_name, .. } => profile_name.clone(),
            Self::Disconnected => "Select host...".to_string(),
        }
    }

    pub fn protocol_prefix(&self) -> &'static str {
        match self {
            Self::Local => "file://",
            Self::Remote { .. } => "sftp://",
            Self::Disconnected => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Name,
    Size,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Asc,
    Desc,
}

impl SortOrder {
    pub fn toggle(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BrowserEntry {
    pub name: String,
    pub path: String,
    pub file_type: FileType,
    pub size: Option<u64>,
    pub permissions: u32,
    pub modified: DateTime<Utc>,
    pub symlink_target: Option<String>,
}

impl BrowserEntry {
    pub fn is_directory(&self) -> bool {
        matches!(self.file_type, FileType::Directory)
    }
}

impl From<FileEntry> for BrowserEntry {
    fn from(entry: FileEntry) -> Self {
        Self {
            name: entry.name,
            path: entry.path,
            file_type: entry.file_type,
            size: entry.size,
            permissions: entry.permissions,
            modified: entry.modified,
            symlink_target: entry.symlink_target,
        }
    }
}

pub fn default_local_dir() -> String {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("/"))
        .to_string_lossy()
        .to_string()
}

pub fn list_local_directory(path: &str) -> Result<Vec<BrowserEntry>, String> {
    let dir_entries = std::fs::read_dir(path)
        .map_err(|e| format!("Failed to read local directory '{path}': {e}"))?;

    let mut result = Vec::new();
    for entry_res in dir_entries {
        let Ok(entry) = entry_res else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        let entry_path = entry.path();
        let full_path = entry_path.to_string_lossy().to_string();

        let symlink_meta = std::fs::symlink_metadata(&entry_path);
        let Ok(meta) = symlink_meta else { continue };

        let file_type = if meta.file_type().is_symlink() {
            FileType::Symlink
        } else if meta.is_dir() {
            FileType::Directory
        } else if meta.is_file() {
            FileType::File
        } else {
            FileType::Unknown
        };

        let symlink_target = if file_type == FileType::Symlink {
            std::fs::read_link(&entry_path)
                .ok()
                .map(|p| p.to_string_lossy().to_string())
        } else {
            None
        };

        let is_dir_or_link_to_dir = if file_type == FileType::Symlink {
            std::fs::metadata(&entry_path)
                .map(|m| m.is_dir())
                .unwrap_or(false)
        } else {
            file_type == FileType::Directory
        };

        let size = if is_dir_or_link_to_dir {
            None
        } else {
            Some(meta.len())
        };

        #[cfg(unix)]
        let permissions = {
            use std::os::unix::fs::PermissionsExt;
            meta.permissions().mode() & 0o7777
        };
        #[cfg(not(unix))]
        let permissions = if is_dir_or_link_to_dir { 0o755 } else { 0o644 };

        let modified = meta
            .modified()
            .map(DateTime::<Utc>::from)
            .unwrap_or_else(|_| Utc::now());

        result.push(BrowserEntry {
            name,
            path: full_path,
            file_type,
            size,
            permissions,
            modified,
            symlink_target,
        });
    }

    Ok(result)
}

pub fn sort_and_filter_entries(
    entries: &[BrowserEntry],
    query: &str,
    show_hidden: bool,
    field: SortField,
    order: SortOrder,
) -> Vec<BrowserEntry> {
    let q = query.trim().to_lowercase();
    let mut filtered: Vec<BrowserEntry> = entries
        .iter()
        .filter(|e| {
            if !show_hidden && e.name.starts_with('.') {
                return false;
            }
            if !q.is_empty() && !e.name.to_lowercase().contains(&q) {
                return false;
            }
            true
        })
        .cloned()
        .collect();

    filtered.sort_by(|a, b| {
        // Directories always come first regardless of sort order
        match (a.is_directory(), b.is_directory()) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }

        let ord = match field {
            SortField::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortField::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)),
            SortField::Modified => a.modified.cmp(&b.modified),
        };

        match order {
            SortOrder::Asc => ord,
            SortOrder::Desc => ord.reverse(),
        }
    });

    filtered
}

pub fn join_remote_path(base: &str, name: &str) -> String {
    let clean_name = name.trim_matches('/');
    if clean_name.is_empty() {
        return base.to_string();
    }
    if base.is_empty() || base == "/" {
        format!("/{clean_name}")
    } else {
        format!("{}/{clean_name}", base.trim_end_matches('/'))
    }
}

pub fn parent_remote_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    match trimmed.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(idx) => trimmed[..idx].to_string(),
    }
}

pub fn parent_local_path(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/".to_string())
}

pub fn format_file_size(size: Option<u64>) -> String {
    let Some(bytes) = size else {
        return "—".to_string();
    };
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

pub fn format_permissions(mode: u32) -> String {
    let flags = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    flags
        .iter()
        .map(|&(bit, ch)| if mode & bit != 0 { ch } else { '-' })
        .collect()
}

pub fn format_speed(bytes_per_sec: Option<u64>) -> String {
    let Some(bps) = bytes_per_sec else {
        return "—".to_string();
    };
    format!("{}/s", format_file_size(Some(bps)))
}

pub fn format_eta(seconds: Option<u64>) -> String {
    let Some(s) = seconds else {
        return "—".to_string();
    };
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    }
}

pub fn format_timestamp(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%m-%d %H:%M").to_string()
}

pub fn icon_for_entry(entry: &BrowserEntry, theme: &Theme) -> (&'static str, Rgba) {
    let c = theme.colors;
    let p = StatusPalette::for_theme(theme);
    match entry.file_type {
        FileType::Directory => ("folder", c.accent),
        FileType::Symlink => ("link-2", p.amber_text),
        _ => {
            let ext = Path::new(&entry.name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            match ext.as_str() {
                "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c" | "cpp" | "h" | "java"
                | "sh" | "bash" | "zsh" | "vue" | "html" | "css" | "scss" | "json" | "yaml"
                | "yml" | "toml" | "xml" | "sql" => ("file-code", p.success_text),
                "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "bmp" => {
                    ("file-image", p.amber_text)
                }
                "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" => {
                    ("file-archive", p.rose_text)
                }
                "md" | "txt" | "log" | "csv" | "conf" | "ini" | "env" => {
                    ("file-text", c.text_secondary)
                }
                _ => ("file", c.text_muted),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(name: &str, file_type: FileType, size: Option<u64>) -> BrowserEntry {
        BrowserEntry {
            name: name.to_string(),
            path: format!("/tmp/{name}"),
            file_type,
            size,
            permissions: 0o644,
            modified: Utc::now(),
            symlink_target: None,
        }
    }

    #[test]
    fn sort_and_filter_keeps_dirs_first_and_filters_hidden() {
        let entries = vec![
            make_entry("zebra.txt", FileType::File, Some(100)),
            make_entry(".hidden", FileType::File, Some(50)),
            make_entry("alpha", FileType::Directory, None),
            make_entry("Beta.rs", FileType::File, Some(200)),
        ];

        let visible = sort_and_filter_entries(&entries, "", false, SortField::Name, SortOrder::Asc);
        assert_eq!(visible.len(), 3);
        assert_eq!(visible[0].name, "alpha");
        assert_eq!(visible[1].name, "Beta.rs");
        assert_eq!(visible[2].name, "zebra.txt");

        let with_hidden =
            sort_and_filter_entries(&entries, "hid", true, SortField::Name, SortOrder::Asc);
        assert_eq!(with_hidden.len(), 1);
        assert_eq!(with_hidden[0].name, ".hidden");
    }

    #[test]
    fn format_helpers_produce_expected_strings() {
        assert_eq!(format_file_size(None), "—");
        assert_eq!(format_file_size(Some(512)), "512 B");
        assert_eq!(format_file_size(Some(1536)), "1.5 KB");
        assert_eq!(format_permissions(0o755), "rwxr-xr-x");
        assert_eq!(format_permissions(0o644), "rw-r--r--");
    }

    #[test]
    fn remote_path_helpers_handle_root_and_nested() {
        assert_eq!(join_remote_path("/", "etc"), "/etc");
        assert_eq!(join_remote_path("/home/user/", "docs"), "/home/user/docs");
        assert_eq!(parent_remote_path("/home/user/docs"), "/home/user");
        assert_eq!(parent_remote_path("/etc"), "/");
        assert_eq!(parent_remote_path("/"), "/");
    }
}
