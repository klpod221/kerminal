// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::models::sftp::FileType;
use crate::services::local_fs;
use crate::services::sftp::SFTPService;
use async_trait::async_trait;
use std::sync::Arc;

/// Unified file entry metadata shared across local and remote (`SFTP`) filesystems.
#[derive(Debug, Clone)]
pub struct FsEntry {
    pub name: String,
    pub is_file: bool,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

/// Unified async filesystem abstraction for local and remote (`SFTP`) backends.
#[async_trait]
pub trait FileSystem: Send + Sync {
    async fn read_dir(&self, path: &str) -> Result<Vec<FsEntry>, String>;
    async fn stat(&self, path: &str) -> Result<FsEntry, String>;
    async fn read_text_file(&self, path: &str) -> Result<String, String>;
    async fn write_text_file(&self, path: &str, contents: &str) -> Result<(), String>;
    async fn mkdir(&self, path: &str) -> Result<(), String>;
    async fn rename(&self, old_path: &str, new_path: &str) -> Result<(), String>;
    async fn remove(&self, path: &str) -> Result<(), String>;
}

/// `FileSystem` implementation backed by `std::fs` via `local_fs`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalFileSystem;

#[async_trait]
impl FileSystem for LocalFileSystem {
    async fn read_dir(&self, path: &str) -> Result<Vec<FsEntry>, String> {
        let entries = local_fs::read_dir(path)?;
        Ok(entries
            .into_iter()
            .map(|e| FsEntry {
                name: e.name,
                is_file: e.is_file,
                is_dir: e.is_dir,
                size: e.size,
                modified: e.modified,
            })
            .collect())
    }

    async fn stat(&self, path: &str) -> Result<FsEntry, String> {
        let s = local_fs::stat(path)?;
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        Ok(FsEntry {
            name,
            is_file: s.is_file,
            is_dir: s.is_dir,
            size: s.size,
            modified: s.modified,
        })
    }

    async fn read_text_file(&self, path: &str) -> Result<String, String> {
        local_fs::read_text_file(path)
    }

    async fn write_text_file(&self, path: &str, contents: &str) -> Result<(), String> {
        local_fs::write_text_file(path, contents)
    }

    async fn mkdir(&self, path: &str) -> Result<(), String> {
        local_fs::mkdir(path)
    }

    async fn rename(&self, old_path: &str, new_path: &str) -> Result<(), String> {
        local_fs::rename(old_path, new_path)
    }

    async fn remove(&self, path: &str) -> Result<(), String> {
        local_fs::remove(path)
    }
}

/// `FileSystem` implementation backed by an active remote `SFTPService` session.
pub struct SftpFileSystem {
    sftp_service: Arc<SFTPService>,
    session_id: String,
}

impl SftpFileSystem {
    pub fn new(sftp_service: Arc<SFTPService>, session_id: impl Into<String>) -> Self {
        Self {
            sftp_service,
            session_id: session_id.into(),
        }
    }
}

#[async_trait]
impl FileSystem for SftpFileSystem {
    async fn read_dir(&self, path: &str) -> Result<Vec<FsEntry>, String> {
        let entries = self
            .sftp_service
            .list_directory(self.session_id.clone(), path.to_string())
            .await
            .map_err(|e| e.to_string())?;
        Ok(entries
            .into_iter()
            .map(|e| FsEntry {
                name: e.name,
                is_file: e.file_type == FileType::File,
                is_dir: e.file_type == FileType::Directory,
                size: e.size.unwrap_or(0),
                modified: u64::try_from(e.modified.timestamp()).ok(),
            })
            .collect())
    }

    async fn stat(&self, path: &str) -> Result<FsEntry, String> {
        let e = self
            .sftp_service
            .stat(self.session_id.clone(), path.to_string())
            .await
            .map_err(|err| err.to_string())?;
        Ok(FsEntry {
            name: e.name,
            is_file: e.file_type == FileType::File,
            is_dir: e.file_type == FileType::Directory,
            size: e.size.unwrap_or(0),
            modified: u64::try_from(e.modified.timestamp()).ok(),
        })
    }

    async fn read_text_file(&self, path: &str) -> Result<String, String> {
        self.sftp_service
            .read_file(self.session_id.clone(), path.to_string())
            .await
            .map_err(|e| e.to_string())
    }

    async fn write_text_file(&self, path: &str, contents: &str) -> Result<(), String> {
        self.sftp_service
            .write_file(
                self.session_id.clone(),
                path.to_string(),
                contents.to_string(),
            )
            .await
            .map_err(|e| e.to_string())
    }

    async fn mkdir(&self, path: &str) -> Result<(), String> {
        self.sftp_service
            .create_directory(self.session_id.clone(), path.to_string())
            .await
            .map_err(|e| e.to_string())
    }

    async fn rename(&self, old_path: &str, new_path: &str) -> Result<(), String> {
        self.sftp_service
            .rename(
                self.session_id.clone(),
                old_path.to_string(),
                new_path.to_string(),
            )
            .await
            .map_err(|e| e.to_string())
    }

    async fn remove(&self, path: &str) -> Result<(), String> {
        self.sftp_service
            .delete(self.session_id.clone(), path.to_string(), true)
            .await
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{FileSystem, LocalFileSystem};
    use uuid::Uuid;

    #[tokio::test]
    async fn test_local_filesystem_crud_roundtrip() {
        let fs = LocalFileSystem;
        let base = std::env::temp_dir().join(format!("kerminal_fs_test_{}", Uuid::new_v4()));
        let base_str = base.to_string_lossy().to_string();

        fs.mkdir(&base_str).await.unwrap();
        let file_a = base.join("a.txt").to_string_lossy().to_string();
        let file_b = base.join("b.txt").to_string_lossy().to_string();

        fs.write_text_file(&file_a, "hello kerminal").await.unwrap();
        assert_eq!(fs.read_text_file(&file_a).await.unwrap(), "hello kerminal");

        let st = fs.stat(&file_a).await.unwrap();
        assert!(st.is_file);
        assert_eq!(st.size, 14);

        fs.rename(&file_a, &file_b).await.unwrap();
        let entries = fs.read_dir(&base_str).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "b.txt");

        fs.remove(&base_str).await.unwrap();
    }
}
