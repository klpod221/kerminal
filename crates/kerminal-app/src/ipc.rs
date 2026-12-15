// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local IPC server wrapper; protocol & client live in `kerminal-cli`.

pub mod server;

pub use kerminal_cli::ipc::*;
