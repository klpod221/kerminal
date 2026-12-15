// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::auth::{validate_origin, McpAccessToken};
use crate::protocol::McpHandler;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, ORIGIN};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use parking_lot::Mutex;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const MCP_SESSION_HEADER: &str = "mcp-session-id";

struct HttpState {
    handler: Arc<McpHandler>,
    token: McpAccessToken,
    sessions: Mutex<HashSet<String>>,
}

fn text_response(status: StatusCode, body: &'static str) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Full::new(Bytes::from_static(body.as_bytes())))
        .unwrap()
}

fn json_response(
    status: StatusCode,
    session_id: Option<&str>,
    body: String,
) -> Response<Full<Bytes>> {
    let mut builder = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/json; charset=utf-8");
    if let Some(sid) = session_id {
        builder = builder.header(MCP_SESSION_HEADER, sid);
    }
    builder.body(Full::new(Bytes::from(body))).unwrap()
}

async fn handle_http_request(
    req: Request<Incoming>,
    state: Arc<HttpState>,
) -> Result<Response<Full<Bytes>>, hyper::Error> {
    let origin = req.headers().get(ORIGIN).and_then(|v| v.to_str().ok());
    if !validate_origin(origin) {
        return Ok(text_response(StatusCode::FORBIDDEN, "Forbidden origin"));
    }

    let auth_header = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let authorized = auth_header
        .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
        .is_some_and(|candidate| state.token.verify(candidate.trim()));
    if !authorized {
        return Ok(text_response(StatusCode::UNAUTHORIZED, "Unauthorized"));
    }

    if req.uri().path() != "/mcp" {
        return Ok(text_response(StatusCode::NOT_FOUND, "Not found"));
    }

    let req_session_id = req
        .headers()
        .get(MCP_SESSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);

    match *req.method() {
        Method::GET => Ok(text_response(
            StatusCode::METHOD_NOT_ALLOWED,
            "SSE stream not offered; use POST /mcp",
        )),
        Method::DELETE => {
            if let Some(sid) = req_session_id {
                state.sessions.lock().remove(&sid);
                Ok(Response::builder()
                    .status(StatusCode::NO_CONTENT)
                    .body(Full::new(Bytes::new()))
                    .unwrap())
            } else {
                Ok(text_response(
                    StatusCode::BAD_REQUEST,
                    "Missing Mcp-Session-Id",
                ))
            }
        }
        Method::POST => {
            let body_bytes = match req.into_body().collect().await {
                Ok(collected) => collected.to_bytes(),
                Err(_) => {
                    return Ok(text_response(StatusCode::BAD_REQUEST, "Invalid body"));
                }
            };
            if body_bytes.len() > MAX_BODY_BYTES {
                return Ok(text_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Payload exceeds 2 MiB limit",
                ));
            }
            let raw = match std::str::from_utf8(&body_bytes) {
                Ok(s) => s,
                Err(_) => {
                    return Ok(text_response(StatusCode::BAD_REQUEST, "Invalid UTF-8"));
                }
            };

            let is_init = serde_json::from_str::<serde_json::Value>(raw)
                .ok()
                .and_then(|v| v.get("method").and_then(|m| m.as_str()).map(str::to_owned))
                .is_some_and(|m| m == "initialize");

            let session_id_for_resp = if is_init {
                let sid = Uuid::new_v4().to_string();
                state.sessions.lock().insert(sid.clone());
                Some(sid)
            } else if let Some(ref sid) = req_session_id {
                if !state.sessions.lock().contains(sid) {
                    return Ok(text_response(
                        StatusCode::NOT_FOUND,
                        "Unknown or expired Mcp-Session-Id",
                    ));
                }
                None
            } else {
                None
            };

            match state.handler.handle_json(raw).await {
                Some(resp) => {
                    let body = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".to_string());
                    Ok(json_response(
                        StatusCode::OK,
                        session_id_for_resp.as_deref(),
                        body,
                    ))
                }
                None => Ok(Response::builder()
                    .status(StatusCode::ACCEPTED)
                    .body(Full::new(Bytes::new()))
                    .unwrap()),
            }
        }
        _ => Ok(text_response(
            StatusCode::METHOD_NOT_ALLOWED,
            "Method not allowed",
        )),
    }
}

/// Starts the local Streamable HTTP MCP server on a loopback `SocketAddr`.
pub async fn start_http_server(
    bind_addr: SocketAddr,
    handler: Arc<McpHandler>,
    token: McpAccessToken,
    cancel: CancellationToken,
) -> Result<(SocketAddr, tokio::task::JoinHandle<()>), String> {
    if !bind_addr.ip().is_loopback() {
        return Err("MCP HTTP server may only bind to loopback addresses".to_string());
    }

    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|e| format!("Failed to bind MCP HTTP listener on {bind_addr}: {e}"))?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| format!("Failed to read local listener addr: {e}"))?;

    let state = Arc::new(HttpState {
        handler,
        token,
        sessions: Mutex::new(HashSet::new()),
    });

    let join = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = cancel.cancelled() => break,
                accepted = listener.accept() => {
                    let Ok((stream, _peer)) = accepted else {
                        continue;
                    };
                    let io = TokioIo::new(stream);
                    let st = state.clone();
                    let conn_cancel = cancel.clone();
                    tokio::spawn(async move {
                        let svc = service_fn(move |req| handle_http_request(req, st.clone()));
                        let conn = http1::Builder::new().serve_connection(io, svc);
                        tokio::pin!(conn);
                        tokio::select! {
                            _ = conn_cancel.cancelled() => {}
                            _ = &mut conn => {}
                        }
                    });
                }
            }
        }
    });

    Ok((local_addr, join))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output_buffer::McpOutputBuffer;
    use crate::protocol::McpContext;
    use kerminal_core::database::DatabaseServiceConfig;
    use kerminal_core::events::NoopEventEmitter;
    use kerminal_core::state::AppState;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::AtomicBool;
    use tempfile::TempDir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    async fn send_raw_http(addr: SocketAddr, req: &str) -> String {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.unwrap();
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn http_enforces_origin_bearer_and_serves_initialize_and_tools_list() {
        let dir = TempDir::new().unwrap();
        let db_cfg = DatabaseServiceConfig {
            local_db_path: dir.path().join("test.db").to_string_lossy().into_owned(),
            ..Default::default()
        };
        let app_state = Arc::new(AppState::new_with_config(db_cfg).await.unwrap());
        let ctx = Arc::new(McpContext {
            app_state,
            output_buffer: Arc::new(McpOutputBuffer::new()),
            emitter: NoopEventEmitter::new(),
            enable_management_tools: Arc::new(AtomicBool::new(false)),
        });
        let handler = Arc::new(McpHandler::new(ctx.clone()));
        let token = McpAccessToken::new("test-token-123").unwrap();
        let cancel = CancellationToken::new();

        let (addr, join) = start_http_server(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            handler,
            token,
            cancel.clone(),
        )
        .await
        .unwrap();

        // 1. Unauthorized without Bearer token
        let unauth = send_raw_http(
            addr,
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
        )
        .await;
        assert!(unauth.starts_with("HTTP/1.1 401"));

        // 2. Forbidden for non-loopback Origin
        let bad_origin = send_raw_http(
            addr,
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://evil.com\r\nAuthorization: Bearer test-token-123\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
        )
        .await;
        assert!(bad_origin.starts_with("HTTP/1.1 403"));

        // 3. Valid initialize request
        let init_body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let init_req = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-token-123\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            init_body.len(),
            init_body
        );
        let init_resp = send_raw_http(addr, &init_req).await;
        assert!(init_resp.starts_with("HTTP/1.1 200"));
        assert!(init_resp.contains("kerminal-mcp"));
        assert!(init_resp.to_lowercase().contains("mcp-session-id:"));

        // 4. tools/list with management disabled vs enabled
        let list_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
        let list_req = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-token-123\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            list_body.len(),
            list_body
        );
        let list_resp = send_raw_http(addr, &list_req).await;
        assert!(list_resp.contains("terminal_list"));
        assert!(!list_resp.contains("ssh_profile_upsert"));

        ctx.enable_management_tools
            .store(true, std::sync::atomic::Ordering::Release);
        let list_resp_mgmt = send_raw_http(addr, &list_req).await;
        assert!(list_resp_mgmt.contains("ssh_profile_upsert"));

        cancel.cancel();
        let _ = join.await;
    }
}
