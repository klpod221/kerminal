// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::auth::{load_or_create_token, regenerate_token, McpAccessToken};
use crate::output_buffer::McpOutputBuffer;
use crate::protocol::{McpContext, McpHandler};
use crate::transport::http::start_http_server;
use kerminal_core::events::CoreEventEmitter;
use kerminal_core::state::AppState;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

pub const DEFAULT_MCP_PORT: u16 = 19480;
pub const MCP_SETTINGS_KEY: &str = "mcp-server-settings";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpServerSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub enable_management_tools: bool,
    #[serde(default = "default_true")]
    pub auto_inject_to_agent: bool,
}

fn default_port() -> u16 {
    DEFAULT_MCP_PORT
}

fn default_true() -> bool {
    true
}

impl Default for McpServerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_MCP_PORT,
            enable_management_tools: false,
            auto_inject_to_agent: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpRuntimeState {
    Stopped,
    Running,
    Failed,
}

#[derive(Debug, Clone)]
pub struct McpRuntimeSnapshot {
    pub state: McpRuntimeState,
    pub endpoint: Option<String>,
    pub failure_reason: Option<String>,
    pub settings: McpServerSettings,
}

struct RunningServer {
    cancel: CancellationToken,
    join: tokio::task::JoinHandle<()>,
}

/// Manages the embedded Streamable HTTP MCP server lifecycle inside `kerminal-app`.
pub struct McpRuntimeController {
    app_state: Arc<AppState>,
    output_buffer: Arc<McpOutputBuffer>,
    emitter: Arc<dyn CoreEventEmitter>,
    enable_management: Arc<AtomicBool>,
    token: parking_lot::Mutex<McpAccessToken>,
    settings: parking_lot::Mutex<McpServerSettings>,
    state: parking_lot::Mutex<(McpRuntimeState, Option<String>, Option<String>)>,
    running: AsyncMutex<Option<RunningServer>>,
}

impl McpRuntimeController {
    pub fn new(
        app_state: Arc<AppState>,
        output_buffer: Arc<McpOutputBuffer>,
        emitter: Arc<dyn CoreEventEmitter>,
    ) -> Self {
        let settings = app_state
            .settings_store
            .get::<McpServerSettings>(MCP_SETTINGS_KEY)
            .unwrap_or_default();
        let token = load_or_create_token(&app_state.settings_store);
        let enable_management = Arc::new(AtomicBool::new(settings.enable_management_tools));

        Self {
            app_state,
            output_buffer,
            emitter,
            enable_management,
            token: parking_lot::Mutex::new(token),
            settings: parking_lot::Mutex::new(settings),
            state: parking_lot::Mutex::new((McpRuntimeState::Stopped, None, None)),
            running: AsyncMutex::new(None),
        }
    }

    pub fn settings(&self) -> McpServerSettings {
        self.settings.lock().clone()
    }

    pub fn snapshot(&self) -> McpRuntimeSnapshot {
        let (state, endpoint, failure_reason) = self.state.lock().clone();
        McpRuntimeSnapshot {
            state,
            endpoint,
            failure_reason,
            settings: self.settings.lock().clone(),
        }
    }

    pub fn set_management_tools(&self, enabled: bool) -> Result<(), String> {
        self.enable_management.store(enabled, Ordering::Release);
        let mut s = self.settings.lock();
        s.enable_management_tools = enabled;
        self.app_state.settings_store.set(MCP_SETTINGS_KEY, &*s)
    }

    pub fn set_auto_inject_to_agent(&self, enabled: bool) -> Result<(), String> {
        let mut s = self.settings.lock();
        s.auto_inject_to_agent = enabled;
        self.app_state.settings_store.set(MCP_SETTINGS_KEY, &*s)
    }

    pub async fn set_port(&self, port: u16) -> Result<McpRuntimeSnapshot, String> {
        if port == 0 {
            return Err("Port must be between 1 and 65535".to_string());
        }
        {
            let mut s = self.settings.lock();
            s.port = port;
            self.app_state.settings_store.set(MCP_SETTINGS_KEY, &*s)?;
        }
        if self.snapshot().state == McpRuntimeState::Running {
            self.restart().await
        } else {
            Ok(self.snapshot())
        }
    }

    pub async fn set_enabled(&self, enabled: bool) -> Result<McpRuntimeSnapshot, String> {
        {
            let mut s = self.settings.lock();
            s.enabled = enabled;
            self.app_state.settings_store.set(MCP_SETTINGS_KEY, &*s)?;
        }
        if enabled {
            self.start().await
        } else {
            self.stop().await;
            Ok(self.snapshot())
        }
    }

    pub async fn start(&self) -> Result<McpRuntimeSnapshot, String> {
        let mut running_guard = self.running.lock().await;
        if running_guard.is_some() {
            return Ok(self.snapshot());
        }

        let port = self.settings.lock().port;
        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let ctx = Arc::new(McpContext {
            app_state: self.app_state.clone(),
            output_buffer: self.output_buffer.clone(),
            emitter: self.emitter.clone(),
            enable_management_tools: self.enable_management.clone(),
        });
        let handler = Arc::new(McpHandler::new(ctx));
        let token = self.token.lock().clone();
        let cancel = CancellationToken::new();

        match start_http_server(bind_addr, handler, token, cancel.clone()).await {
            Ok((local_addr, join)) => {
                let endpoint = format!("http://{local_addr}/mcp");
                *running_guard = Some(RunningServer {
                    cancel,
                    join,
                });
                *self.state.lock() = (McpRuntimeState::Running, Some(endpoint), None);
                Ok(self.snapshot())
            }
            Err(err) => {
                *self.state.lock() = (McpRuntimeState::Failed, None, Some(err.clone()));
                Err(err)
            }
        }
    }

    pub async fn stop(&self) {
        let mut running_guard = self.running.lock().await;
        if let Some(srv) = running_guard.take() {
            srv.cancel.cancel();
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), srv.join).await;
        }
        *self.state.lock() = (McpRuntimeState::Stopped, None, None);
    }

    pub async fn restart(&self) -> Result<McpRuntimeSnapshot, String> {
        self.stop().await;
        self.start().await
    }

    pub async fn regenerate_token(&self) -> Result<McpRuntimeSnapshot, String> {
        let new_tok = regenerate_token(&self.app_state.settings_store)?;
        *self.token.lock() = new_tok;
        if self.snapshot().state == McpRuntimeState::Running {
            self.restart().await
        } else {
            Ok(self.snapshot())
        }
    }

    /// Returns the raw Bearer token string for explicit copy/reveal actions.
    pub fn access_token_plain(&self) -> String {
        self.token.lock().as_str().to_string()
    }

    /// Generates ready-to-paste MCP client configuration JSON (Claude Code / Cursor / Codex).
    pub fn client_config_json(&self) -> String {
        self.build_client_config_json(self.token.lock().as_str())
    }

    /// Generates masked MCP client configuration JSON for safe on-screen preview.
    pub fn client_config_json_masked(&self) -> String {
        self.build_client_config_json("••••••••")
    }

    fn build_client_config_json(&self, token_display: &str) -> String {
        let (state, endpoint, _) = self.state.lock().clone();
        let url = if state == McpRuntimeState::Running {
            endpoint.unwrap_or_else(|| format!("http://127.0.0.1:{}/mcp", self.settings.lock().port))
        } else {
            format!("http://127.0.0.1:{}/mcp", self.settings.lock().port)
        };
        let cfg = json!({
            "mcpServers": {
                "kerminal": {
                    "type": "http",
                    "url": url,
                    "headers": {
                        "Authorization": format!("Bearer {token_display}")
                    }
                }
            }
        });
        serde_json::to_string_pretty(&cfg).unwrap_or_default()
    }
}
