// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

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
                if this.selected_profile_id.is_none() {
                    this.selected_profile_id = profiles.first().map(|p| p.base.id.clone());
                }
                this.profiles = profiles;
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::components::sftp) fn connect_profile(&mut self, profile_id: String, cx: &mut Context<Self>) {
        if self.connecting {
            return;
        }
        let old_session = self.session_id.take();
        self.connecting = true;
        self.remote_error = None;
        self.remote_entries.clear();
        self.remote_selected.clear();
        self.connected_profile_name = self
            .profiles
            .iter()
            .find(|p| p.base.id == profile_id)
            .map(|p| p.display_name());
        cx.notify();

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            if let Some(prev) = old_session {
                let _ = app_state.sftp_service.disconnect(prev).await;
            }
            let known_hosts = get_default_known_hosts_path();
            let res = match app_state
                .sftp_service
                .connect(profile_id, known_hosts)
                .await
            {
                Ok(sid) => {
                    let home = app_state
                        .sftp_service
                        .get_home_directory(sid.clone())
                        .await
                        .unwrap_or_else(|_| "/".to_string());
                    Ok((sid, home))
                }
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.connecting = false;
                match res {
                    Ok((sid, home)) => {
                        this.session_id = Some(sid);
                        this.load_remote_dir(home, cx);
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "SFTP connected", cx);
                        });
                    }
                    Err(err) => {
                        this.connected_profile_name = None;
                        this.remote_error = Some(err.clone());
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

    pub(in crate::components::sftp) fn disconnect(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.take() else {
            return;
        };
        self.connected_profile_name = None;
        self.remote_entries.clear();
        self.remote_selected.clear();
        self.remote_error = None;
        self.remote_path = "/".to_string();
        self.remote_path_input.update(cx, |t, cx| t.set_value("/", cx));
        cx.notify();

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn(async move {
            let _ = app_state.sftp_service.disconnect(sid).await;
        });
    }

    pub(in crate::components::sftp) fn load_local_dir(&mut self, path: String, cx: &mut Context<Self>) {
        self.local_load_gen = self.local_load_gen.wrapping_add(1);
        let gen = self.local_load_gen;
        self.local_loading = true;
        self.local_error = None;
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
                if this.local_load_gen != gen {
                    return;
                }
                this.local_loading = false;
                match res {
                    Ok(entries) => {
                        this.local_path = path.clone();
                        this.local_path_input.update(cx, |t, cx| t.set_value(path, cx));
                        this.local_entries = entries;
                        this.local_selected.clear();
                    }
                    Err(err) => {
                        this.local_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::components::sftp) fn load_remote_dir(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.clone() else {
            return;
        };
        self.remote_load_gen = self.remote_load_gen.wrapping_add(1);
        let gen = self.remote_load_gen;
        self.remote_loading = true;
        self.remote_error = None;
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
                .list_directory(sid, path_req)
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
                if this.remote_load_gen != gen {
                    return;
                }
                this.remote_loading = false;
                match res {
                    Ok(entries) => {
                        this.remote_path = path.clone();
                        this.remote_path_input
                            .update(cx, |t, cx| t.set_value(path, cx));
                        this.remote_entries = entries;
                        this.remote_selected.clear();
                    }
                    Err(err) => {
                        this.remote_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::components::sftp) fn navigate_up(&mut self, side: PaneSide, cx: &mut Context<Self>) {
        match side {
            PaneSide::Local => {
                let p = crate::components::sftp::types::parent_local_path(&self.local_path);
                self.load_local_dir(p, cx);
            }
            PaneSide::Remote => {
                let p = crate::components::sftp::types::parent_remote_path(&self.remote_path);
                self.load_remote_dir(p, cx);
            }
        }
    }

    pub(in crate::components::sftp) fn open_entry(&mut self, side: PaneSide, entry: &BrowserEntry, cx: &mut Context<Self>) {
        let is_dir = if entry.is_directory() {
            true
        } else if entry.file_type == FileType::Symlink {
            match side {
                PaneSide::Local => Path::new(&entry.path).is_dir(),
                PaneSide::Remote => false,
            }
        } else {
            false
        };
        if is_dir {
            match side {
                PaneSide::Local => self.load_local_dir(entry.path.clone(), cx),
                PaneSide::Remote => self.load_remote_dir(entry.path.clone(), cx),
            }
        } else {
            self.open_file_editor(side, entry.path.clone(), cx);
        }
    }
}
