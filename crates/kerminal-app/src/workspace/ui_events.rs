// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::emitter::UiEvent;
use crate::state::app_store;
use crate::workspace::layout::TabStatus;
use crate::workspace::store::WorkspaceStore;
use gpui::Context;

impl WorkspaceStore {
    pub(super) fn handle_ui_event(&mut self, event: UiEvent, cx: &mut Context<Self>) {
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
                                            t.ssh_profile_id.is_some()
                                                || t.ssh_config_host.is_some()
                                        })
                                        .map(|_| p.id.clone())
                                })
                        })
                    } else {
                        None
                    };

                    if let Some(panel_id) = ssh_panel {
                        let attempt = self
                            .auto_reconnect_attempts
                            .get(&tab_id)
                            .copied()
                            .unwrap_or(0);
                        if attempt < 3 {
                            let next_attempt = attempt + 1;
                            let delay_secs = 2u64 << (next_attempt - 1);
                            self.auto_reconnect_attempts
                                .insert(tab_id.clone(), next_attempt);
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
            UiEvent::LaunchRequest {
                cwd,
                command,
                title,
                new_window,
            } => {
                if cwd.is_some() || command.is_some() || title.is_some() {
                    self.add_local_tab_with_options(cwd, command, title, cx);
                }
                if new_window || cx.windows().is_empty() {
                    if let Some(tx) = &self.open_window_tx {
                        let _ = tx.try_send(());
                    }
                } else {
                    if let Some(w) = cx.windows().first().cloned() {
                        let _ = w.update(cx, |_, window, _| {
                            window.activate_window();
                        });
                    }
                    cx.activate(true);
                }
            }
        }
    }
}
