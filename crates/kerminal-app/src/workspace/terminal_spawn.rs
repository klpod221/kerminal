// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::terminal::TerminalView;
use crate::state::{app_store, ActiveView, PendingSshHostKey, ToastKind};
use crate::terminal::session::{PtyWriteCallback, TerminalSession};
use crate::workspace::layout::{Panel, PanelLayout, Tab, TabStatus};
use crate::workspace::store::WorkspaceStore;
use crate::workspace::terminal_registry::RegisteredTerminal;
use gpui::{App, AppContext, Context};
use kerminal_core::core::ssh_host_key::inspect_host_key;
use kerminal_core::models::ssh::{SSHConfigHost, SSHProfile};
use kerminal_core::models::terminal::profile::TerminalProfile;
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, TerminalConfig, TerminalType, WriteTerminalRequest,
};
use std::sync::{Arc, OnceLock};

impl WorkspaceStore {
    pub fn ensure_initial_tab(&mut self, cx: &mut Context<Self>) {
        if self.layout.is_some() {
            return;
        }
        if let Some(opts) = self.pending_startup_launch.take() {
            if opts.cwd.is_some() || opts.command.is_some() || opts.title.is_some() {
                self.add_local_tab_with_options(opts.cwd, opts.command, opts.title, cx);
                return;
            }
        }
        let default_prof = self.default_profile();
        self.add_tab(None, default_prof, cx);
    }

    pub fn add_local_tab_with_options(
        &mut self,
        cwd: Option<String>,
        command: Option<String>,
        title: Option<String>,
        cx: &mut Context<Self>,
    ) {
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

        let (app_state, tokio_rt, emitter) = {
            let store = app_store(cx).read(cx);
            (
                store.app_state.clone(),
                store.tokio_rt.clone(),
                store.emitter.clone(),
            )
        };

        let resolved_title = title.unwrap_or_else(|| {
            cwd.as_deref()
                .and_then(|p| std::path::Path::new(p).file_name())
                .and_then(|n| n.to_str())
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| "Local Terminal".to_string())
        });

        let request = CreateTerminalRequest {
            config: TerminalConfig {
                terminal_type: TerminalType::Local,
                local_config: Some(LocalConfig {
                    working_dir: cwd,
                    command,
                    exit_on_command_end: false,
                    ..Default::default()
                }),
                ssh_profile_id: None,
                terminal_profile_id: None,
                ssh_config_host: None,
                ssh_config_password: None,
            },
            title: Some(resolved_title.clone()),
        };

        let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let em = emitter.clone();
        let handle = tokio_rt.spawn(async move {
            let out = tm
                .create_terminal(request, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });

        let tab_id = self.next_tab_id();
        self.pending_connects
            .insert(tab_id.clone(), handle.abort_handle());

        let tab = Tab {
            id: tab_id.clone(),
            title: resolved_title.clone(),
            color: None,
            profile_id: None,
            ssh_profile_id: None,
            ssh_config_host: None,
            backend_terminal_id: None,
            status: TabStatus::Connecting,
            latency_ms: None,
        };

        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(&panel_id) {
                panel.tabs.push(tab);
                panel.active_tab_id = Some(tab_id.clone());
                self.active_panel_id = Some(panel_id.clone());
            }
        }
        self.pending_focus_tab_id = Some(tab_id.clone());
        app_store(cx).update(cx, |s, cx| {
            s.set_active_view(ActiveView::Workspace, cx);
        });
        cx.notify();

        self.attach_async_terminal(panel_id, tab_id, res_rx, resolved_title, 0, None, None, cx);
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

        let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let em = emitter.clone();
        let handle = tokio_rt.spawn(async move {
            let out = tm
                .create_terminal(request, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });

        let tab_id = self.next_tab_id();
        self.pending_connects
            .insert(tab_id.clone(), handle.abort_handle());

        let tab = Tab {
            id: tab_id.clone(),
            title: title.clone(),
            color: profile.as_ref().and_then(|p| p.color.clone()),
            profile_id: profile.as_ref().map(|p| p.id.clone()),
            ssh_profile_id: None,
            ssh_config_host: None,
            backend_terminal_id: None,
            status: TabStatus::Connecting,
            latency_ms: None,
        };

        if let Some(layout) = self.layout.as_mut() {
            if let Some(panel) = layout.find_panel_mut(&panel_id) {
                panel.tabs.push(tab);
                panel.active_tab_id = Some(tab_id.clone());
                self.active_panel_id = Some(panel_id.clone());
            }
        }
        self.pending_focus_tab_id = Some(tab_id.clone());
        app_store(cx).update(cx, |s, cx| {
            s.set_active_view(ActiveView::Workspace, cx);
        });
        cx.notify();

        self.attach_async_terminal(panel_id, tab_id, res_rx, title, 0, None, None, cx);
    }

    pub fn add_ssh_tab(&mut self, profile: SSHProfile, cx: &mut Context<Self>) {
        self.add_ssh_tab_in(None, profile, cx);
    }

    pub fn add_ssh_tab_in(
        &mut self,
        target_panel_id: Option<String>,
        profile: SSHProfile,
        cx: &mut Context<Self>,
    ) {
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

        let (panel_id, tab_id) =
            self.insert_connecting_tab(target_panel_id, title, color, ssh_profile_id, None, cx);

        let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let ssh_svc = app_state.ssh_service.clone();
        let em = emitter.clone();
        let handle = tokio_rt.spawn(async move {
            let out = tm
                .create_ssh_terminal(&ssh_svc, profile_id, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });
        self.pending_connects
            .insert(tab_id.clone(), handle.abort_handle());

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
        self.add_ssh_config_tab_in(None, host, password, cx);
    }

    pub fn add_ssh_config_tab_in(
        &mut self,
        target_panel_id: Option<String>,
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
            target_panel_id,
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
        let handle = tokio_rt.spawn(async move {
            let out = tm
                .create_ssh_config_terminal(
                    host_name.clone(),
                    Some(host_name),
                    pw_for_task,
                    Some(em),
                )
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });
        self.pending_connects
            .insert(tab_id.clone(), handle.abort_handle());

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

    /// Opens a new connected tab for the same SSH target (saved profile or `~/.ssh/config` host).
    pub fn duplicate_tab_connection(
        &mut self,
        panel_id: &str,
        tab_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some((ssh_profile_id, ssh_config_host, backend_terminal_id)) =
            self.layout.as_ref().and_then(|layout| {
                layout.find_panel(panel_id).and_then(|panel| {
                    panel.tabs.iter().find(|t| t.id == tab_id).map(|t| {
                        (
                            t.ssh_profile_id.clone(),
                            t.ssh_config_host.clone(),
                            t.backend_terminal_id.clone(),
                        )
                    })
                })
            })
        else {
            return;
        };

        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        let target_panel_id = Some(panel_id.to_string());

        if let Some(profile_id) = ssh_profile_id {
            let (tx, rx) = async_channel::bounded::<Option<SSHProfile>>(1);
            let ssh_svc = app_state.ssh_service.clone();
            tokio_rt.spawn(async move {
                let profile = ssh_svc.get_ssh_profile(&profile_id).await.ok();
                let _ = tx.send(profile).await;
            });
            cx.spawn(async move |this, cx| {
                let Ok(profile) = rx.recv().await else {
                    return;
                };
                let _ = this.update(cx, |workspace, cx| {
                    if let Some(profile) = profile {
                        workspace.add_ssh_tab_in(target_panel_id, profile, cx);
                    } else {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, "SSH profile not found", cx);
                        });
                    }
                });
            })
            .detach();
            return;
        }

        if let Some(host_name) = ssh_config_host {
            let host_name_lookup = host_name.clone();
            let (tx, rx) = async_channel::bounded::<(Option<SSHConfigHost>, Option<String>)>(1);
            let tm = app_state.terminal_manager.clone();
            tokio_rt.spawn(async move {
                let mut host = None;
                let mut password = None;
                if let Some(terminal_id) = backend_terminal_id {
                    if let Ok(info) = tm.get_terminal_info(terminal_id).await {
                        host = info.config.ssh_config_host;
                        password = info.config.ssh_config_password;
                    }
                }
                if host.is_none() {
                    if let Ok(hosts) = kerminal_core::ssh::parse_ssh_config(None).await {
                        host = hosts.into_iter().find(|h| h.name == host_name_lookup);
                    }
                }
                let _ = tx.send((host, password)).await;
            });
            cx.spawn(async move |this, cx| {
                let Ok((host, password)) = rx.recv().await else {
                    return;
                };
                let _ = this.update(cx, |workspace, cx| match host {
                    Some(host) => {
                        if host.requires_password() && password.is_none() {
                            app_store(cx).update(cx, |s, cx| {
                                s.open_ssh_config_password(host, cx);
                            });
                        } else {
                            workspace.add_ssh_config_tab_in(target_panel_id, host, password, cx);
                        }
                    }
                    None => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Error,
                                format!("SSH host '{host_name}' not found in SSH config"),
                                cx,
                            );
                        });
                    }
                });
            })
            .detach();
        }
    }

    fn insert_connecting_tab(
        &mut self,
        target_panel_id: Option<String>,
        title: String,
        color: Option<String>,
        ssh_profile_id: Option<String>,
        ssh_config_host: Option<String>,
        cx: &mut Context<Self>,
    ) -> (String, String) {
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

    fn register_terminal_session(
        &mut self,
        panel_id: &str,
        tab_id: &str,
        backend_tid: &str,
        cx: &mut Context<Self>,
    ) {
        let (app_state, tokio_rt, emitter) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone(), s.emitter.clone())
        };
        let (wakeup_tx, wakeup_rx) = async_channel::bounded::<()>(1);
        let pty_write_cell: Arc<OnceLock<PtyWriteCallback>> = Arc::new(OnceLock::new());
        let tm_for_write = app_state.terminal_manager.clone();
        let rt_for_write = tokio_rt.clone();
        let tid_for_write = backend_tid.to_string();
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
        emitter.register_session(backend_tid.to_string(), session.clone());

        let tid_owned = backend_tid.to_string();
        let pid_owned = panel_id.to_string();
        let view = cx.new(|cx| {
            TerminalView::new(
                tid_owned,
                pid_owned,
                session.clone(),
                app_state.terminal_manager.clone(),
                tokio_rt,
                wakeup_rx,
                cx,
            )
        });

        self.registry.insert(RegisteredTerminal {
            tab_id: tab_id.to_string(),
            backend_terminal_id: backend_tid.to_string(),
            _session: session,
            view,
        });
    }

    pub fn reconnect_tab(&mut self, panel_id: &str, tab_id: &str, cx: &mut Context<Self>) {
        let Some((title, profile_id, ssh_profile_id, ssh_config_host)) =
            self.layout.as_ref().and_then(|layout| {
                layout.find_panel(panel_id).and_then(|p| {
                    p.tabs.iter().find(|t| t.id == tab_id).map(|t| {
                        (
                            t.title.clone(),
                            t.profile_id.clone(),
                            t.ssh_profile_id.clone(),
                            t.ssh_config_host.clone(),
                        )
                    })
                })
            })
        else {
            return;
        };

        self.cleanup_tab_backend(tab_id, cx);
        self.update_tab_by_id(tab_id, |t| {
            t.backend_terminal_id = None;
            t.latency_ms = None;
            t.status = TabStatus::Connecting;
        });
        cx.notify();

        let (app_state, tokio_rt, emitter) = {
            let store = app_store(cx).read(cx);
            (
                store.app_state.clone(),
                store.tokio_rt.clone(),
                store.emitter.clone(),
            )
        };

        if let Some(pid) = ssh_profile_id {
            let panel_id = panel_id.to_string();
            let tab_id = tab_id.to_string();
            let (tx, rx) =
                async_channel::bounded::<(Option<SSHProfile>, Result<String, String>)>(1);
            let tm = app_state.terminal_manager.clone();
            let ssh_svc = app_state.ssh_service.clone();
            let em = emitter.clone();
            let handle = tokio_rt.spawn(async move {
                let profile = ssh_svc.get_ssh_profile(&pid).await.ok();
                let out = tm
                    .create_ssh_terminal(&ssh_svc, pid, Some(em))
                    .await
                    .map(|r| r.terminal_id)
                    .map_err(|e| e.to_string());
                let _ = tx.send((profile, out)).await;
            });
            self.pending_connects
                .insert(tab_id.clone(), handle.abort_handle());

            cx.spawn(async move |this, cx| {
                let Ok((profile, result)) = rx.recv().await else {
                    return;
                };
                let (host, port) = profile
                    .as_ref()
                    .map(|p| (p.host.clone(), p.port))
                    .unwrap_or_else(|| (String::new(), 22));
                let (fwd_tx, fwd_rx) = async_channel::bounded::<Result<String, String>>(1);
                let _ = fwd_tx.send(result).await;
                let _ = this.update(cx, |store, cx| {
                    store.attach_async_terminal(
                        panel_id,
                        tab_id,
                        fwd_rx,
                        host,
                        port,
                        profile,
                        None,
                        cx,
                    );
                });
            })
            .detach();
            return;
        }

        if let Some(host_name) = ssh_config_host {
            let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
            let tm = app_state.terminal_manager.clone();
            let em = emitter.clone();
            let h_clone = host_name.clone();
            let handle = tokio_rt.spawn(async move {
                let out = tm
                    .create_ssh_config_terminal(h_clone.clone(), Some(h_clone), None, Some(em))
                    .await
                    .map(|r| r.terminal_id)
                    .map_err(|e| e.to_string());
                let _ = res_tx.send(out).await;
            });
            self.pending_connects
                .insert(tab_id.to_string(), handle.abort_handle());

            self.attach_async_terminal(
                panel_id.to_string(),
                tab_id.to_string(),
                res_rx,
                host_name,
                22,
                None,
                None,
                cx,
            );
            return;
        }

        let request = CreateTerminalRequest {
            config: TerminalConfig {
                terminal_type: TerminalType::Local,
                local_config: Some(LocalConfig::default()),
                ssh_profile_id: None,
                terminal_profile_id: profile_id,
                ssh_config_host: None,
                ssh_config_password: None,
            },
            title: Some(title.clone()),
        };
        let (res_tx, res_rx) = async_channel::bounded::<Result<String, String>>(1);
        let tm = app_state.terminal_manager.clone();
        let em = emitter.clone();
        let handle = tokio_rt.spawn(async move {
            let out = tm
                .create_terminal(request, Some(em))
                .await
                .map(|r| r.terminal_id)
                .map_err(|e| e.to_string());
            let _ = res_tx.send(out).await;
        });
        self.pending_connects
            .insert(tab_id.to_string(), handle.abort_handle());

        self.attach_async_terminal(
            panel_id.to_string(),
            tab_id.to_string(),
            res_rx,
            title,
            0,
            None,
            None,
            cx,
        );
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
            let tab_still_exists = this
                .update(cx, |store, _| {
                    store.pending_connects.remove(&tab_id);
                    store
                        .layout
                        .as_ref()
                        .and_then(|l| l.find_panel_by_tab(&tab_id))
                        .is_some()
                })
                .unwrap_or(false);

            if !tab_still_exists {
                if let Ok(backend_tid) = result {
                    let _ = this.read_with(cx, |_, cx| {
                        let s = app_store(cx).read(cx);
                        let manager = s.app_state.terminal_manager.clone();
                        s.tokio_rt.spawn(async move {
                            let _ = manager.close_terminal(backend_tid).await;
                        });
                    });
                }
                return;
            }

            match result {
                Ok(backend_tid) => {
                    let _ = this.update(cx, |store, cx| {
                        store.register_terminal_session(&panel_id, &tab_id, &backend_tid, cx);
                        store.update_tab_by_id(&tab_id, |tab| {
                            tab.backend_terminal_id = Some(backend_tid.clone());
                            tab.status = TabStatus::Connected;
                        });
                        store.pending_focus_tab_id = Some(tab_id);
                        app_store(cx).update(cx, |s, cx| {
                            s.set_active_terminal_id(Some(backend_tid), cx);
                        });
                        cx.notify();
                    });
                }
                Err(err) => {
                    let lower = err.to_lowercase();
                    if lower.contains("unknown server key") || lower.contains("host key") {
                        // Probe host key asynchronously without blocking UI thread
                        let (rt, h) = match this.read_with(cx, |_, cx| {
                            (app_store(cx).read(cx).tokio_rt.clone(), host.clone())
                        }) {
                            Ok(v) => v,
                            Err(_) => return,
                        };
                        let (probe_tx, probe_rx) = async_channel::bounded(1);
                        rt.spawn(async move {
                            let res = inspect_host_key(&h, port, None).await;
                            let _ = probe_tx.send(res).await;
                        });
                        if let Ok(Ok(inspection)) = probe_rx.recv().await {
                            let _ = this.update(cx, |store, cx| {
                                store.close_tab(&panel_id, &tab_id, cx);
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_ssh_host_key_modal(
                                        PendingSshHostKey {
                                            host,
                                            port,
                                            inspection,
                                            retry_profile,
                                            retry_config_host,
                                            retry_sftp_connect: None,
                                        },
                                        cx,
                                    );
                                });
                            });
                            return;
                        }
                    }

                    let _ = this.update(cx, |store, cx| {
                        store.update_tab_by_id(&tab_id, |tab| {
                            tab.status = TabStatus::Error(err.clone());
                        });
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Error,
                                format!("SSH connection failed: {err}"),
                                cx,
                            );
                        });
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(super) fn cleanup_tab_backend(&mut self, tab_id: &str, cx: &mut Context<Self>) {
        if let Some(abort) = self.pending_connects.remove(tab_id) {
            abort.abort();
        }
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
        for (_, abort) in self.pending_connects.drain() {
            abort.abort();
        }
        let entries = self.registry.drain_all();
        if entries.is_empty() {
            return;
        }
        let store = app_store(cx).read(cx);
        let emitter = store.emitter.clone();
        let manager = store.app_state.terminal_manager.clone();
        let rt = store.tokio_rt.clone();
        for entry in &entries {
            emitter.unregister_session(&entry.backend_terminal_id);
        }
        rt.block_on(async move {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async move {
                let mut set = tokio::task::JoinSet::new();
                for entry in entries {
                    let m = manager.clone();
                    let tid = entry.backend_terminal_id;
                    set.spawn(async move {
                        let _ = m.close_terminal(tid).await;
                    });
                }
                while set.join_next().await.is_some() {}
            })
            .await;
        });
    }
}
