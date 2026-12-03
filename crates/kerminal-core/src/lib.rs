// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

// Domain-driven modules
pub mod auth;
pub mod backup;
pub mod local_fs;
pub mod saved_command;
pub mod settings;
pub mod sftp;
pub mod ssh;
pub mod storage;
pub mod sync;
pub mod terminal;
pub mod tunnel;
pub mod updater;

// Infrastructure & internal layers
pub mod core;
pub mod database;
pub mod error;
pub mod events;
pub mod models;
pub mod services;
pub mod state;
pub mod utils;
