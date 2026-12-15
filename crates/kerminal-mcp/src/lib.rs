// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod auth;
pub mod output_buffer;
pub mod protocol;
pub mod runtime;
pub mod tools;
pub mod transport;

pub use auth::{load_or_create_token, regenerate_token, validate_origin, McpAccessToken};
pub use output_buffer::{McpBufferEmitter, McpOutputBuffer};
pub use protocol::{McpContext, McpHandler, MCP_PROTOCOL_VERSION};
pub use runtime::{
    McpRuntimeController, McpRuntimeSnapshot, McpRuntimeState, McpServerSettings, DEFAULT_MCP_PORT,
};
pub use transport::http::start_http_server;
pub use transport::stdio::serve_stdio;
