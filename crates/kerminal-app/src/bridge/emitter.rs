// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::terminal::session::TerminalSession;
use dashmap::DashMap;
use kerminal_core::events::CoreEventEmitter;
use serde_json::Value;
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
}

/// Bridges `kerminal-core` events and PTY/SSH byte streams directly to `TerminalSession`s
/// on background worker threads, avoiding raw-byte queueing on the GPUI UI thread.
pub struct NativeEventEmitter {
    sessions: DashMap<String, Arc<TerminalSession>>,
    early_buffers: DashMap<String, Vec<u8>>,
    ui_tx: async_channel::Sender<UiEvent>,
}

impl NativeEventEmitter {
    /// Creates a new `NativeEventEmitter` forwarding UI metadata events to `ui_tx`.
    pub fn new(ui_tx: async_channel::Sender<UiEvent>) -> Arc<Self> {
        Arc::new(Self {
            sessions: DashMap::new(),
            early_buffers: DashMap::new(),
            ui_tx,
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
    }
}

impl CoreEventEmitter for NativeEventEmitter {
    fn emit_event(&self, event_name: &str, payload: Value) {
        match event_name {
            "terminal-title-changed" => {
                let Some(terminal_id) = payload
                    .get("terminalId")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned)
                else {
                    return;
                };
                let Some(title) = payload
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned)
                else {
                    return;
                };
                let _ = self.ui_tx.try_send(UiEvent::TitleChanged { terminal_id, title });
            }
            "terminal-exited" => {
                let Some(terminal_id) = payload
                    .get("terminalId")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned)
                else {
                    return;
                };
                let exit_code = payload
                    .get("exitCode")
                    .and_then(|v| v.as_i64())
                    .map(|c| c as i32);
                let reason = payload
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned);
                let _ = self.ui_tx.try_send(UiEvent::Exited {
                    terminal_id,
                    exit_code,
                    reason,
                });
            }
            "terminal-latency" => {
                let Some(terminal_id) = payload
                    .get("terminalId")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned)
                else {
                    return;
                };
                let Some(latency_ms) = payload.get("latencyMs").and_then(|v| v.as_u64()) else {
                    return;
                };
                let _ = self.ui_tx.try_send(UiEvent::Latency {
                    terminal_id,
                    latency_ms,
                });
            }
            "ssh-connected" => {
                let Some(terminal_id) = payload
                    .get("terminalId")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned)
                else {
                    return;
                };
                let _ = self.ui_tx.try_send(UiEvent::SshConnected { terminal_id });
            }
            _ => {}
        }
    }

    fn send_terminal_output(&self, terminal_id: &str, data: &[u8]) {
        if let Some(session) = self.sessions.get(terminal_id) {
            session.advance_bytes(data);
            return;
        }

        // Buffer early bytes emitted before `register_session` runs.
        let mut entry = self
            .early_buffers
            .entry(terminal_id.to_owned())
            .or_default();
        entry.extend_from_slice(data);
    }
}
