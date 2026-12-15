// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::output_buffer::McpOutputBuffer;
use crate::tools;
use kerminal_core::events::CoreEventEmitter;
use kerminal_core::state::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

pub const PARSE_ERROR: i32 = -32700;
pub const INVALID_REQUEST: i32 = -32600;
pub const METHOD_NOT_FOUND: i32 = -32601;
pub const INVALID_PARAMS: i32 = -32602;
pub const INTERNAL_ERROR: i32 = -32603;

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl JsonRpcResponse {
    pub fn ok(id: Option<Value>, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Option<Value>, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDefinition {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolContent {
    #[serde(rename = "type")]
    pub content_type: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallResult {
    pub content: Vec<ToolContent>,
    pub is_error: bool,
}

impl ToolCallResult {
    pub fn ok_text(text: String) -> Self {
        Self {
            content: vec![ToolContent {
                content_type: "text",
                text,
            }],
            is_error: false,
        }
    }

    pub fn ok_json(value: Value) -> Self {
        let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
        Self::ok_text(text)
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            content: vec![ToolContent {
                content_type: "text",
                text: message.into(),
            }],
            is_error: true,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallToolParams {
    name: String,
    #[serde(default)]
    arguments: Option<Value>,
}

/// Shared runtime dependencies exposed to MCP tool handlers.
pub struct McpContext {
    pub app_state: Arc<AppState>,
    pub output_buffer: Arc<McpOutputBuffer>,
    pub emitter: Arc<dyn CoreEventEmitter>,
    pub enable_management_tools: Arc<AtomicBool>,
}

impl McpContext {
    pub fn management_enabled(&self) -> bool {
        self.enable_management_tools.load(Ordering::Acquire)
    }
}

/// Stateless MCP JSON-RPC 2.0 dispatcher over `McpContext`.
pub struct McpHandler {
    ctx: Arc<McpContext>,
}

impl McpHandler {
    pub fn new(ctx: Arc<McpContext>) -> Self {
        Self { ctx }
    }

    pub fn context(&self) -> &Arc<McpContext> {
        &self.ctx
    }

    /// Processes a single JSON-RPC request string. Returns `None` for notifications.
    pub async fn handle_json(&self, raw: &str) -> Option<JsonRpcResponse> {
        let req: JsonRpcRequest = match serde_json::from_str(raw) {
            Ok(r) => r,
            Err(e) => {
                return Some(JsonRpcResponse::err(
                    None,
                    PARSE_ERROR,
                    format!("Invalid JSON: {e}"),
                ))
            }
        };

        if req.jsonrpc != "2.0" {
            return Some(JsonRpcResponse::err(
                req.id,
                INVALID_REQUEST,
                "jsonrpc must be '2.0'",
            ));
        }

        // Notifications have no `id` and must not produce a response.
        if req.id.is_none() || req.method.starts_with("notifications/") {
            return None;
        }

        let id = req.id;
        match req.method.as_str() {
            "initialize" => Some(JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "kerminal-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )),
            "ping" => Some(JsonRpcResponse::ok(id, json!({}))),
            "tools/list" => {
                let defs = tools::tool_definitions(self.ctx.management_enabled());
                Some(JsonRpcResponse::ok(id, json!({ "tools": defs })))
            }
            "tools/call" => {
                let Some(params_val) = req.params else {
                    return Some(JsonRpcResponse::err(id, INVALID_PARAMS, "Missing params"));
                };
                let params: CallToolParams = match serde_json::from_value(params_val) {
                    Ok(p) => p,
                    Err(e) => {
                        return Some(JsonRpcResponse::err(
                            id,
                            INVALID_PARAMS,
                            format!("Invalid tools/call params: {e}"),
                        ))
                    }
                };
                let args = params.arguments.unwrap_or_else(|| json!({}));
                if tools::is_management_tool(&params.name) && !self.ctx.management_enabled() {
                    let res = ToolCallResult::err(format!(
                        "Management tool '{}' is disabled. Enable management tools in MCP Settings or pass --management-tools.",
                        params.name
                    ));
                    return Some(JsonRpcResponse::ok(
                        id,
                        serde_json::to_value(res).unwrap_or_default(),
                    ));
                }

                let res = tools::dispatch(&self.ctx, &params.name, args).await;
                match serde_json::to_value(res) {
                    Ok(v) => Some(JsonRpcResponse::ok(id, v)),
                    Err(e) => Some(JsonRpcResponse::err(
                        id,
                        INTERNAL_ERROR,
                        format!("Failed to serialize tool result: {e}"),
                    )),
                }
            }
            other => Some(JsonRpcResponse::err(
                id,
                METHOD_NOT_FOUND,
                format!("Method not found: {other}"),
            )),
        }
    }
}
