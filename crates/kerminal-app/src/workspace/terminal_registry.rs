// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::terminal::TerminalView;
use crate::terminal::session::TerminalSession;
use gpui::Entity;
use std::collections::HashMap;
use std::sync::Arc;

/// Persistent ownership of PTY sessions and GPUI `TerminalView` entities keyed by `tab_id`.
/// Views survive panel splits, tab drags, and route switches without losing scrollback or PTY state.
pub struct RegisteredTerminal {
    pub tab_id: String,
    pub backend_terminal_id: String,
    pub _session: Arc<TerminalSession>,
    pub view: Entity<TerminalView>,
}

#[derive(Default)]
pub struct TerminalRegistry {
    entries: HashMap<String, RegisteredTerminal>,
    by_backend_id: HashMap<String, String>,
}

impl TerminalRegistry {
    pub fn insert(&mut self, entry: RegisteredTerminal) {
        let backend_id = entry.backend_terminal_id.clone();
        let tab_id = entry.tab_id.clone();
        if let Some(old) = self.entries.insert(tab_id.clone(), entry) {
            if old.backend_terminal_id != backend_id {
                self.by_backend_id.remove(&old.backend_terminal_id);
            }
        }
        self.by_backend_id.insert(backend_id, tab_id);
    }

    pub fn get_by_tab(&self, tab_id: &str) -> Option<&RegisteredTerminal> {
        self.entries.get(tab_id)
    }

    pub fn get_by_backend(&self, backend_terminal_id: &str) -> Option<&RegisteredTerminal> {
        let tab_id = self.by_backend_id.get(backend_terminal_id)?;
        self.entries.get(tab_id)
    }

    pub fn remove_by_tab(&mut self, tab_id: &str) -> Option<RegisteredTerminal> {
        let removed = self.entries.remove(tab_id)?;
        self.by_backend_id.remove(&removed.backend_terminal_id);
        Some(removed)
    }

    pub fn drain_all(&mut self) -> Vec<RegisteredTerminal> {
        self.by_backend_id.clear();
        self.entries.drain().map(|(_, v)| v).collect()
    }
}
