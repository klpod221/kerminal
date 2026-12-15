// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::protocol::McpHandler;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Serves MCP JSON-RPC 2.0 over newline-delimited stdin/stdout.
pub async fn serve_stdio(handler: Arc<McpHandler>) -> Result<(), String> {
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin);
    let mut line = String::new();

    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .await
            .map_err(|e| format!("Failed reading stdin: {e}"))?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(resp) = handler.handle_json(trimmed).await {
            let mut out = serde_json::to_string(&resp)
                .map_err(|e| format!("Failed serializing JSON-RPC response: {e}"))?;
            out.push('\n');
            stdout
                .write_all(out.as_bytes())
                .await
                .map_err(|e| format!("Failed writing stdout: {e}"))?;
            stdout
                .flush()
                .await
                .map_err(|e| format!("Failed flushing stdout: {e}"))?;
        }
    }

    Ok(())
}
