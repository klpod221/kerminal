// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::future::Future;
use std::sync::Arc;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

/// Wrapper around a multi-threaded Tokio runtime for running `kerminal-core` async services
/// without blocking the GPUI UI thread.
pub struct TokioRuntime {
    runtime: Arc<Runtime>,
}

impl TokioRuntime {
    /// Creates a new multi-threaded Tokio runtime with all drivers enabled.
    ///
    /// # Errors
    /// Returns an `std::io::Error` if the underlying Tokio runtime fails to initialize.
    pub fn new() -> std::io::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .thread_name("kerminal-tokio")
            .build()?;
        Ok(Self {
            runtime: Arc::new(runtime),
        })
    }

    /// Spawns a future onto the Tokio runtime.
    pub fn spawn<F>(&self, future: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.spawn(future)
    }

    /// Blocks the current thread until the provided future completes on the Tokio runtime.
    /// Should only be called during bootstrap/shutdown outside the active GPUI event loop.
    pub fn block_on<F>(&self, future: F) -> F::Output
    where
        F: Future,
    {
        self.runtime.block_on(future)
    }
}
