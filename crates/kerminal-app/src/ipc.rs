// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local IPC server and `kerminal ctl` CLI client for direct terminal & SSH control.

pub mod cli;
pub mod server;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const IPC_SOCKET_ENV: &str = "KERMINAL_IPC_SOCKET";
pub const BOUND_TERMINAL_ENV: &str = "KERMINAL_BOUND_TERMINAL_ID";

#[derive(Debug, Serialize, Deserialize)]
pub struct IpcRequest {
    #[serde(default)]
    pub nonce: Option<String>,
    pub tool: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl IpcResponse {
    pub fn success(text: String) -> Self {
        Self {
            ok: true,
            text: Some(text),
            error: None,
        }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            text: None,
            error: Some(message.into()),
        }
    }
}

/// Returns the default per-user IPC endpoint path.
/// On Unix this is `$TMPDIR/kerminal-<user>/kerminal.sock` (directory `0700`, socket `0600`)
/// so sandboxed agents with `/tmp` access can connect without extra bypass prompts.
/// On Windows this is `%LOCALAPPDATA%\com.klpod221.kerminal\ipc.json`.
pub fn default_socket_path() -> PathBuf {
    #[cfg(unix)]
    {
        let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
        std::env::temp_dir()
            .join(format!("kerminal-{user}"))
            .join("kerminal.sock")
    }
    #[cfg(windows)]
    {
        dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("com.klpod221.kerminal")
            .join("ipc.json")
    }
}

/// Resolves the IPC socket path from `KERMINAL_IPC_SOCKET` or the platform default.
pub fn resolve_socket_path() -> PathBuf {
    if let Ok(val) = std::env::var(IPC_SOCKET_ENV) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    default_socket_path()
}

/// Sends a synchronous IPC request to a running Kerminal instance.
pub fn send_request(
    socket_path: &Path,
    tool: &str,
    args: Value,
) -> Result<IpcResponse, String> {
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;

        let mut stream = UnixStream::connect(socket_path).map_err(|e| {
            format!(
                "Cannot connect to Kerminal IPC at {} ({e}). Is Kerminal running?",
                socket_path.display()
            )
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        let req = IpcRequest {
            nonce: None,
            tool: tool.to_string(),
            args,
        };
        let mut payload =
            serde_json::to_string(&req).map_err(|e| format!("Failed to encode request: {e}"))?;
        payload.push('\n');
        stream
            .write_all(payload.as_bytes())
            .map_err(|e| format!("Failed to write IPC request: {e}"))?;
        stream
            .flush()
            .map_err(|e| format!("Failed to flush IPC request: {e}"))?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("Failed to read IPC response: {e}"))?;
        if line.trim().is_empty() {
            return Err("Empty response from Kerminal IPC server".to_string());
        }
        serde_json::from_str::<IpcResponse>(line.trim())
            .map_err(|e| format!("Invalid IPC response: {e}"))
    }

    #[cfg(windows)]
    {
        use std::net::TcpStream;

        #[derive(Deserialize)]
        struct WinIpcEndpoint {
            port: u16,
            nonce: String,
        }

        let raw = std::fs::read_to_string(socket_path).map_err(|e| {
            format!(
                "Cannot read Kerminal IPC endpoint at {} ({e}). Is Kerminal running?",
                socket_path.display()
            )
        })?;
        let ep: WinIpcEndpoint = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid Windows IPC endpoint file: {e}"))?;

        let mut stream = TcpStream::connect(("127.0.0.1", ep.port)).map_err(|e| {
            format!(
                "Cannot connect to Kerminal IPC on 127.0.0.1:{} ({e}).",
                ep.port
            )
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        let req = IpcRequest {
            nonce: Some(ep.nonce),
            tool: tool.to_string(),
            args,
        };
        let mut payload =
            serde_json::to_string(&req).map_err(|e| format!("Failed to encode request: {e}"))?;
        payload.push('\n');
        stream
            .write_all(payload.as_bytes())
            .map_err(|e| format!("Failed to write IPC request: {e}"))?;
        stream
            .flush()
            .map_err(|e| format!("Failed to flush IPC request: {e}"))?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("Failed to read IPC response: {e}"))?;
        serde_json::from_str::<IpcResponse>(line.trim())
            .map_err(|e| format!("Invalid IPC response: {e}"))
    }
}
