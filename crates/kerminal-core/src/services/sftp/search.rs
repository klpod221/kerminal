// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncReadExt;

use crate::models::sftp::search::SearchResult;
use crate::services::sftp::errors::SftpError;
use crate::services::sftp::connection::SFTPClientHandler;

/// Maximum number of search results to return
pub const MAX_SEARCH_RESULTS: usize = 500;

/// Maximum raw output bytes to read from remote grep before truncating
pub const MAX_SEARCH_OUTPUT_BYTES: usize = 2 * 1024 * 1024; // 2MB

/// Search timeout
pub const SEARCH_TIMEOUT: Duration = Duration::from_secs(30);

/// Escape a string for safe inclusion in a POSIX single-quoted shell argument
pub fn escape_shell_arg(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

/// Execute remote search using grep with safety bounds (timeout, max matches, max bytes)
pub async fn execute_search(
    client: &Arc<russh::client::Handle<SFTPClientHandler>>,
    path: &str,
    query: &str,
    max_results: Option<usize>,
) -> Result<Vec<SearchResult>, SftpError> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }

    let limit = max_results.unwrap_or(MAX_SEARCH_RESULTS).max(1);

    // Open a new SSH channel for the search command
    let mut channel = client
        .channel_open_session()
        .await
        .map_err(|e| SftpError::Other {
            message: format!("Failed to open channel for search: {}", e),
        })?;

    let escaped_query = escape_shell_arg(query);
    let escaped_path = escape_shell_arg(path);

    // Use `--` before path so paths starting with `-` are never interpreted as grep flags.
    let command = format!(
        "grep -rInH -m {} -e {} -- {}",
        limit, escaped_query, escaped_path
    );

    channel
        .exec(true, command)
        .await
        .map_err(|e| SftpError::Other {
            message: format!("Failed to execute search command: {}", e),
        })?;

    // Read stdout with bounded buffer and timeout
    let buffer_res = {
        let mut stdout = channel.make_reader();
        let output_future = async {
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];

            loop {
                let n = stdout.read(&mut chunk).await.map_err(|e| SftpError::Other {
                    message: format!("Failed to read search output: {}", e),
                })?;

                if n == 0 {
                    break;
                }

                let to_take = n.min(MAX_SEARCH_OUTPUT_BYTES.saturating_sub(buffer.len()));
                buffer.extend_from_slice(&chunk[..to_take]);

                if buffer.len() >= MAX_SEARCH_OUTPUT_BYTES {
                    break;
                }
            }

            Ok::<Vec<u8>, SftpError>(buffer)
        };

        tokio::time::timeout(SEARCH_TIMEOUT, output_future).await
    };
    let _ = channel.close().await;

    let buffer = buffer_res
        .map_err(|_| SftpError::Other {
            message: "Search timed out after 30 seconds".to_string(),
        })??;

    let text = String::from_utf8_lossy(&buffer);
    let mut results = Vec::new();

    for line in text.lines() {
        if results.len() >= limit {
            break;
        }

        // Parse `<filepath>:<line>:<content>`; handle filenames containing `:` by finding the
        // first `:<digits>:` separator.
        let mut search_from = 0usize;
        while let Some(rel_colon) = line[search_from..].find(':') {
            let c1 = search_from + rel_colon;
            let after_c1 = &line[c1 + 1..];
            if let Some(rel_colon2) = after_c1.find(':') {
                if let Ok(line_number) = after_c1[..rel_colon2].parse::<u64>() {
                    results.push(SearchResult {
                        file_path: line[..c1].to_string(),
                        line_number,
                        content: after_c1[rel_colon2 + 1..].to_string(),
                    });
                    break;
                }
            }
            search_from = c1 + 1;
        }
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_shell_arg() {
        assert_eq!(escape_shell_arg("hello"), "'hello'");
        assert_eq!(escape_shell_arg("don't fail"), "'don'\\''t fail'");
        assert_eq!(escape_shell_arg("$(whoami)`id`"), "'$(whoami)`id`'");
    }
}
