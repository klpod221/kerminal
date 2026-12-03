// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

/// Typed events emitted from `kerminal-core` services to the UI layer.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    TerminalTitleChanged {
        terminal_id: String,
        title: String,
    },
    TerminalExited {
        terminal_id: String,
        exit_code: Option<i32>,
        reason: Option<String>,
    },
    TerminalLatency {
        terminal_id: String,
        latency_ms: u64,
    },
    SshConnected {
        terminal_id: String,
    },
    AuthSessionUnlocked {
        device_id: String,
    },
    AuthSessionLocked {
        reason: Option<String>,
    },
    SyncDatabaseChanged {
        action: &'static str,
        id: String,
    },
    SftpTransferProgress {
        transfer_id: String,
        transferred: u64,
        total: u64,
        status: String,
    },
    SftpTransferComplete {
        transfer_id: String,
    },
    SftpTransferError {
        transfer_id: String,
        error: String,
    },
    SyncProgress {
        percentage: u8,
        message: String,
    },
}

/// Core interface for event emission from services to the Native GUI layer.
pub trait CoreEventEmitter: Send + Sync + 'static {
    /// Emit a typed core event to the UI
    fn emit_event(&self, event: CoreEvent);

    /// Send raw binary output from terminal PTY or SSH stream
    fn send_terminal_output(&self, terminal_id: &str, data: &[u8]);
}

/// No-op implementation for headless testing or default state
#[derive(Default, Clone)]
pub struct NoopEventEmitter;

impl CoreEventEmitter for NoopEventEmitter {
    fn emit_event(&self, _event: CoreEvent) {}
    fn send_terminal_output(&self, _terminal_id: &str, _data: &[u8]) {}
}

impl NoopEventEmitter {
    pub fn new() -> Arc<Self> {
        Arc::new(Self)
    }
}

