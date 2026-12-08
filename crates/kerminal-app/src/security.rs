// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod dangerous_commands;

pub use dangerous_commands::{
    detect_dangerous_command, split_lines_inclusive, CommandLineBuffer, DangerousCommandPattern,
    Severity,
};
