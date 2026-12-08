// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;
use tokio::runtime::Handle;

static SHARED_HANDLE: OnceLock<Handle> = OnceLock::new();

/// Register the application's primary Tokio runtime handle so non-Tokio threads
/// (e.g., GPUI UI thread) can spawn background work onto it without creating a second runtime.
pub fn set_runtime_handle(handle: Handle) {
    let _ = SHARED_HANDLE.set(handle);
}

/// Safely spawn an asynchronous task onto the active or registered Tokio runtime.
pub fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
where
    F: std::future::Future + Send + 'static,
    F::Output: Send + 'static,
{
    if let Ok(handle) = Handle::try_current() {
        handle.spawn(future)
    } else if let Some(handle) = SHARED_HANDLE.get() {
        handle.spawn(future)
    } else {
        panic!("Tokio runtime handle not initialized; call kerminal_core::utils::set_runtime_handle first")
    }
}

