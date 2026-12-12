// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::types::{
    default_local_dir, join_remote_path, list_local_directory, parent_local_path,
    parent_remote_path, BrowserEntry, PaneEndpoint, PaneSide,
};
use super::{SftpBrowserView, SftpOverlay};
use crate::state::{app_store, ToastKind};
use crate::ui::{CodeEditor, TextInput, TextInputAction};
use gpui::{AppContext, Context};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::sftp::file_entry::FileType;
use kerminal_core::models::sftp::sync::{SyncDirection, SyncOperation};
use kerminal_core::models::sftp::transfer::TransferStatus;
use kerminal_core::services::sftp::WriteTextFileRequest;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub(super) enum TransferAction {
    Pause,
    Resume,
    Retry,
    Cancel,
    ClearCompleted,
}

mod file_ops;
mod navigation;
mod transfer;

pub(super) fn is_safe_entry_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
}
