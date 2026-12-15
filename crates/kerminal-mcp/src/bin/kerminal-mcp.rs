// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use kerminal_core::state::AppState;
use kerminal_mcp::{
    load_or_create_token, serve_stdio, start_http_server, McpAccessToken, McpBufferEmitter,
    McpContext, McpHandler, McpOutputBuffer, DEFAULT_MCP_PORT,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

enum Mode {
    Stdio,
    Http(SocketAddr),
}

fn parse_cli() -> Result<(Mode, bool, Option<String>), String> {
    let mut mode = Mode::Stdio;
    let mut management = false;
    let mut token_override: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--stdio" => mode = Mode::Stdio,
            "--http" => {
                let default_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), DEFAULT_MCP_PORT);
                if let Some(next) = args.next() {
                    if next.starts_with("--") {
                        mode = Mode::Http(default_addr);
                        if next == "--management-tools" {
                            management = true;
                        } else if next == "--stdio" {
                            mode = Mode::Stdio;
                        } else {
                            return Err(format!("Unexpected flag '{next}' after --http"));
                        }
                    } else {
                        let addr: SocketAddr = next
                            .parse()
                            .map_err(|e| format!("Invalid --http address '{next}': {e}"))?;
                        mode = Mode::Http(addr);
                    }
                } else {
                    mode = Mode::Http(default_addr);
                }
            }
            "--management-tools" => management = true,
            "--token" => {
                let tok = args
                    .next()
                    .ok_or_else(|| "--token requires a value".to_string())?;
                token_override = Some(tok);
            }
            "--help" | "-h" => {
                eprintln!(
                    "kerminal-mcp — Dual-mode MCP server for Kerminal\n\
                     \n\
                     USAGE:\n\
                       kerminal-mcp [--stdio | --http [127.0.0.1:19480]] [--management-tools] [--token <TOKEN>]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
    }

    Ok((mode, management, token_override))
}

#[tokio::main]
async fn main() {
    let (mode, management, token_override) = match parse_cli() {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(2);
        }
    };

    kerminal_core::utils::set_runtime_handle(tokio::runtime::Handle::current());

    let app_state = match AppState::new().await {
        Ok(st) => Arc::new(st),
        Err(e) => {
            eprintln!("Failed to initialize Kerminal core state: {e}");
            std::process::exit(1);
        }
    };

    let output_buffer = Arc::new(McpOutputBuffer::new());
    let emitter = McpBufferEmitter::new(output_buffer.clone());
    app_state.start_background_services(emitter.clone()).await;

    // Attempt silent OS keychain auto-unlock so saved SSH profiles/keys work seamlessly.
    let _ = app_state.auth_service.try_auto_unlock().await;

    let ctx = Arc::new(McpContext {
        app_state: app_state.clone(),
        output_buffer,
        emitter,
        enable_management_tools: Arc::new(AtomicBool::new(management)),
    });
    let handler = Arc::new(McpHandler::new(ctx));

    let res = match mode {
        Mode::Stdio => serve_stdio(handler).await,
        Mode::Http(addr) => {
            let token = match token_override {
                Some(raw) => match McpAccessToken::new(raw) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("Invalid token: {e}");
                        std::process::exit(2);
                    }
                },
                None => load_or_create_token(&app_state.settings_store),
            };
            let cancel = CancellationToken::new();
            match start_http_server(addr, handler, token, cancel.clone()).await {
                Ok((local_addr, join)) => {
                    eprintln!("kerminal-mcp HTTP listening on http://{local_addr}/mcp");
                    let _ = tokio::signal::ctrl_c().await;
                    cancel.cancel();
                    let _ = join.await;
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }
    };

    app_state.tunnel_service.shutdown_all().await;
    app_state.sftp_transfer_manager.shutdown();
    let _ = app_state.sync_service.shutdown().await;

    if let Err(e) = res {
        eprintln!("kerminal-mcp exited with error: {e}");
        std::process::exit(1);
    }
}
