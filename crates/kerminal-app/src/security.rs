// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod dangerous_commands;
pub mod secret_scanner;

pub use dangerous_commands::{
    detect_dangerous_command, CommandLineBuffer, DangerousCommandPattern, Severity,
};
#[allow(unused_imports)]
pub use secret_scanner::{mask_secrets, scan_for_secrets, SecretFinding};
