// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn record_history(history: &mut Vec<String>, path: &str) {
    if path.is_empty() {
        return;
    }
    history.retain(|p| p != path);
    history.insert(0, path.to_string());
    if history.len() > 20 {
        history.truncate(20);
    }
}

impl SftpBrowserView {
    pub(in crate::components::sftp) fn reload_profiles(&mut self, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state.ssh_service.get_ssh_profiles().await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(Ok(profiles)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.profiles = profiles;
                cx.notify();
            });
        })
        .detach();
    }

    fn take_old_remote_session_if_unshared(&mut self, side: PaneSide) -> Option<String> {
        let old_sid = self.pane(side).endpoint.session_id().map(str::to_string)?;
        if self.is_session_shared(side, &old_sid) {
            None
        } else {
            Some(old_sid)
        }
    }

    pub(in crate::components::sftp) fn switch_pane_to_local(
        &mut self,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) {
        let old_session = self.take_old_remote_session_if_unshared(side);
        let initial_local = default_local_dir();
        {
            let pane = self.pane_mut(side);
            pane.endpoint = PaneEndpoint::Local;
            pane.connecting = false;
            pane.error = None;
            pane.entries.clear();
            pane.selected.clear();
            pane.host_picker_open = false;
            pane.history_open = false;
            pane.home_path = initial_local.clone();
            pane.path = initial_local.clone();
            pane.path_input
                .update(cx, |t, cx| t.set_value(initial_local.clone(), cx));
        }
        cx.notify();

        if let Some(prev) = old_session {
            let (app_state, tokio_rt) = {
                let s = app_store(cx).read(cx);
                (s.app_state.clone(), s.tokio_rt.clone())
            };
            tokio_rt.spawn(async move {
                let _ = app_state.sftp_service.disconnect(prev).await;
            });
        }

        self.load_pane_dir(side, initial_local, cx);
    }

    pub(in crate::components::sftp) fn connect_pane_profile(
        &mut self,
        side: PaneSide,
        profile_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.pane(side).connecting {
            return;
        }
        let old_session = self.take_old_remote_session_if_unshared(side);
        let profile_name = self
            .profiles
            .iter()
            .find(|p| p.base.id == profile_id)
            .map(|p| p.display_name())
            .unwrap_or_else(|| profile_id.clone());

        {
            let pane = self.pane_mut(side);
            pane.connecting = true;
            pane.error = None;
            pane.entries.clear();
            pane.selected.clear();
            pane.host_picker_open = false;
            pane.history_open = false;
            pane.host_search_input
                .update(cx, |t, cx| t.set_value("", cx));
        }
        cx.notify();

        enum ConnectOutcome {
            Connected(String, String),
            NeedsHostKeyTrust {
                host: String,
                port: u16,
                inspection: kerminal_core::core::ssh_host_key::SshHostKeyInspection,
            },
            Failed(String),
        }

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let pid_req = profile_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            if let Some(prev) = old_session {
                let _ = app_state.sftp_service.disconnect(prev).await;
            }
            let known_hosts = get_default_known_hosts_path();

            if let Ok(profile) = app_state.ssh_service.get_ssh_profile(&pid_req).await {
                if let Ok(inspection) = kerminal_core::core::ssh_host_key::inspect_host_key(
                    &profile.host,
                    profile.port,
                    Some(&known_hosts),
                )
                .await
                {
                    if inspection.status
                        != kerminal_core::core::ssh_host_key::SshHostKeyStatus::Known
                    {
                        let _ = tx
                            .send(ConnectOutcome::NeedsHostKeyTrust {
                                host: profile.host,
                                port: profile.port,
                                inspection,
                            })
                            .await;
                        return;
                    }
                }
            }

            let res = match app_state.sftp_service.connect(pid_req, known_hosts).await {
                Ok(sid) => {
                    let home = app_state
                        .sftp_service
                        .get_home_directory(sid.clone())
                        .await
                        .unwrap_or_else(|_| "/".to_string());
                    ConnectOutcome::Connected(sid, home)
                }
                Err(e) => ConnectOutcome::Failed(e.to_string()),
            };
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.pane_mut(side).connecting = false;
                match res {
                    ConnectOutcome::Connected(sid, home) => {
                        let pane = this.pane_mut(side);
                        pane.endpoint = PaneEndpoint::Remote {
                            profile_id,
                            profile_name,
                            session_id: sid,
                        };
                        pane.home_path = home.clone();
                        pane.path = home.clone();
                        this.load_pane_dir(side, home, cx);
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "SFTP connected", cx);
                        });
                    }
                    ConnectOutcome::NeedsHostKeyTrust {
                        host,
                        port,
                        inspection,
                    } => {
                        app_store(cx).update(cx, |s, cx| {
                            s.open_ssh_host_key_modal(
                                crate::state::PendingSshHostKey {
                                    host,
                                    port,
                                    inspection,
                                    retry_profile: None,
                                    retry_config_host: None,
                                    retry_sftp_connect: Some((side.index(), profile_id)),
                                },
                                cx,
                            );
                        });
                    }
                    ConnectOutcome::Failed(err) => {
                        let pane = this.pane_mut(side);
                        pane.endpoint = PaneEndpoint::Disconnected;
                        pane.error = Some(err.clone());
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Error,
                                format!("SFTP connection failed: {err}"),
                                cx,
                            );
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::components::sftp) fn disconnect_pane(
        &mut self,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) {
        let old_session = self.take_old_remote_session_if_unshared(side);
        {
            let pane = self.pane_mut(side);
            pane.endpoint = PaneEndpoint::Disconnected;
            pane.connecting = false;
            pane.entries.clear();
            pane.selected.clear();
            pane.error = None;
            pane.history_open = false;
            pane.path = "/".to_string();
            pane.home_path = "/".to_string();
            pane.path_input.update(cx, |t, cx| t.set_value("", cx));
        }
        cx.notify();

        if let Some(sid) = old_session {
            let (app_state, tokio_rt) = {
                let s = app_store(cx).read(cx);
                (s.app_state.clone(), s.tokio_rt.clone())
            };
            tokio_rt.spawn(async move {
                let _ = app_state.sftp_service.disconnect(sid).await;
            });
        }
    }

    pub(in crate::components::sftp) fn load_pane_dir(
        &mut self,
        side: PaneSide,
        path: String,
        cx: &mut Context<Self>,
    ) {
        let endpoint = self.pane(side).endpoint.clone();
        match endpoint {
            PaneEndpoint::Disconnected => {}
            PaneEndpoint::Local => {
                let gen = {
                    let pane = self.pane_mut(side);
                    pane.load_gen = pane.load_gen.wrapping_add(1);
                    pane.loading = true;
                    pane.error = None;
                    pane.history_open = false;
                    pane.load_gen
                };
                cx.notify();

                let path_clone = path.clone();
                let (tx, rx) = async_channel::bounded(1);
                let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
                tokio_rt.spawn(async move {
                    let res = tokio::task::spawn_blocking(move || list_local_directory(&path_clone))
                        .await
                        .unwrap_or_else(|e| Err(format!("Task error: {e}")));
                    let _ = tx.send(res).await;
                });

                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| {
                        let pane = this.pane_mut(side);
                        if pane.load_gen != gen {
                            return;
                        }
                        pane.loading = false;
                        match res {
                            Ok(entries) => {
                                pane.path = path.clone();
                                record_history(&mut pane.path_history, &path);
                                pane.path_input
                                    .update(cx, |t, cx| t.set_value(path, cx));
                                pane.entries = entries;
                                pane.selected.clear();
                            }
                            Err(err) => {
                                pane.error = Some(err);
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            PaneEndpoint::Remote { session_id, .. } => {
                let gen = {
                    let pane = self.pane_mut(side);
                    pane.load_gen = pane.load_gen.wrapping_add(1);
                    pane.loading = true;
                    pane.error = None;
                    pane.history_open = false;
                    pane.load_gen
                };
                cx.notify();

                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let path_req = path.clone();
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .list_directory(session_id, path_req)
                        .await
                        .map(|list| list.into_iter().map(BrowserEntry::from).collect::<Vec<_>>())
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });

                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| {
                        let pane = this.pane_mut(side);
                        if pane.load_gen != gen {
                            return;
                        }
                        pane.loading = false;
                        match res {
                            Ok(entries) => {
                                pane.path = path.clone();
                                record_history(&mut pane.path_history, &path);
                                pane.path_input
                                    .update(cx, |t, cx| t.set_value(path, cx));
                                pane.entries = entries;
                                pane.selected.clear();
                            }
                            Err(err) => {
                                pane.error = Some(err);
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    pub(in crate::components::sftp) fn reload_pane(
        &mut self,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) {
        if !self.pane(side).endpoint.is_connected() {
            return;
        }
        let path = self.pane(side).path.clone();
        self.load_pane_dir(side, path, cx);
    }

    pub(in crate::components::sftp) fn reload_both_panes(&mut self, cx: &mut Context<Self>) {
        self.reload_pane(PaneSide::Left, cx);
        self.reload_pane(PaneSide::Right, cx);
    }

    pub(in crate::components::sftp) fn navigate_home(
        &mut self,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) {
        let home = match &self.pane(side).endpoint {
            PaneEndpoint::Local => default_local_dir(),
            PaneEndpoint::Remote { .. } => self.pane(side).home_path.clone(),
            PaneEndpoint::Disconnected => return,
        };
        self.load_pane_dir(side, home, cx);
    }

    pub(in crate::components::sftp) fn navigate_up(
        &mut self,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) {
        let parent = match &self.pane(side).endpoint {
            PaneEndpoint::Local => parent_local_path(&self.pane(side).path),
            PaneEndpoint::Remote { .. } => parent_remote_path(&self.pane(side).path),
            PaneEndpoint::Disconnected => return,
        };
        self.load_pane_dir(side, parent, cx);
    }

    pub(in crate::components::sftp) fn open_entry(
        &mut self,
        side: PaneSide,
        entry: &BrowserEntry,
        cx: &mut Context<Self>,
    ) {
        let is_local = self.pane(side).endpoint.is_local();
        let is_dir = if entry.is_directory() {
            true
        } else if entry.file_type == FileType::Symlink {
            if is_local {
                Path::new(&entry.path).is_dir()
            } else {
                false
            }
        } else {
            false
        };
        if is_dir {
            self.load_pane_dir(side, entry.path.clone(), cx);
        } else {
            self.open_file_editor(side, entry.path.clone(), cx);
        }
    }
}
