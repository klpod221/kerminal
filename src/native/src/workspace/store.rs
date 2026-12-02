// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::emitter::UiEvent;
use crate::components::terminal::TerminalView;
use crate::state::{app_store, ActiveView, PendingSshHostKey, ToastKind};
use crate::terminal::session::{PtyWriteCallback, TerminalSession};
use crate::workspace::layout::{
    BroadcastScope, BroadcastState, DropEdge, Panel, PanelLayout, SplitDirection, Tab, TabStatus,
};
use crate::workspace::terminal_registry::{RegisteredTerminal, TerminalRegistry};
use gpui::{App, AppContext, Context, Entity, FocusHandle, Focusable, Global};
use kerminal_core::models::ssh::{SSHConfigHost, SSHProfile};
use kerminal_core::models::terminal::profile::{
    CreateTerminalProfileRequest, TerminalProfile, UpdateTerminalProfileRequest,
};
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, TerminalConfig, TerminalType, WriteTerminalRequest,
};
use std::sync::{Arc, OnceLock};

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
    pub broadcast: BroadcastState,
    pub registry: TerminalRegistry,
    pub profiles: Vec<TerminalProfile>,
    pub pending_focus_tab_id: Option<String>,
    tab_counter: u64,
    panel_counter: u64,
    split_counter: u64,
}

impl WorkspaceStore {
    pub fn new(ui_rx: async_channel::Receiver<UiEvent>, cx: &mut Context<Self>) -> Self {
        // Single central UiEvent loop preventing MPMC contention across tabs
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
            broadcast: BroadcastState::default(),
            registry: TerminalRegistry::default(),
            profiles: Vec::new(),
            pending_focus_tab_id: None,
            tab_counter: 0,
            panel_counter: 0,
            split_counter: 0,
        };
        store.load_profiles_sync(cx);
        store
    }

    fn next_tab_id(&mut self) -> String {
        self.tab_counter += 1;
        format!("tab-{}", self.tab_counter)
    }

    fn next_panel_id(&mut self) -> String {
        self.panel_counter += 1;
        format!("panel-{}", self.panel_counter)
    }

    fn next_split_id(&mut self) -> String {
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
                let msg = match (exit_code, reason) {
                    (Some(code), _) => format!("Exited ({code})"),
                    (None, Some(r)) => format!("Exited ({r})"),
                    _ => "Exited".to_string(),
                };
                if let Some((tab_id, view)) = self
                    .registry
                    .get_by_backend(&terminal_id)
                    .map(|e| (e.tab_id.clone(), e.view.clone()))
                {
                    self.update_tab_by_id(&tab_id, |tab| {
                        tab.status = TabStatus::Disconnected(Some(msg.clone()));
                    });
                    view.update(cx, |v, cx| v.mark_disconnected(msg, cx));
                    cx.notify();
                }
            }
        }
    }

    fn update_tab_by_id(&mut self, tab_id: &str, f: impl FnOnce(&mut Tab)) {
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

    pub fn default_profile(&self) -> Option<TerminalProfile> {
        self.profiles.iter().find(|p| p.is_default).cloned()
    }

    pub fn ensure_initial_tab(&mut self, cx: &mut Context<Self>) {
        if self.layout.is_some() {
            return;
        }
        let default_prof = self.default_profile();
        self.add_tab(None, default_prof, cx);
    }

    pub fn add_tab(
        &mut self,
        target_panel_id: Option<String>,
        profile: Option<TerminalProfile>,
        cx: &mut Context<Self>,
    ) {
        let panel_id = target_panel_id
            .or_else(|| self.active_panel_id.clone())
            .unwrap_or_else(|| {
                let id = self.next_panel_id();
                self.layout = Some(PanelLayout::Panel(Panel::new(id.clone())));
                self.active_panel_id = Some(id.clone());
                id
            });

        if self.layout.is_none() {
            self.layout = Some(PanelLayout::Panel(Panel::new(panel_id.clone())));
            self.active_panel_id = Some(panel_id.clone());
        }

        let (app_state, tokio_rt, emitter) = {
            let store = app_store(cx).read(cx);
            (
                store.app_state.clone(),
                store.tokio_rt.clone(),
                store.emitter.clone(),
            )
        };

        let title = profile
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Local Terminal".to_string());

        let request = CreateTerminalRequest {
            config: TerminalConfig {
                terminal_type: TerminalType::Local,
                local_config: Some(LocalConfig::default()),
                ssh_profile_id: None,
                terminal_profile_id: profile.as_ref().map(|p| p.id.clone()),
                ssh_config_host: None,
                ssh_config_password: None,
            },
            title: Some(title.clone()),
        };

        let created = match tokio_rt.block_on(
            app_state
                .terminal_manager
                .create_terminal(request, Some(emitter.clone())),
        ) {
            Ok(res) => res,
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Error,
                        format!("Failed to start terminal: {err}"),
                        cx,
                    );
                });
                return;
            }
        };

        let backend_tid = created.terminal_id;
        let (wakeup_tx, wakeup_rx) = async_channel::bounded::<()>(1);
        let pty_write_cell: Arc<OnceLock<PtyWriteCallback>> = Arc::new(OnceLock::new());
        let tm_for_write = app_state.terminal_manager.clone();
        let rt_for_write = tokio_rt.clone();
        let tid_for_write = backend_tid.clone();
        let _ = pty_write_cell.set(Arc::new(move |text: String| {
            let manager = tm_for_write.clone();
            let tid = tid_for_write.clone();
            rt_for_write.spawn(async move {
                let _ = manager
                    .write_to_terminal(WriteTerminalRequest {
                        terminal_id: tid,
                        data: text,
                    })
                    .await;
            });
        }));
        let pty_write_cb = pty_write_cell.get().expect("pty_write_cb").clone();
        let session = TerminalSession::new(80, 24, wakeup_tx, pty_write_cb);
        emitter.register_session(backend_tid.clone(), session.clone());

        let tab_id = self.next_tab_id();
        let view = cx.new(|cx| {
            TerminalView::new(
                backend_tid.clone(),
                panel_id.clone(),
                session.clone(),
                app_state.terminal_manager.clone(),
                tokio_rt.clone(),
                wakeup_rx,
                cx,
            )
        });

        self.registry.insert(RegisteredTerminal {
            tab_id: tab_id.clone(),
            backend_terminal_id: backend_tid.clone(),
            session,
            view,
        });

        let tab = Tab {
            id: tab_id.clone(),
            title,
            color: profile.as_ref().and_then(|p| p.color.clone()),
            profile_id: profile.as_ref().map(|p| p.id.clone()),
            ssh_profile_id: None,
            ssh_config_host: None,
            backend_terminal_id: Some(backend_tid.clone()),
            status: TabStatus::Connected,
            latency_ms: None,
        };

        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(&panel_id) {
                panel.tabs.push(tab);
                panel.active_tab_id = Some(tab_id.clone());
            }
        }

        self.active_panel_id = Some(panel_id);
        self.pending_focus_tab_id = Some(tab_id);
        app_store(cx).update(cx, |s, cx| {
            s.active_terminal_id = Some(backend_tid);
            s.set_active_view(ActiveView::Workspace, cx);
        });
        cx.notify();
    }

    pub fn add_ssh_tab(&mut self, profile: SSHProfile, cx: &mut Context<Self>) {
        let title = profile.display_name();
        let color = profile.color.clone();
        let ssh_profile_id = Some(profile.base.id.clone());
        let profile_id = profile.base.id.clone();
        let host = profile.host.clone();
        let port = profile.port;

        let (app_state, tokio_rt, emitter) = {
            let store = app_store(cx).read(cx);
            (
                store.app_state.clone(),
                store.tokio_rt.clone(),
                store.emitter.clone(),
            )
        };

        let (panel_id, tab_id) = self.insert_connecting_tab(
            title,
            color,
            ssh_profile_id,
            None,
            cx,
        );

        let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let ssh_svc = app_state.ssh_service.clone();
        let em = emitter.clone();
        tokio_rt.spawn(async move {
            let out = tm
                .create_ssh_terminal(&ssh_svc, profile_id, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });

        self.attach_async_terminal(
            panel_id,
            tab_id,
            res_rx,
            host,
            port,
            Some(profile),
            None,
            cx,
        );
    }

    pub fn add_ssh_config_tab(
        &mut self,
        host: SSHConfigHost,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let title = host.name.clone();
        let host_name = host.name.clone();
        let target_host = host.hostname.clone();
        let target_port = host.port;

        let (app_state, tokio_rt, emitter) = {
            let store = app_store(cx).read(cx);
            (
                store.app_state.clone(),
                store.tokio_rt.clone(),
                store.emitter.clone(),
            )
        };

        let (panel_id, tab_id) = self.insert_connecting_tab(
            title,
            None,
            None,
            Some(host_name.clone()),
            cx,
        );

        let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let em = emitter.clone();
        let pw_for_task = password.clone();
        tokio_rt.spawn(async move {
            let out = tm
                .create_ssh_config_terminal(host_name.clone(), Some(host_name), pw_for_task, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });

        self.attach_async_terminal(
            panel_id,
            tab_id,
            res_rx,
            target_host,
            target_port,
            None,
            Some((host, password)),
            cx,
        );
    }

    fn insert_connecting_tab(
        &mut self,
        title: String,
        color: Option<String>,
        ssh_profile_id: Option<String>,
        ssh_config_host: Option<String>,
        cx: &mut Context<Self>,
    ) -> (String, String) {
        let panel_id = self.active_panel_id.clone().unwrap_or_else(|| {
            let id = self.next_panel_id();
            self.layout = Some(PanelLayout::Panel(Panel::new(id.clone())));
            self.active_panel_id = Some(id.clone());
            id
        });
        if self.layout.is_none() {
            self.layout = Some(PanelLayout::Panel(Panel::new(panel_id.clone())));
            self.active_panel_id = Some(panel_id.clone());
        }

        let tab_id = self.next_tab_id();
        let tab = Tab {
            id: tab_id.clone(),
            title,
            color,
            profile_id: None,
            ssh_profile_id,
            ssh_config_host,
            backend_terminal_id: None,
            status: TabStatus::Connecting,
            latency_ms: None,
        };

        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(&panel_id) {
                panel.tabs.push(tab);
                panel.active_tab_id = Some(tab_id.clone());
            }
        }

        self.active_panel_id = Some(panel_id.clone());
        app_store(cx).update(cx, |s, cx| {
            s.set_active_view(ActiveView::Workspace, cx);
        });
        cx.notify();
        (panel_id, tab_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn attach_async_terminal(
        &self,
        panel_id: String,
        tab_id: String,
        res_rx: async_channel::Receiver<Result<String, String>>,
        host: String,
        port: u16,
        retry_profile: Option<SSHProfile>,
        retry_config_host: Option<(SSHConfigHost, Option<String>)>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let Ok(result) = res_rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |store, cx| match result {
                Ok(backend_tid) => {
                    let (app_state, tokio_rt, emitter) = {
                        let s = app_store(cx).read(cx);
                        (s.app_state.clone(), s.tokio_rt.clone(), s.emitter.clone())
                    };
                    let (wakeup_tx, wakeup_rx) = async_channel::bounded::<()>(1);
                    let pty_write_cell: Arc<OnceLock<PtyWriteCallback>> = Arc::new(OnceLock::new());
                    let tm_for_write = app_state.terminal_manager.clone();
                    let rt_for_write = tokio_rt.clone();
                    let tid_for_write = backend_tid.clone();
                    let _ = pty_write_cell.set(Arc::new(move |text: String| {
                        let manager = tm_for_write.clone();
                        let tid = tid_for_write.clone();
                        rt_for_write.spawn(async move {
                            let _ = manager
                                .write_to_terminal(WriteTerminalRequest {
                                    terminal_id: tid,
                                    data: text,
                                })
                                .await;
                        });
                    }));
                    let pty_write_cb = pty_write_cell.get().expect("pty_write_cb").clone();
                    let session = TerminalSession::new(80, 24, wakeup_tx, pty_write_cb);
                    emitter.register_session(backend_tid.clone(), session.clone());

                    let view = cx.new(|cx| {
                        TerminalView::new(
                            backend_tid.clone(),
                            panel_id.clone(),
                            session.clone(),
                            app_state.terminal_manager.clone(),
                            tokio_rt.clone(),
                            wakeup_rx,
                            cx,
                        )
                    });

                    store.registry.insert(RegisteredTerminal {
                        tab_id: tab_id.clone(),
                        backend_terminal_id: backend_tid.clone(),
                        session,
                        view,
                    });

                    store.update_tab_by_id(&tab_id, |tab| {
                        tab.backend_terminal_id = Some(backend_tid.clone());
                        tab.status = TabStatus::Connected;
                    });
                    store.pending_focus_tab_id = Some(tab_id);
                    app_store(cx).update(cx, |s, cx| {
                        s.set_active_terminal_id(Some(backend_tid), cx);
                    });
                    cx.notify();
                }
                Err(err) => {
                    let lower = err.to_lowercase();
                    if lower.contains("unknown server key") || lower.contains("host key") {
                        let rt = app_store(cx).read(cx).tokio_rt.clone();
                        let h = host.clone();
                        if let Ok(inspection) = rt.block_on(
                            kerminal_core::core::ssh_host_key::inspect_host_key(&h, port, None),
                        ) {
                            store.close_tab(&panel_id, &tab_id, cx);
                            app_store(cx).update(cx, |s, cx| {
                                s.open_ssh_host_key_modal(
                                    PendingSshHostKey {
                                        host,
                                        port,
                                        inspection,
                                        retry_profile,
                                        retry_config_host,
                                    },
                                    cx,
                                );
                            });
                            return;
                        }
                    }
                    store.update_tab_by_id(&tab_id, |tab| {
                        tab.status = TabStatus::Error(err.clone());
                    });
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("SSH connection failed: {err}"), cx);
                    });
                    cx.notify();
                }
            });
        })
        .detach();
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
        } else if let Some(next_id) = next_active_tab {
            self.pending_focus_tab_id = Some(next_id.clone());
            self.sync_active_terminal_to_app_store(cx);
        }
        cx.notify();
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
            self.close_tab(&panel_id, &tab_id, cx);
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
        if let Some(next_layout) = &self.layout {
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
            app_store(cx).update(cx, |s, cx| {
                s.active_terminal_id = None;
                s.set_active_view(ActiveView::Dashboard, cx);
            });
        }
    }

    fn cleanup_tab_backend(&mut self, tab_id: &str, cx: &mut Context<Self>) {
        if let Some(entry) = self.registry.remove_by_tab(tab_id) {
            let store = app_store(cx).read(cx);
            let emitter = store.emitter.clone();
            let manager = store.app_state.terminal_manager.clone();
            let rt = store.tokio_rt.clone();
            let tid = entry.backend_terminal_id;
            emitter.unregister_session(&tid);
            rt.spawn(async move {
                let _ = manager.close_terminal(tid).await;
            });
        }
    }

    pub fn close_all_terminals(&mut self, cx: &App) {
        let entries = self.registry.drain_all();
        if entries.is_empty() {
            return;
        }
        let store = app_store(cx).read(cx);
        let emitter = store.emitter.clone();
        let manager = store.app_state.terminal_manager.clone();
        let rt = store.tokio_rt.clone();
        for entry in entries {
            emitter.unregister_session(&entry.backend_terminal_id);
            let m = manager.clone();
            let tid = entry.backend_terminal_id;
            let _ = rt.block_on(m.close_terminal(tid));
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

    #[allow(dead_code)]
    pub fn set_active_panel_by_terminal(&mut self, backend_tid: &str, cx: &mut Context<Self>) {
        let Some(tab_id) = self
            .registry
            .get_by_backend(backend_tid)
            .map(|e| e.tab_id.clone())
        else {
            return;
        };
        let Some(panel_id) = self
            .layout
            .as_ref()
            .and_then(|l| l.find_panel_by_tab(&tab_id))
        else {
            return;
        };
        self.set_active_panel(&panel_id, cx);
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
        let scope = self.broadcast.scope;
        let enabled = self.broadcast.is_enabled;
        app_store(cx).update(cx, |s, cx| {
            if enabled {
                let target_desc = match scope {
                    BroadcastScope::Workspace => "ALL panels",
                    BroadcastScope::Panel => "active panel tabs",
                };
                s.push_toast(
                    ToastKind::Warning,
                    format!("Broadcast Input ON: sending keys to {target_desc}"),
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
            BroadcastScope::Workspace => "Workspace (active tab per panel)",
            BroadcastScope::Panel => "Panel (all tabs in active panel)",
        };
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Info, format!("Broadcast scope: {label}"), cx);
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

    pub fn load_profiles_sync(&mut self, cx: &App) {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        if let Ok(list) = tokio_rt.block_on(async {
            let db = app_state.database_service.lock().await;
            db.list_terminal_profiles().await
        }) {
            self.profiles = list;
        }
    }

    pub fn create_profile(
        &mut self,
        request: CreateTerminalProfileRequest,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt
            .block_on(async {
                let db = app_state.database_service.lock().await;
                db.create_terminal_profile(request).await
            })
            .map_err(|e| e.to_string())?;
        self.load_profiles_sync(cx);
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Success, "Terminal profile created", cx);
        });
        cx.notify();
        Ok(())
    }

    pub fn update_profile(
        &mut self,
        id: &str,
        request: UpdateTerminalProfileRequest,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt
            .block_on(async {
                let db = app_state.database_service.lock().await;
                db.update_terminal_profile(id, request).await
            })
            .map_err(|e| e.to_string())?;
        self.load_profiles_sync(cx);
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Success, "Terminal profile updated", cx);
        });
        cx.notify();
        Ok(())
    }

    pub fn delete_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        if let Err(err) = tokio_rt.block_on(async {
            let db = app_state.database_service.lock().await;
            db.delete_terminal_profile(id).await
        }) {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
            });
            return;
        }
        self.load_profiles_sync(cx);
        app_store(cx).update(cx, |s, cx| {
            s.push_toast(ToastKind::Info, "Terminal profile deleted", cx);
        });
        cx.notify();
    }

    pub fn toggle_default_profile(&mut self, id: &str, is_currently_default: bool, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        let res = tokio_rt.block_on(async {
            let db = app_state.database_service.lock().await;
            if is_currently_default {
                db.clear_default_terminal_profile().await
            } else {
                db.set_default_terminal_profile(id).await
            }
        });
        if let Err(err) = res {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, format!("Failed to update default: {err}"), cx);
            });
            return;
        }
        self.load_profiles_sync(cx);
        cx.notify();
    }
}
