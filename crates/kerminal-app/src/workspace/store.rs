// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::emitter::UiEvent;
use crate::state::{app_store, ToastKind};
use crate::workspace::layout::{
    BroadcastScope, BroadcastState, DropEdge, Panel, PanelLayout, SplitDirection, Tab, TabStatus,
};
use crate::workspace::terminal_registry::TerminalRegistry;
use gpui::{App, Context, Entity, FocusHandle, Focusable, Global};
use kerminal_core::models::terminal::profile::TerminalProfile;

pub struct WorkspaceStoreHandle(pub Entity<WorkspaceStore>);

impl Global for WorkspaceStoreHandle {}

pub fn workspace_store(cx: &App) -> Entity<WorkspaceStore> {
    cx.global::<WorkspaceStoreHandle>().0.clone()
}

/// Central reactive store managing recursive `PanelLayout`, `TerminalRegistry`,
/// `BroadcastState`, central `UiEvent` dispatching, and `TerminalProfile` CRUD.
pub struct WorkspaceStore {
    pub layout: Option<PanelLayout>,
    pub active_panel_id: Option<String>,
    pub zoomed_panel_id: Option<String>,
    pub broadcast: BroadcastState,
    pub registry: TerminalRegistry,
    pub profiles: Vec<TerminalProfile>,
    pub pending_focus_tab_id: Option<String>,
    pub(super) pending_connects: std::collections::HashMap<String, tokio::task::AbortHandle>,
    auto_reconnect_attempts: std::collections::HashMap<String, u8>,
    tab_counter: u64,
    panel_counter: u64,
    split_counter: u64,
}

impl WorkspaceStore {
    pub fn new(ui_rx: async_channel::Receiver<UiEvent>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            while let Ok(event) = ui_rx.recv().await {
                let updated = this.update(cx, |store, cx| {
                    store.handle_ui_event(event, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        let mut store = Self {
            layout: None,
            active_panel_id: None,
            zoomed_panel_id: None,
            broadcast: BroadcastState::default(),
            registry: TerminalRegistry::default(),
            profiles: Vec::new(),
            pending_focus_tab_id: None,
            pending_connects: std::collections::HashMap::new(),
            auto_reconnect_attempts: std::collections::HashMap::new(),
            tab_counter: 0,
            panel_counter: 0,
            split_counter: 0,
        };
        store.load_profiles_async(cx);
        store
    }

    pub(super) fn next_tab_id(&mut self) -> String {
        self.tab_counter += 1;
        format!("tab-{}", self.tab_counter)
    }

    pub(super) fn next_panel_id(&mut self) -> String {
        self.panel_counter += 1;
        format!("panel-{}", self.panel_counter)
    }

    pub(super) fn next_split_id(&mut self) -> String {
        self.split_counter += 1;
        format!("split-{}", self.split_counter)
    }

    fn handle_ui_event(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        match event {
            UiEvent::TitleChanged { terminal_id, title } => {
                if let Some(tab_id) = self
                    .registry
                    .get_by_backend(&terminal_id)
                    .map(|e| e.tab_id.clone())
                {
                    self.update_tab_by_id(&tab_id, |tab| {
                        if tab.profile_id.is_none() {
                            tab.title = title;
                        }
                    });
                    cx.notify();
                }
            }
            UiEvent::Latency {
                terminal_id,
                latency_ms,
            } => {
                if let Some(tab_id) = self
                    .registry
                    .get_by_backend(&terminal_id)
                    .map(|e| e.tab_id.clone())
                {
                    self.update_tab_by_id(&tab_id, |tab| {
                        tab.latency_ms = Some(latency_ms);
                    });
                    cx.notify();
                }
            }
            UiEvent::SshConnected { terminal_id } => {
                if let Some(tab_id) = self
                    .registry
                    .get_by_backend(&terminal_id)
                    .map(|e| e.tab_id.clone())
                {
                    self.auto_reconnect_attempts.remove(&tab_id);
                    self.update_tab_by_id(&tab_id, |tab| {
                        tab.status = TabStatus::Connected;
                    });
                    cx.notify();
                }
            }
            UiEvent::Exited {
                terminal_id,
                exit_code,
                reason,
            } => {
                let user_closed = reason.as_deref() == Some("user-closed");
                let msg = match (exit_code, reason) {
                    (Some(code), _) => format!("Exited ({code})"),
                    (None, Some(r)) => format!("Exited ({r})"),
                    _ => "Exited".to_string(),
                };
                if let Some((tab_id, _view)) = self
                    .registry
                    .get_by_backend(&terminal_id)
                    .map(|e| (e.tab_id.clone(), e.view.clone()))
                {
                    let ssh_panel = if !user_closed {
                        self.layout.as_ref().and_then(|l| {
                            l.find_panel_by_tab(&tab_id)
                                .and_then(|pid| l.find_panel(&pid))
                                .and_then(|p| {
                                p.tabs
                                    .iter()
                                    .find(|t| t.id == tab_id)
                                    .filter(|t| {
                                        t.ssh_profile_id.is_some() || t.ssh_config_host.is_some()
                                    })
                                    .map(|_| p.id.clone())
                            })
                        })
                    } else {
                        None
                    };

                    if let Some(panel_id) = ssh_panel {
                        let attempt = self.auto_reconnect_attempts.get(&tab_id).copied().unwrap_or(0);
                        if attempt < 3 {
                            let next_attempt = attempt + 1;
                            let delay_secs = 2u64 << (next_attempt - 1);
                            self.auto_reconnect_attempts.insert(tab_id.clone(), next_attempt);
                            let retry_msg = format!(
                                "{msg} — reconnecting in {delay_secs}s ({next_attempt}/3)..."
                            );
                            self.update_tab_by_id(&tab_id, |tab| {
                                tab.status = TabStatus::Disconnected(Some(retry_msg));
                            });
                            let tid_retry = tab_id.clone();
                            cx.spawn(async move |this, cx| {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_secs(delay_secs))
                                    .await;
                                let _ = this.update(cx, |w, cx| {
                                    let still_disconnected = w
                                        .layout
                                        .as_ref()
                                        .and_then(|l| l.find_panel(&panel_id))
                                        .and_then(|p| p.tabs.iter().find(|t| t.id == tid_retry))
                                        .is_some_and(|t| {
                                            matches!(t.status, TabStatus::Disconnected(_))
                                        });
                                    if still_disconnected {
                                        w.reconnect_tab(&panel_id, &tid_retry, cx);
                                    }
                                });
                            })
                            .detach();
                            cx.notify();
                            return;
                        }
                    }

                    self.update_tab_by_id(&tab_id, |tab| {
                        tab.status = TabStatus::Disconnected(Some(msg));
                    });
                    cx.notify();
                }
            }
            UiEvent::AuthSessionLocked { reason } => {
                if let Some(r) = reason {
                    log::info!("Auth session locked: {r}");
                }
                app_store(cx).update(cx, |s, cx| {
                    s.auth_gate = crate::state::AuthGateState::Locked;
                    s.active_modal = crate::state::ActiveModal::None;
                    s.active_drawer = crate::state::ActiveDrawer::None;
                    cx.notify();
                });
            }
            UiEvent::AuthSessionUnlocked => {
                app_store(cx).update(cx, |s, cx| {
                    s.set_auth_unlocked(cx);
                });
            }
            UiEvent::SyncDatabaseChanged | UiEvent::SyncProgress => {
                app_store(cx).update(cx, |s, cx| {
                    s.bump_settings_rev(cx);
                });
            }
            UiEvent::SftpTransferProgress | UiEvent::SftpTransferComplete => {
                app_store(cx).update(cx, |s, cx| {
                    s.bump_sftp_rev(cx);
                });
            }
            UiEvent::SftpTransferError { error } => {
                log::warn!("SFTP transfer error: {error}");
                app_store(cx).update(cx, |s, cx| {
                    s.bump_sftp_rev(cx);
                });
            }
        }
    }

    pub(super) fn update_tab_by_id(&mut self, tab_id: &str, f: impl FnOnce(&mut Tab)) {
        let Some(layout) = self.layout.as_mut() else {
            return;
        };
        if let Some(panel_id) = layout.find_panel_by_tab(tab_id) {
            if let Some(panel) = layout.find_panel_mut(&panel_id) {
                if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == tab_id) {
                    f(tab);
                }
            }
        }
    }

    pub fn select_tab(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(panel_id) {
                if panel.tabs.iter().any(|t| t.id == tab_id) {
                    panel.active_tab_id = Some(tab_id.to_string());
                    self.active_panel_id = Some(panel_id.to_string());
                    self.pending_focus_tab_id = Some(tab_id.to_string());
                    let backend_id = panel
                        .tabs
                        .iter()
                        .find(|t| t.id == tab_id)
                        .and_then(|t| t.backend_terminal_id.clone());
                    app_store(cx).update(cx, |s, cx| {
                        s.set_active_terminal_id(backend_id, cx);
                    });
                    cx.notify();
                }
            }
        }
    }

    pub fn select_tab_by_index(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(panel_id) = self.active_panel_id.clone() else {
            return;
        };
        let tab_id = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(&panel_id))
            .and_then(|p| p.tabs.get(index))
            .map(|t| t.id.clone());
        if let Some(tid) = tab_id {
            self.select_tab(&panel_id, &tid, cx);
        }
    }

    pub fn next_tab(&mut self, cx: &mut Context<Self>) {
        let Some(panel_id) = self.active_panel_id.clone() else {
            return;
        };
        let next_id = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(&panel_id))
            .and_then(|p| {
                if p.tabs.len() <= 1 {
                    return None;
                }
                let cur = p
                    .active_tab_id
                    .as_ref()
                    .and_then(|id| p.tabs.iter().position(|t| &t.id == id))
                    .unwrap_or(0);
                Some(p.tabs[(cur + 1) % p.tabs.len()].id.clone())
            });
        if let Some(tid) = next_id {
            self.select_tab(&panel_id, &tid, cx);
        }
    }

    pub fn close_tab(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        self.auto_reconnect_attempts.remove(tab_id);
        self.broadcast.selected_tab_ids.remove(tab_id);
        self.cleanup_tab_backend(tab_id, cx);

        let mut panel_empty = false;
        let mut next_active_tab: Option<String> = None;

        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(panel_id) {
                if let Some(pos) = panel.tabs.iter().position(|t| t.id == tab_id) {
                    panel.tabs.remove(pos);
                    if panel.tabs.is_empty() {
                        panel_empty = true;
                        panel.active_tab_id = None;
                    } else if panel.active_tab_id.as_deref() == Some(tab_id) {
                        let next_idx = pos.min(panel.tabs.len() - 1);
                        let next_id = panel.tabs[next_idx].id.clone();
                        panel.active_tab_id = Some(next_id.clone());
                        next_active_tab = Some(next_id);
                    }
                }
            }
        }

        if panel_empty {
            self.remove_panel_from_layout(panel_id, cx);
        } else if next_active_tab.is_some() {
            self.pending_focus_tab_id = next_active_tab;
            self.sync_active_terminal_to_app_store(cx);
        }
        cx.notify();
    }

    pub fn request_close_tab(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        let confirm_enabled = app_store(cx).read(cx).confirm_close_tab;
        let tab_info = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(panel_id))
            .and_then(|p| p.tabs.iter().find(|t| t.id == tab_id))
            .map(|t| {
                let is_ssh = t.ssh_profile_id.is_some() || t.ssh_config_host.is_some();
                (t.title.clone(), is_ssh, t.status.clone())
            });

        if confirm_enabled {
            if let Some((title, is_ssh, status)) = tab_info {
                if matches!(
                    status,
                    crate::workspace::layout::TabStatus::Connected
                        | crate::workspace::layout::TabStatus::Connecting
                ) {
                    app_store(cx).update(cx, |s, cx| {
                        s.open_close_tab_confirm_modal(
                            crate::state::PendingCloseTab {
                                panel_id: panel_id.to_string(),
                                tab_id: tab_id.to_string(),
                                title,
                                is_ssh,
                            },
                            cx,
                        );
                    });
                    return;
                }
            }
        }
        self.close_tab(panel_id, tab_id, cx);
    }

    pub fn toggle_zoom_panel(&mut self, panel_id: &str, cx: &mut Context<Self>) {
        let count = self.layout.as_ref().map(|l| l.panel_count()).unwrap_or(0);
        if count <= 1 {
            self.zoomed_panel_id = None;
            cx.notify();
            return;
        }
        if self.zoomed_panel_id.as_deref() == Some(panel_id) {
            self.zoomed_panel_id = None;
        } else {
            self.zoomed_panel_id = Some(panel_id.to_string());
            self.active_panel_id = Some(panel_id.to_string());
        }
        cx.notify();
    }

    pub fn toggle_zoom_active_panel(&mut self, cx: &mut Context<Self>) {
        if let Some(pid) = self.active_panel_id.clone() {
            self.toggle_zoom_panel(&pid, cx);
        }
    }

    pub fn set_tab_color(
        &mut self,
        panel_id: &str,
        tab_id: &str,
        color: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(panel_id) {
                if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.color = color;
                    cx.notify();
                }
            }
        }
    }

    pub fn close_active_tab(&mut self, cx: &mut Context<Self>) {
        let Some(panel_id) = self.active_panel_id.clone() else {
            return;
        };
        let active_tab = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(&panel_id))
            .and_then(|p| p.active_tab_id.clone());
        if let Some(tab_id) = active_tab {
            self.request_close_tab(&panel_id, &tab_id, cx);
        }
    }

    pub fn duplicate_tab(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        let profile = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(panel_id))
            .and_then(|p| p.tabs.iter().find(|t| t.id == tab_id))
            .and_then(|t| t.profile_id.as_ref())
            .and_then(|pid| self.profiles.iter().find(|p| &p.id == pid))
            .cloned();
        self.add_tab(Some(panel_id.to_string()), profile, cx);
    }

    pub fn close_other_tabs(&mut self, panel_id: &str, keep_tab_id: &str, cx: &mut Context<Self>) {
        let to_close: Vec<String> = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(panel_id))
            .map(|p| {
                p.tabs
                    .iter()
                    .filter(|t| t.id != keep_tab_id)
                    .map(|t| t.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        for tid in to_close {
            self.close_tab(panel_id, &tid, cx);
        }
    }

    pub fn close_tabs_to_right(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        let to_close: Vec<String> = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(panel_id))
            .and_then(|p| {
                let idx = p.tabs.iter().position(|t| t.id == tab_id)?;
                Some(p.tabs[idx + 1..].iter().map(|t| t.id.clone()).collect())
            })
            .unwrap_or_default();
        for tid in to_close {
            self.close_tab(panel_id, &tid, cx);
        }
    }

    pub fn move_tab_to_new_panel(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        let tab_count = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(panel_id))
            .map(|p| p.tabs.len())
            .unwrap_or(0);
        if tab_count <= 1 {
            return;
        }

        let new_panel_id = self.next_panel_id();
        let split_id = self.next_split_id();
        if let Some(layout) = self.layout.as_mut() {
            layout.split_panel(
                panel_id,
                SplitDirection::Horizontal,
                Panel::new(new_panel_id.clone()),
                split_id,
                false,
            );
            layout.move_tab(panel_id, tab_id, &new_panel_id, None);
        }
        if let Some(entry) = self.registry.get_by_tab(tab_id) {
            let pid = new_panel_id.clone();
            entry.view.update(cx, |v, _| v.set_panel_id(pid));
        }
        self.active_panel_id = Some(new_panel_id);
        self.pending_focus_tab_id = Some(tab_id.to_string());
        self.sync_active_terminal_to_app_store(cx);
        cx.notify();
    }

    pub fn split_panel(
        &mut self,
        panel_id: &str,
        direction: SplitDirection,
        cx: &mut Context<Self>,
    ) {
        let new_panel_id = self.next_panel_id();
        let split_id = self.next_split_id();
        let Some(layout) = self.layout.as_mut() else {
            return;
        };
        if layout.split_panel(
            panel_id,
            direction,
            Panel::new(new_panel_id.clone()),
            split_id,
            false,
        ) {
            let default_prof = self.default_profile();
            self.add_tab(Some(new_panel_id), default_prof, cx);
        }
    }

    pub fn split_panel_with_existing_tab(
        &mut self,
        target_panel_id: &str,
        source_panel_id: &str,
        tab_id: &str,
        edge: DropEdge,
        cx: &mut Context<Self>,
    ) {
        if edge == DropEdge::Center {
            self.move_tab_to_panel(source_panel_id, tab_id, target_panel_id, None, cx);
            return;
        }

        let source_tab_count = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(source_panel_id))
            .map(|p| p.tabs.len())
            .unwrap_or(0);
        if source_panel_id == target_panel_id && source_tab_count <= 1 {
            return;
        }

        let (direction, insert_before) = match edge {
            DropEdge::Left => (SplitDirection::Horizontal, true),
            DropEdge::Right => (SplitDirection::Horizontal, false),
            DropEdge::Top => (SplitDirection::Vertical, true),
            DropEdge::Bottom => (SplitDirection::Vertical, false),
            DropEdge::Center => unreachable!(),
        };

        let new_panel_id = self.next_panel_id();
        let split_id = self.next_split_id();
        if let Some(layout) = self.layout.as_mut() {
            layout.split_panel(
                target_panel_id,
                direction,
                Panel::new(new_panel_id.clone()),
                split_id,
                insert_before,
            );
            layout.move_tab(source_panel_id, tab_id, &new_panel_id, None);
        }
        if let Some(entry) = self.registry.get_by_tab(tab_id) {
            let pid = new_panel_id.clone();
            entry.view.update(cx, |v, _| v.set_panel_id(pid));
        }

        let source_empty = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(source_panel_id))
            .map(|p| p.tabs.is_empty())
            .unwrap_or(false);
        if source_empty {
            self.remove_panel_from_layout(source_panel_id, cx);
        }

        self.active_panel_id = Some(new_panel_id);
        self.pending_focus_tab_id = Some(tab_id.to_string());
        self.sync_active_terminal_to_app_store(cx);
        cx.notify();
    }

    pub fn move_tab_to_panel(
        &mut self,
        source_panel_id: &str,
        tab_id: &str,
        target_panel_id: &str,
        target_idx: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let Some(layout) = self.layout.as_mut() else {
            return;
        };
        if !layout.move_tab(source_panel_id, tab_id, target_panel_id, target_idx) {
            return;
        }
        if source_panel_id != target_panel_id {
            if let Some(entry) = self.registry.get_by_tab(tab_id) {
                let pid = target_panel_id.to_string();
                entry.view.update(cx, |v, _| v.set_panel_id(pid));
            }
            let source_empty = self
                .layout
                .as_ref()
                .and_then(|l| l.find_panel(source_panel_id))
                .map(|p| p.tabs.is_empty())
                .unwrap_or(false);
            if source_empty {
                self.remove_panel_from_layout(source_panel_id, cx);
            }
        }
        self.active_panel_id = Some(target_panel_id.to_string());
        self.pending_focus_tab_id = Some(tab_id.to_string());
        self.sync_active_terminal_to_app_store(cx);
        cx.notify();
    }

    pub fn close_panel(&mut self, panel_id: &str, cx: &mut Context<Self>) {
        let tab_ids: Vec<String> = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel(panel_id))
            .map(|p| p.tabs.iter().map(|t| t.id.clone()).collect())
            .unwrap_or_default();
        for tid in tab_ids {
            self.broadcast.selected_tab_ids.remove(&tid);
            self.cleanup_tab_backend(&tid, cx);
        }
        self.remove_panel_from_layout(panel_id, cx);
        cx.notify();
    }

    fn remove_panel_from_layout(&mut self, panel_id: &str, cx: &mut Context<Self>) {
        let Some(layout) = self.layout.take() else {
            return;
        };
        self.layout = layout.remove_panel(panel_id);
        if self.zoomed_panel_id.as_deref() == Some(panel_id) {
            self.zoomed_panel_id = None;
        }
        if let Some(next_layout) = &self.layout {
            if next_layout.panel_count() <= 1 {
                self.zoomed_panel_id = None;
            }
            if self.active_panel_id.as_deref() == Some(panel_id) {
                self.active_panel_id = next_layout.first_panel_id();
            }
            if let Some(active_pid) = &self.active_panel_id {
                if let Some(active_tid) = next_layout
                    .find_panel(active_pid)
                    .and_then(|p| p.active_tab_id.clone())
                {
                    self.pending_focus_tab_id = Some(active_tid);
                }
            }
            self.sync_active_terminal_to_app_store(cx);
        } else {
            self.active_panel_id = None;
            app_store(cx).update(cx, |s, _cx| {
                s.active_terminal_id = None;
            });
        }
    }

    pub fn resize_split(
        &mut self,
        split_id: &str,
        divider_idx: usize,
        delta_ratio: f32,
        cx: &mut Context<Self>,
    ) {
        if let Some(layout) = self.layout.as_mut() {
            if layout.resize_split(split_id, divider_idx, delta_ratio) {
                cx.notify();
            }
        }
    }

    pub fn focus_adjacent_panel(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(layout) = &self.layout else {
            return;
        };
        let current = self.active_panel_id.as_deref().unwrap_or("");
        if let Some(next_pid) = layout.adjacent_panel_id(current, forward) {
            self.active_panel_id = Some(next_pid.clone());
            if let Some(tab_id) = layout
                .find_panel(&next_pid)
                .and_then(|p| p.active_tab_id.clone())
            {
                self.pending_focus_tab_id = Some(tab_id);
            }
            self.sync_active_terminal_to_app_store(cx);
            cx.notify();
        }
    }

    pub fn set_active_panel(&mut self, panel_id: &str, cx: &mut Context<Self>) {
        if self.active_panel_id.as_deref() != Some(panel_id) {
            self.active_panel_id = Some(panel_id.to_string());
            self.sync_active_terminal_to_app_store(cx);
            cx.notify();
        }
    }

    fn sync_active_terminal_to_app_store(&self, cx: &mut Context<Self>) {
        let active_tid = self
            .active_panel_id
            .as_ref()
            .and_then(|pid| self.layout.as_ref()?.find_panel(pid))
            .and_then(|panel| {
                let active_id = panel.active_tab_id.as_ref()?;
                panel
                    .tabs
                    .iter()
                    .find(|t| &t.id == active_id)?
                    .backend_terminal_id
                    .clone()
            });
        app_store(cx).update(cx, |s, cx| {
            s.set_active_terminal_id(active_tid, cx);
        });
    }

    pub fn toggle_broadcast(&mut self, cx: &mut Context<Self>) {
        self.broadcast.is_enabled = !self.broadcast.is_enabled;
        if self.broadcast.is_enabled
            && self.broadcast.scope == BroadcastScope::Selected
            && self.broadcast.selected_tab_ids.is_empty()
        {
            if let (Some(layout), Some(pid)) = (&self.layout, &self.active_panel_id) {
                if let Some(panel) = layout.find_panel(pid) {
                    if let Some(tid) = &panel.active_tab_id {
                        self.broadcast.selected_tab_ids.insert(tid.clone());
                    }
                }
            }
        }
        let scope = self.broadcast.scope;
        let enabled = self.broadcast.is_enabled;
        let selected_count = self.broadcast.selected_tab_ids.len();
        app_store(cx).update(cx, |s, cx| {
            if enabled {
                let target_desc = match scope {
                    BroadcastScope::Selected => format!(
                        "Selected ({selected_count} tab{}) — click radio icon on tabs to include/exclude",
                        if selected_count == 1 { "" } else { "s" }
                    ),
                    BroadcastScope::Workspace => "ALL panels (active tab)".to_string(),
                    BroadcastScope::Panel => "active panel tabs".to_string(),
                };
                s.push_toast(
                    ToastKind::Warning,
                    format!("Broadcast Input ON: {target_desc}"),
                    cx,
                );
            } else {
                s.push_toast(ToastKind::Info, "Broadcast Input OFF", cx);
            }
        });
        cx.notify();
    }

    pub fn set_broadcast_scope(&mut self, scope: BroadcastScope, cx: &mut Context<Self>) {
        self.broadcast.scope = scope;
        let label = match scope {
            BroadcastScope::Selected => "Selected Tabs",
            BroadcastScope::Workspace => "Workspace (active tab per panel)",
            BroadcastScope::Panel => "Panel (all tabs in active panel)",
        };
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Info, format!("Broadcast scope: {label}"), cx);
        });
        cx.notify();
    }

    pub fn toggle_tab_broadcast(&mut self, tab_id: &str, cx: &mut Context<Self>) {
        self.broadcast.scope = BroadcastScope::Selected;
        if !self.broadcast.selected_tab_ids.remove(tab_id) {
            self.broadcast.selected_tab_ids.insert(tab_id.to_string());
            if !self.broadcast.is_enabled {
                self.broadcast.is_enabled = true;
            }
        }
        cx.notify();
    }

    pub fn select_all_tabs_for_broadcast(&mut self, cx: &mut Context<Self>) {
        self.broadcast.scope = BroadcastScope::Selected;
        self.broadcast.is_enabled = true;
        if let Some(layout) = &self.layout {
            for panel in layout.collect_all_panels() {
                for tab in &panel.tabs {
                    self.broadcast.selected_tab_ids.insert(tab.id.clone());
                }
            }
        }
        let count = self.broadcast.selected_tab_ids.len();
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(
                ToastKind::Info,
                format!("Broadcast: selected all {count} tab(s)"),
                cx,
            );
        });
        cx.notify();
    }

    pub fn clear_broadcast_selection(&mut self, cx: &mut Context<Self>) {
        self.broadcast.selected_tab_ids.clear();
        self.broadcast.is_enabled = false;
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Info, "Broadcast selection cleared", cx);
        });
        cx.notify();
    }

    pub fn resolve_broadcast_targets(&self, active_terminal_id: &str) -> Vec<String> {
        let Some(layout) = &self.layout else {
            return vec![active_terminal_id.to_string()];
        };
        let active_panel = self.active_panel_id.as_deref().unwrap_or("");
        self.broadcast
            .resolve_target_terminal_ids(layout, active_panel, active_terminal_id)
    }

    pub fn active_terminal_focus_handle(&self, cx: &App) -> Option<FocusHandle> {
        let pid = self.active_panel_id.as_ref()?;
        let panel = self.layout.as_ref()?.find_panel(pid)?;
        let tab_id = panel.active_tab_id.as_ref()?;
        let entry = self.registry.get_by_tab(tab_id)?;
        Some(entry.view.read(cx).focus_handle(cx))
    }
}
