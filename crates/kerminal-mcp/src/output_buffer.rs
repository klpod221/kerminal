// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use kerminal_core::events::{CoreEvent, CoreEventEmitter};
use kerminal_core::utils::redaction::redact_secrets;
use parking_lot::Mutex;
use regex::Regex;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock};
use tokio::sync::Notify;

pub const DEFAULT_RING_BUFFER_CAPACITY: usize = 256 * 1024;

static ANSI_CSI_OSC_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\x1B(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1B]*(?:\x07|\x1B\\)|[@-Z\\-_])").unwrap()
});

/// Strips ANSI CSI/OSC escape sequences and `\r` for clean LLM consumption.
pub fn strip_ansi_escapes(input: &str) -> String {
    let without_ansi = ANSI_CSI_OSC_RE.replace_all(input, "");
    without_ansi.replace('\r', "")
}

/// Bounded per-terminal ring buffer capturing PTY and SSH output for MCP snapshots.
pub struct McpOutputBuffer {
    buffers: Mutex<HashMap<String, VecDeque<u8>>>,
    capacity: usize,
    notify: Notify,
}

impl Default for McpOutputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpOutputBuffer {
    /// Creates a new `McpOutputBuffer` with 256 KiB per-terminal retention.
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_RING_BUFFER_CAPACITY)
    }

    /// Creates a new `McpOutputBuffer` with a custom per-terminal byte cap.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffers: Mutex::new(HashMap::new()),
            capacity: capacity.max(1024),
            notify: Notify::new(),
        }
    }

    /// Appends raw terminal output bytes for `terminal_id`, evicting oldest bytes on overflow.
    pub fn append(&self, terminal_id: &str, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        {
            let mut map = self.buffers.lock();
            let buf = map
                .entry(terminal_id.to_owned())
                .or_insert_with(|| VecDeque::with_capacity(self.capacity.min(16 * 1024)));

            if data.len() >= self.capacity {
                buf.clear();
                buf.extend(&data[data.len() - self.capacity..]);
            } else {
                let overflow = (buf.len() + data.len()).saturating_sub(self.capacity);
                if overflow > 0 {
                    buf.drain(..overflow);
                }
                buf.extend(data);
            }
        }
        self.notify.notify_waiters();
    }

    /// Removes buffered output for a closed terminal.
    pub fn remove(&self, terminal_id: &str) {
        self.buffers.lock().remove(terminal_id);
    }

    /// Returns the last `max_bytes` of output for `terminal_id`, optionally stripping ANSI,
    /// and always redacting embedded secrets.
    pub fn snapshot(&self, terminal_id: &str, max_bytes: usize, strip_ansi: bool) -> String {
        let bytes = {
            let map = self.buffers.lock();
            let Some(buf) = map.get(terminal_id) else {
                return String::new();
            };
            let take = max_bytes.min(buf.len());
            let skip = buf.len() - take;
            buf.iter().skip(skip).copied().collect::<Vec<u8>>()
        };

        let text = String::from_utf8_lossy(&bytes);
        let cleaned = if strip_ansi {
            strip_ansi_escapes(&text)
        } else {
            text.into_owned()
        };
        redact_secrets(&cleaned)
    }

    /// Waits for any new output across terminals.
    pub async fn notified(&self) {
        self.notify.notified().await;
    }
}

/// Headless `CoreEventEmitter` forwarding terminal output directly into `McpOutputBuffer`.
pub struct McpBufferEmitter {
    buffer: Arc<McpOutputBuffer>,
}

impl McpBufferEmitter {
    pub fn new(buffer: Arc<McpOutputBuffer>) -> Arc<Self> {
        Arc::new(Self { buffer })
    }
}

impl CoreEventEmitter for McpBufferEmitter {
    fn emit_event(&self, event: CoreEvent) {
        if let CoreEvent::TerminalExited { terminal_id, .. } = event {
            self.buffer.remove(&terminal_id);
        }
    }

    fn send_terminal_output(&self, terminal_id: &str, data: &[u8]) {
        self.buffer.append(terminal_id, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_truncates_strips_ansi_and_redacts_secrets() {
        let buf = McpOutputBuffer::with_capacity(1024);
        buf.append(
            "t1",
            b"\x1b[32mhello\x1b[0m password=\"s3cr3t\" world\r\n",
        );
        let snap = buf.snapshot("t1", 1024, true);
        assert!(snap.contains("hello"));
        assert!(!snap.contains("\x1b[32m"));
        assert!(!snap.contains("s3cr3t"));
        assert!(snap.contains("***REDACTED***"));

        let small = buf.snapshot("t1", 7, true);
        assert_eq!(small, "world\n");
    }
}
