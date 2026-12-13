// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Advisory single-instance file lock preventing duplicate desktop app instances.

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

pub struct SingleInstanceGuard {
    _file: File,
}

fn default_lock_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("com.klpod221.kerminal")
        .join("kerminal.lock")
}

/// Attempts to acquire an exclusive lock at `path`.
/// Returns `None` if another process currently holds the lock.
pub fn acquire_at(path: &Path) -> Option<SingleInstanceGuard> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()?;
    file.try_lock().ok()?;
    Some(SingleInstanceGuard { _file: file })
}

/// Acquires the default per-user Kerminal single-instance lock.
pub fn acquire() -> Option<SingleInstanceGuard> {
    acquire_at(&default_lock_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn exclusive_lock_blocks_second_holder_until_dropped() {
        let path = std::env::temp_dir().join(format!(
            "kerminal_lock_test_{}.lock",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        let g1 = acquire_at(&path);
        assert!(g1.is_some());
        assert!(acquire_at(&path).is_none());

        drop(g1);
        let g2 = acquire_at(&path);
        assert!(g2.is_some());
        drop(g2);
        let _ = fs::remove_file(&path);
    }
}
