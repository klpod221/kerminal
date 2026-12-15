// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local IPC server running inside Kerminal to handle `kerminal ctl` requests.

use super::{default_socket_path, IpcRequest, IpcResponse};
use crate::bridge::emitter::{NativeEventEmitter, UiEvent};
use kerminal_core::state::AppState;
use kerminal_mcp::{tools, McpContext, McpOutputBuffer};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::oneshot;

const MAX_REQUEST_BYTES: usize = 256 * 1024;

pub struct IpcServerHandle {
    socket_path: PathBuf,
    shutdown_tx: Option<oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl IpcServerHandle {
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub async fn stop(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

impl Drop for IpcServerHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

/// Starts the local IPC server using the default per-user endpoint path.
pub async fn start(
    app_state: Arc<AppState>,
    output_buffer: Arc<McpOutputBuffer>,
    emitter: Arc<NativeEventEmitter>,
) -> Result<IpcServerHandle, String> {
    start_at(default_socket_path(), app_state, output_buffer, emitter).await
}

/// Starts the local IPC server at an explicit socket/endpoint path.
pub async fn start_at(
    socket_path: PathBuf,
    app_state: Arc<AppState>,
    output_buffer: Arc<McpOutputBuffer>,
    emitter: Arc<NativeEventEmitter>,
) -> Result<IpcServerHandle, String> {
    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create IPC directory: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
        }
    }

    let ctx = Arc::new(McpContext {
        app_state,
        output_buffer,
        emitter: emitter.clone(),
        enable_management_tools: Arc::new(AtomicBool::new(true)),
    });

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        use tokio::net::UnixListener;

        if socket_path.exists() {
            let _ = std::fs::remove_file(&socket_path);
        }
        let listener = UnixListener::bind(&socket_path)
            .map_err(|e| format!("Failed to bind IPC socket {}: {e}", socket_path.display()))?;
        let _ = std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600));

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        let path_for_task = socket_path.clone();
        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accept_res = listener.accept() => {
                        match accept_res {
                            Ok((stream, _)) => {
                                let ctx = ctx.clone();
                                let em = emitter.clone();
                                tokio::spawn(async move {
                                    handle_stream(stream, ctx, em, None).await;
                                });
                            }
                            Err(e) => {
                                log::warn!("IPC accept error on {}: {e}", path_for_task.display());
                                break;
                            }
                        }
                    }
                }
            }
        });

        log::info!("Local IPC server listening at {}", socket_path.display());
        Ok(IpcServerHandle {
            socket_path,
            shutdown_tx: Some(shutdown_tx),
            task: Some(task),
        })
    }

    #[cfg(windows)]
    {
        use tokio::net::TcpListener;

        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| format!("Failed to bind Windows IPC loopback: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to read IPC port: {e}"))?
            .port();
        let nonce = format!(
            "{:x}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            std::process::id()
        );
        let ep_json = serde_json::json!({ "port": port, "nonce": nonce });
        std::fs::write(&socket_path, ep_json.to_string())
            .map_err(|e| format!("Failed to write IPC endpoint file: {e}"))?;

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        let expected_nonce = Some(nonce);
        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accept_res = listener.accept() => {
                        match accept_res {
                            Ok((stream, _)) => {
                                let ctx = ctx.clone();
                                let em = emitter.clone();
                                let nonce = expected_nonce.clone();
                                tokio::spawn(async move {
                                    handle_stream(stream, ctx, em, nonce).await;
                                });
                            }
                            Err(e) => {
                                log::warn!("Windows IPC accept error: {e}");
                                break;
                            }
                        }
                    }
                }
            }
        });

        log::info!(
            "Local IPC server listening on 127.0.0.1:{port} ({})",
            socket_path.display()
        );
        Ok(IpcServerHandle {
            socket_path,
            shutdown_tx: Some(shutdown_tx),
            task: Some(task),
        })
    }
}

async fn handle_stream<S>(
    stream: S,
    ctx: Arc<McpContext>,
    emitter: Arc<NativeEventEmitter>,
    expected_nonce: Option<String>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (reader, mut writer) = tokio::io::split(stream);
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();

    match buf_reader.read_line(&mut line).await {
        Ok(0) => return,
        Ok(n) if n > MAX_REQUEST_BYTES => {
            let resp = IpcResponse::failure("IPC request exceeds maximum allowed size");
            write_response(&mut writer, &resp).await;
            return;
        }
        Ok(_) => {}
        Err(e) => {
            log::debug!("IPC read error: {e}");
            return;
        }
    }

    let resp = dispatch_line(line.trim(), &ctx, &emitter, expected_nonce.as_deref()).await;
    write_response(&mut writer, &resp).await;
}

async fn write_response<W>(writer: &mut W, resp: &IpcResponse)
where
    W: tokio::io::AsyncWrite + Unpin,
{
    if let Ok(mut encoded) = serde_json::to_string(resp) {
        encoded.push('\n');
        let _ = writer.write_all(encoded.as_bytes()).await;
        let _ = writer.flush().await;
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowOpenArgs {
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    new_window: bool,
}

async fn dispatch_line(
    raw: &str,
    ctx: &McpContext,
    emitter: &NativeEventEmitter,
    expected_nonce: Option<&str>,
) -> IpcResponse {
    let req: IpcRequest = match serde_json::from_str(raw) {
        Ok(r) => r,
        Err(e) => return IpcResponse::failure(format!("Invalid IPC JSON: {e}")),
    };

    if let Some(expected) = expected_nonce {
        if req.nonce.as_deref() != Some(expected) {
            return IpcResponse::failure("Unauthorized IPC request");
        }
    }

    if req.tool == "window_open" {
        let args: WindowOpenArgs = match serde_json::from_value(req.args) {
            Ok(a) => a,
            Err(e) => return IpcResponse::failure(format!("Invalid window_open args: {e}")),
        };
        emitter.emit_ui_event(UiEvent::LaunchRequest {
            cwd: args.cwd,
            command: args.command,
            title: args.title,
            new_window: args.new_window,
        });
        return IpcResponse::success("ok".to_string());
    }

    let result = tools::dispatch(ctx, &req.tool, req.args).await;
    let text = result
        .content
        .into_iter()
        .map(|c| c.text)
        .collect::<Vec<_>>()
        .join("\n");

    if result.is_error {
        IpcResponse::failure(text)
    } else {
        IpcResponse::success(text)
    }
}
