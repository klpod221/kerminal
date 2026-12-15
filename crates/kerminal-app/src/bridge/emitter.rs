// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::terminal::session::TerminalSession;
use dashmap::DashMap;
use kerminal_core::events::{CoreEvent, CoreEventEmitter};
use kerminal_mcp::McpOutputBuffer;
use std::sync::Arc;

/// High-level UI events emitted by `kerminal-core` for the GPUI view layer.
#[derive(Debug, Clone)]
pub enum UiEvent {
    TitleChanged {
        terminal_id: String,
        title: String,
    },
    Exited {
        terminal_id: String,
        exit_code: Option<i32>,
        reason: Option<String>,
    },
    Latency {
        terminal_id: String,
        latency_ms: u64,
    },
    SshConnected {
        terminal_id: String,
    },
    AuthSessionUnlocked,
    AuthSessionLocked {
        reason: Option<String>,
    },
    SyncDatabaseChanged,
    SyncProgress,
    SftpTransferProgress,
    SftpTransferComplete,
    SftpTransferError {
        error: String,
    },
    LaunchRequest {
        cwd: Option<String>,
        command: Option<String>,
        title: Option<String>,
        new_window: bool,
    },
}

const MAX_EARLY_BUFFER_BYTES: usize = 512 * 1024;
const MAX_EARLY_BUFFER_ENTRIES: usize = 64;

/// Bridges `kerminal-core` events and PTY/SSH byte streams directly to `TerminalSession`s
/// on background worker threads, avoiding raw-byte queueing on the GPUI UI thread.
pub struct NativeEventEmitter {
    sessions: DashMap<String, Arc<TerminalSession>>,
    early_buffers: DashMap<String, Vec<u8>>,
    ui_tx: async_channel::Sender<UiEvent>,
    mcp_output_buffer: Arc<McpOutputBuffer>,
}

impl NativeEventEmitter {
    /// Creates a new `NativeEventEmitter` forwarding UI metadata events to `ui_tx`.
    pub fn new(
        ui_tx: async_channel::Sender<UiEvent>,
        mcp_output_buffer: Arc<McpOutputBuffer>,
    ) -> Arc<Self> {
        Arc::new(Self {
            sessions: DashMap::new(),
            early_buffers: DashMap::new(),
            ui_tx,
            mcp_output_buffer,
        })
    }

    /// Registers a `TerminalSession` for `terminal_id` and flushes any early PTY bytes
    /// that arrived before `create_terminal` returned.
    pub fn register_session(&self, terminal_id: String, session: Arc<TerminalSession>) {
        self.sessions.insert(terminal_id.clone(), session.clone());
        if let Some((_, buffered)) = self.early_buffers.remove(&terminal_id) {
            if !buffered.is_empty() {
                session.advance_bytes(&buffered);
            }
        }
    }

    /// Unregisters a `TerminalSession` and discards any unconsumed early buffer.
    pub fn unregister_session(&self, terminal_id: &str) {
        self.sessions.remove(terminal_id);
        self.early_buffers.remove(terminal_id);
        self.mcp_output_buffer.remove(terminal_id);
    }

    /// Returns a reference to the shared MCP/AI output ring buffer.
    pub fn mcp_output_buffer(&self) -> &Arc<McpOutputBuffer> {
        &self.mcp_output_buffer
    }

    /// Emits a UI-level event (e.g. from local IPC `window_open`) to the GPUI workspace loop.
    pub fn emit_ui_event(&self, event: UiEvent) {
        let _ = self.ui_tx.try_send(event);
    }
}

impl CoreEventEmitter for NativeEventEmitter {
    fn emit_event(&self, event: CoreEvent) {
        match event {
            CoreEvent::TerminalTitleChanged { terminal_id, title } => {
                let _ = self
                    .ui_tx
                    .try_send(UiEvent::TitleChanged { terminal_id, title });
            }
            CoreEvent::TerminalExited {
                terminal_id,
                exit_code,
                reason,
            } => {
                let _ = self.ui_tx.try_send(UiEvent::Exited {
                    terminal_id,
                    exit_code,
                    reason,
                });
            }
            CoreEvent::TerminalLatency {
                terminal_id,
                latency_ms,
            } => {
                let _ = self.ui_tx.try_send(UiEvent::Latency {
                    terminal_id,
                    latency_ms,
                });
            }
            CoreEvent::SshConnected { terminal_id } => {
                let _ = self.ui_tx.try_send(UiEvent::SshConnected { terminal_id });
            }
            CoreEvent::AuthSessionUnlocked { .. } => {
                let _ = self.ui_tx.try_send(UiEvent::AuthSessionUnlocked);
            }
            CoreEvent::AuthSessionLocked { reason } => {
                let _ = self.ui_tx.try_send(UiEvent::AuthSessionLocked { reason });
            }
            CoreEvent::SyncDatabaseChanged { .. } => {
                let _ = self.ui_tx.try_send(UiEvent::SyncDatabaseChanged);
            }
            CoreEvent::SyncProgress { .. } => {
                let _ = self.ui_tx.try_send(UiEvent::SyncProgress);
            }
            CoreEvent::SftpTransferProgress { .. } => {
                let _ = self.ui_tx.try_send(UiEvent::SftpTransferProgress);
            }
            CoreEvent::SftpTransferComplete { .. } => {
                let _ = self.ui_tx.try_send(UiEvent::SftpTransferComplete);
            }
            CoreEvent::SftpTransferError { error, .. } => {
                let _ = self
                    .ui_tx
                    .try_send(UiEvent::SftpTransferError { error });
            }
        }
    }

    fn send_terminal_output(&self, terminal_id: &str, data: &[u8]) {
        self.mcp_output_buffer.append(terminal_id, data);
        if let Some(session) = self.sessions.get(terminal_id) {
            session.advance_bytes(data);
            return;
        }

        if self.early_buffers.len() >= MAX_EARLY_BUFFER_ENTRIES
            && !self.early_buffers.contains_key(terminal_id)
        {
            return;
        }

        // Buffer bounded early bytes emitted before `register_session` runs.
        let mut entry = self
            .early_buffers
            .entry(terminal_id.to_owned())
            .or_default();
        let remaining = MAX_EARLY_BUFFER_BYTES.saturating_sub(entry.len());
        if remaining > 0 {
            let take = remaining.min(data.len());
            entry.extend_from_slice(&data[..take]);
        }
    }
}
