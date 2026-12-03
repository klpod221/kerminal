// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::types::{
    join_remote_path, list_local_directory, BrowserEntry, PaneSide,
};
use super::{SftpBrowserView, SftpOverlay};
use crate::state::{app_store, ToastKind};
use crate::ui::{CodeEditor, TextInput, TextInputAction};
use gpui::{AppContext, Context};
use kerminal_core::core::ssh_host_key::get_default_known_hosts_path;
use kerminal_core::models::sftp::file_entry::FileType;
use kerminal_core::models::sftp::sync::{SyncDirection, SyncOperation};
use kerminal_core::models::sftp::transfer::TransferStatus;
use kerminal_core::services::sftp::WriteTextFileRequest;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub(super) enum TransferAction {
    Pause,
    Resume,
    Retry,
    Cancel,
    ClearCompleted,
}

impl SftpBrowserView {
    pub(super) fn reload_profiles(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn connect_profile(&mut self, profile_id: String, cx: &mut Context<Self>) {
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

    pub(super) fn disconnect(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn load_local_dir(&mut self, path: String, cx: &mut Context<Self>) {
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

    pub(super) fn load_remote_dir(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.clone() else {
            return;
        };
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

    pub(super) fn upload_paths(&mut self, local_paths: Vec<String>, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.clone() else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "Connect to an SFTP server first", cx);
            });
            return;
        };
        if local_paths.is_empty() {
            return;
        }

        let remote_root = self.remote_path.clone();
        self.show_transfers = true;
        let (app_state, tokio_rt, emitter) = {
            let s = app_store(cx).read(cx);
            (
                s.app_state.clone(),
                s.tokio_rt.clone(),
                s.emitter.clone(),
            )
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let mut dirs_to_create: Vec<String> = Vec::new();
            let mut files_to_upload: Vec<(String, String)> = Vec::new();

            for lp in local_paths {
                let p = Path::new(&lp);
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if p.is_dir() {
                    let root_remote_dir = join_remote_path(&remote_root, name);
                    let mut stack = vec![(p.to_path_buf(), root_remote_dir)];
                    while let Some((cur_local, cur_remote)) = stack.pop() {
                        dirs_to_create.push(cur_remote.clone());
                        if let Ok(entries) = std::fs::read_dir(&cur_local) {
                            for entry in entries.flatten() {
                                let child_local = entry.path();
                                let child_name = entry.file_name().to_string_lossy().to_string();
                                let child_remote = join_remote_path(&cur_remote, &child_name);
                                if child_local.is_dir() {
                                    stack.push((child_local, child_remote));
                                } else if child_local.is_file() {
                                    files_to_upload.push((
                                        child_local.to_string_lossy().to_string(),
                                        child_remote,
                                    ));
                                }
                            }
                        }
                    }
                } else if p.is_file() {
                    files_to_upload.push((lp.clone(), join_remote_path(&remote_root, name)));
                }
            }

            for rdir in dirs_to_create {
                let _ = app_state
                    .sftp_service
                    .create_directory(sid.clone(), rdir)
                    .await;
            }

            let mut queued = 0usize;
            let mut last_err = None;
            for (lp, rp) in files_to_upload {
                match app_state
                    .sftp_transfer_manager
                    .upload_file(sid.clone(), lp, rp, Some(emitter.clone()))
                    .await
                {
                    Ok(_) => queued += 1,
                    Err(e) => last_err = Some(e.to_string()),
                }
            }
            let _ = tx.send((queued, last_err)).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok((queued, last_err)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(err) = last_err {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Upload queue error: {err}"), cx);
                    });
                } else if queued > 0 {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Info,
                            format!("Queued {queued} file(s) for upload"),
                            cx,
                        );
                    });
                }
                this.start_transfer_polling(cx);
                let rp = this.remote_path.clone();
                this.load_remote_dir(rp, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn download_paths(&mut self, remote_paths: Vec<String>, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.clone() else {
            return;
        };
        if remote_paths.is_empty() {
            return;
        }

        let local_root = self.local_path.clone();
        self.show_transfers = true;
        let (app_state, tokio_rt, emitter) = {
            let s = app_store(cx).read(cx);
            (
                s.app_state.clone(),
                s.tokio_rt.clone(),
                s.emitter.clone(),
            )
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let mut files_to_download: Vec<(String, String)> = Vec::new();
            let mut last_err = None;

            for rp in remote_paths {
                let name = rp.rsplit('/').next().unwrap_or("item");
                if name.is_empty() {
                    continue;
                }
                match app_state.sftp_service.stat(sid.clone(), rp.clone()).await {
                    Ok(entry) if entry.is_directory() => {
                        let local_dir = Path::new(&local_root).join(name);
                        let mut stack = vec![(rp, local_dir)];
                        while let Some((cur_remote, cur_local)) = stack.pop() {
                            if let Err(e) = tokio::fs::create_dir_all(&cur_local).await {
                                last_err = Some(e.to_string());
                                continue;
                            }
                            match app_state
                                .sftp_service
                                .list_directory(sid.clone(), cur_remote.clone())
                                .await
                            {
                                Ok(children) => {
                                    for child in children {
                                        let child_local = cur_local.join(&child.name);
                                        if child.is_directory() {
                                            stack.push((child.path, child_local));
                                        } else {
                                            files_to_download.push((
                                                child.path,
                                                child_local.to_string_lossy().to_string(),
                                            ));
                                        }
                                    }
                                }
                                Err(e) => last_err = Some(e.to_string()),
                            }
                        }
                    }
                    Ok(_) => {
                        let local_dest = Path::new(&local_root)
                            .join(name)
                            .to_string_lossy()
                            .to_string();
                        files_to_download.push((rp, local_dest));
                    }
                    Err(e) => last_err = Some(e.to_string()),
                }
            }

            let mut queued = 0usize;
            for (rp, lp) in files_to_download {
                match app_state
                    .sftp_transfer_manager
                    .download_file(sid.clone(), rp, lp, Some(emitter.clone()))
                    .await
                {
                    Ok(_) => queued += 1,
                    Err(e) => last_err = Some(e.to_string()),
                }
            }
            let _ = tx.send((queued, last_err)).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok((queued, last_err)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(err) = last_err {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Download queue error: {err}"), cx);
                    });
                } else if queued > 0 {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Info,
                            format!("Queued {queued} file(s) for download"),
                            cx,
                        );
                    });
                }
                this.start_transfer_polling(cx);
                let lp = this.local_path.clone();
                this.load_local_dir(lp, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn copy_external_to_local(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let dest_root = self.local_path.clone();
        let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                fn copy_dir_rec(src: &Path, dst: &Path) -> std::io::Result<()> {
                    std::fs::create_dir_all(dst)?;
                    for entry in std::fs::read_dir(src)? {
                        let entry = entry?;
                        let ty = entry.file_type()?;
                        let target = dst.join(entry.file_name());
                        if ty.is_dir() {
                            copy_dir_rec(&entry.path(), &target)?;
                        } else {
                            std::fs::copy(entry.path(), &target)?;
                        }
                    }
                    Ok(())
                }

                let mut copied = 0usize;
                for src_str in paths {
                    let src = Path::new(&src_str);
                    if src.parent() == Some(Path::new(&dest_root)) {
                        continue;
                    }
                    let Some(name) = src.file_name() else {
                        continue;
                    };
                    let dst = Path::new(&dest_root).join(name);
                    if src.is_dir() {
                        copy_dir_rec(src, &dst).map_err(|e| e.to_string())?;
                    } else if src.is_file() {
                        std::fs::copy(src, &dst).map_err(|e| e.to_string())?;
                    }
                    copied += 1;
                }
                Ok::<usize, String>(copied)
            })
            .await
            .unwrap_or_else(|e| Err(format!("Copy task error: {e}")));
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| match res {
                Ok(n) if n > 0 => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Success,
                            format!("Copied {n} item(s) to local folder"),
                            cx,
                        );
                    });
                    let lp = this.local_path.clone();
                    this.load_local_dir(lp, cx);
                }
                Ok(_) => {}
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Copy failed: {err}"), cx);
                    });
                }
            });
        })
        .detach();
    }

    pub(super) fn refresh_transfers_once(&mut self, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let list = app_state.sftp_transfer_manager.get_all_transfers(None).await;
            let _ = tx.send(list).await;
        });
        cx.spawn(async move |this, cx| {
            let Ok(list) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.transfers = list;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start_transfer_polling(&mut self, cx: &mut Context<Self>) {
        if self.polling_transfers {
            return;
        }
        self.polling_transfers = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;

                let Ok((app_state, tokio_rt)) = cx.update(|cx| {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                }) else {
                    break;
                };

                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let list = app_state.sftp_transfer_manager.get_all_transfers(None).await;
                    let _ = tx.send(list).await;
                });
                let Ok(list) = rx.recv().await else {
                    break;
                };

                let mut keep_going = true;
                let res = this.update(cx, |this, cx| {
                    let prev_completed: Vec<String> = this
                        .transfers
                        .iter()
                        .filter(|t| t.status == TransferStatus::Completed)
                        .map(|t| t.transfer_id.clone())
                        .collect();
                    let newly_completed = list.iter().any(|t| {
                        t.status == TransferStatus::Completed
                            && !prev_completed.contains(&t.transfer_id)
                    });

                    let has_active = list.iter().any(|t| t.is_active());
                    this.transfers = list;

                    if newly_completed {
                        let lp = this.local_path.clone();
                        this.load_local_dir(lp, cx);
                        if this.session_id.is_some() {
                            let rp = this.remote_path.clone();
                            this.load_remote_dir(rp, cx);
                        }
                    }

                    if !has_active && !this.show_transfers {
                        this.polling_transfers = false;
                        keep_going = false;
                    }
                    cx.notify();
                });

                if res.is_err() || !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn transfer_action(
        &mut self,
        id: String,
        action: TransferAction,
        cx: &mut Context<Self>,
    ) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let tm = &app_state.sftp_transfer_manager;
            let res = match action {
                TransferAction::Pause => tm.pause_transfer(id).await.map_err(|e| e.to_string()),
                TransferAction::Resume => tm.resume_transfer(id).await.map_err(|e| e.to_string()),
                TransferAction::Retry => tm.retry_transfer(id).await.map_err(|e| e.to_string()),
                TransferAction::Cancel => tm.cancel_transfer(id).await.map_err(|e| e.to_string()),
                TransferAction::ClearCompleted => {
                    tm.clear_completed().await;
                    Ok(())
                }
            };
            let list = tm.get_all_transfers(None).await;
            let _ = tx.send((res, list)).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok((res, list)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.transfers = list;
                if let Err(err) = res {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, err, cx);
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn create_folder(
        &mut self,
        side: PaneSide,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.overlay = SftpOverlay::None;

        match side {
            PaneSide::Local => {
                let target = Path::new(&self.local_path).join(&trimmed);
                match std::fs::create_dir_all(&target) {
                    Ok(()) => {
                        let lp = self.local_path.clone();
                        self.load_local_dir(lp, cx);
                    }
                    Err(e) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Mkdir failed: {e}"), cx);
                        });
                    }
                }
            }
            PaneSide::Remote => {
                let Some(sid) = self.session_id.clone() else {
                    return;
                };
                let target = join_remote_path(&self.remote_path, &trimmed);
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .create_directory(sid, target)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| match res {
                        Ok(()) => {
                            let rp = this.remote_path.clone();
                            this.load_remote_dir(rp, cx);
                        }
                        Err(err) => {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Error, format!("Mkdir failed: {err}"), cx);
                            });
                        }
                    });
                })
                .detach();
            }
        }
    }

    pub(super) fn rename_entry(
        &mut self,
        side: PaneSide,
        old_path: String,
        new_name: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = new_name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.overlay = SftpOverlay::None;

        match side {
            PaneSide::Local => {
                let parent = Path::new(&old_path)
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| Path::new(&self.local_path).to_path_buf());
                let new_path = parent.join(&trimmed);
                match std::fs::rename(&old_path, &new_path) {
                    Ok(()) => {
                        let lp = self.local_path.clone();
                        self.load_local_dir(lp, cx);
                    }
                    Err(e) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Rename failed: {e}"), cx);
                        });
                    }
                }
            }
            PaneSide::Remote => {
                let Some(sid) = self.session_id.clone() else {
                    return;
                };
                let parent = super::types::parent_remote_path(&old_path);
                let new_path = join_remote_path(&parent, &trimmed);
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .rename(sid, old_path, new_path)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| match res {
                        Ok(()) => {
                            let rp = this.remote_path.clone();
                            this.load_remote_dir(rp, cx);
                        }
                        Err(err) => {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Error, format!("Rename failed: {err}"), cx);
                            });
                        }
                    });
                })
                .detach();
            }
        }
    }

    pub(super) fn delete_entries(
        &mut self,
        side: PaneSide,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.overlay = SftpOverlay::None;
        if paths.is_empty() {
            return;
        }

        match side {
            PaneSide::Local => {
                for p in &paths {
                    let path = Path::new(p);
                    let res = if path.is_dir() {
                        std::fs::remove_dir_all(path)
                    } else {
                        std::fs::remove_file(path)
                    };
                    if let Err(e) = res {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Delete failed: {e}"), cx);
                        });
                    }
                }
                let lp = self.local_path.clone();
                self.load_local_dir(lp, cx);
            }
            PaneSide::Remote => {
                let Some(sid) = self.session_id.clone() else {
                    return;
                };
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let mut last_err = None;
                    for p in paths {
                        if let Err(e) = app_state.sftp_service.delete(sid.clone(), p, true).await {
                            last_err = Some(e.to_string());
                        }
                    }
                    let _ = tx.send(last_err).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(last_err) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| {
                        if let Some(err) = last_err {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                            });
                        }
                        let rp = this.remote_path.clone();
                        this.load_remote_dir(rp, cx);
                    });
                })
                .detach();
            }
        }
    }

    pub(super) fn chmod_entry(
        &mut self,
        path: String,
        octal_str: String,
        cx: &mut Context<Self>,
    ) {
        let Ok(mode) = u32::from_str_radix(octal_str.trim(), 8) else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Error,
                    "Invalid octal mode (e.g. 755 or 644)",
                    cx,
                );
            });
            return;
        };
        self.overlay = SftpOverlay::None;

        let Some(sid) = self.session_id.clone() else {
            return;
        };
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .sftp_service
                .set_permissions(sid, path, mode)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Permissions updated", cx);
                    });
                    let rp = this.remote_path.clone();
                    this.load_remote_dir(rp, cx);
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Chmod failed: {err}"), cx);
                    });
                }
            });
        })
        .detach();
    }

    pub(super) fn open_file_editor(
        &mut self,
        side: PaneSide,
        path: String,
        cx: &mut Context<Self>,
    ) {
        const MAX_EDIT_BYTES: usize = 2 * 1024 * 1024;
        let title = Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("File")
            .to_string();

        match side {
            PaneSide::Local => match std::fs::read(&path) {
                Ok(bytes) => {
                    let truncated = bytes.len() > MAX_EDIT_BYTES;
                    let slice = &bytes[..bytes.len().min(MAX_EDIT_BYTES)];
                    let is_binary = slice.contains(&0);
                    let content = if is_binary {
                        String::new()
                    } else {
                        String::from_utf8_lossy(slice).to_string()
                    };
                    let ent_save = cx.entity().clone();
                    let title_for_ed = title.clone();
                    let editor = cx.new(|cx| {
                        CodeEditor::new(&content, &title_for_ed, cx)
                            .read_only(is_binary || truncated)
                            .with_on_save(move |_, cx| {
                                ent_save.update(cx, |this, cx| this.save_open_file(false, cx));
                            })
                    });
                    self.overlay = SftpOverlay::FileEditor {
                        side,
                        path,
                        title,
                        editor,
                        revision: None,
                        is_binary,
                        truncated,
                        saving: false,
                        conflict_error: None,
                    };
                    cx.notify();
                }
                Err(e) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Read failed: {e}"), cx);
                    });
                }
            },
            PaneSide::Remote => {
                let Some(sid) = self.session_id.clone() else {
                    return;
                };
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let path_req = path.clone();
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .read_text_file(sid, path_req, MAX_EDIT_BYTES)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| match res {
                        Ok(resp) => {
                            let ent_save = cx.entity().clone();
                            let title_for_ed = title.clone();
                            let ro = resp.is_binary || resp.truncated;
                            let editor = cx.new(|cx| {
                                CodeEditor::new(&resp.content, &title_for_ed, cx)
                                    .read_only(ro)
                                    .with_on_save(move |_, cx| {
                                        ent_save.update(cx, |this, cx| {
                                            this.save_open_file(false, cx);
                                        });
                                    })
                            });
                            this.overlay = SftpOverlay::FileEditor {
                                side,
                                path,
                                title,
                                editor,
                                revision: Some(resp.revision),
                                is_binary: resp.is_binary,
                                truncated: resp.truncated,
                                saving: false,
                                conflict_error: None,
                            };
                            cx.notify();
                        }
                        Err(err) => {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Error, format!("Open failed: {err}"), cx);
                            });
                        }
                    });
                })
                .detach();
            }
        }
    }

    pub(super) fn save_open_file(&mut self, force_overwrite: bool, cx: &mut Context<Self>) {
        let (side, path, editor, revision, read_only) = match &mut self.overlay {
            SftpOverlay::FileEditor {
                side,
                path,
                editor,
                revision,
                is_binary,
                truncated,
                saving,
                conflict_error,
                ..
            } => {
                if *saving || *is_binary || *truncated {
                    return;
                }
                *saving = true;
                *conflict_error = None;
                (*side, path.clone(), editor.clone(), revision.clone(), *is_binary || *truncated)
            }
            _ => return,
        };
        if read_only {
            return;
        }
        let content = editor.read(cx).content();
        cx.notify();

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };

        match side {
            PaneSide::Local => {
                let path_w = path.clone();
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = tokio::fs::write(&path_w, content.as_bytes())
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| {
                        if let SftpOverlay::FileEditor { saving, editor, .. } = &mut this.overlay {
                            *saving = false;
                            if res.is_ok() {
                                editor.update(cx, |ed, cx| ed.mark_saved(cx));
                            }
                        }
                        match res {
                            Ok(()) => {
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(ToastKind::Success, "File saved", cx);
                                });
                                let lp = this.local_path.clone();
                                this.load_local_dir(lp, cx);
                            }
                            Err(err) => {
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(
                                        ToastKind::Error,
                                        format!("Save failed: {err}"),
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
            PaneSide::Remote => {
                let Some(sid) = self.session_id.clone() else {
                    if let SftpOverlay::FileEditor { saving, .. } = &mut self.overlay {
                        *saving = false;
                    }
                    return;
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let req = WriteTextFileRequest {
                        session_id: sid,
                        path,
                        content,
                        expected_revision: if force_overwrite { None } else { revision },
                        overwrite: force_overwrite,
                    };
                    let res = app_state
                        .sftp_service
                        .write_text_file(req)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| {
                        match res {
                            Ok(resp) => {
                                if let SftpOverlay::FileEditor {
                                    saving,
                                    revision,
                                    conflict_error,
                                    editor,
                                    ..
                                } = &mut this.overlay
                                {
                                    *saving = false;
                                    *revision = Some(resp.new_revision);
                                    *conflict_error = None;
                                    editor.update(cx, |ed, cx| ed.mark_saved(cx));
                                }
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(ToastKind::Success, "Remote file saved", cx);
                                });
                                let rp = this.remote_path.clone();
                                this.load_remote_dir(rp, cx);
                            }
                            Err(err) => {
                                let lower = err.to_lowercase();
                                let is_conflict = lower.contains("conflict")
                                    || lower.contains("revision")
                                    || lower.contains("modified");
                                if let SftpOverlay::FileEditor {
                                    saving,
                                    conflict_error,
                                    ..
                                } = &mut this.overlay
                                {
                                    *saving = false;
                                    if is_conflict {
                                        *conflict_error = Some(err.clone());
                                    }
                                }
                                if !is_conflict {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.push_toast(
                                            ToastKind::Error,
                                            format!("Save failed: {err}"),
                                            cx,
                                        );
                                    });
                                }
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    pub(super) fn reload_open_file(&mut self, cx: &mut Context<Self>) {
        let (side, path) = match &self.overlay {
            SftpOverlay::FileEditor { side, path, .. } => (*side, path.clone()),
            _ => return,
        };
        self.open_file_editor(side, path, cx);
    }

    pub(super) fn open_search_dialog(&mut self, cx: &mut Context<Self>) {
        let ent = cx.entity().clone();
        let query_input = cx.new(|cx| {
            TextInput::new("Search text in remote directory...", cx)
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(q) = action {
                        ent.update(cx, |this, cx| this.run_remote_search(q, cx));
                    }
                })
        });
        self.overlay = SftpOverlay::SearchRemote {
            query_input,
            results: Vec::new(),
            searching: false,
        };
        cx.notify();
    }

    pub(super) fn run_remote_search(&mut self, query: String, cx: &mut Context<Self>) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let Some(sid) = self.session_id.clone() else {
            return;
        };
        if let SftpOverlay::SearchRemote { searching, .. } = &mut self.overlay {
            *searching = true;
            cx.notify();
        }

        let remote_path = self.remote_path.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .sftp_service
                .search(sid, remote_path, trimmed)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let SftpOverlay::SearchRemote {
                    results, searching, ..
                } = &mut this.overlay
                {
                    *searching = false;
                    match res {
                        Ok(found) => *results = found,
                        Err(err) => {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Error, format!("Search failed: {err}"), cx);
                            });
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_compare_dialog(&mut self, cx: &mut Context<Self>) {
        self.overlay = SftpOverlay::CompareSync {
            diffs: Vec::new(),
            direction: SyncDirection::LocalToRemote,
            comparing: true,
            syncing: false,
        };
        cx.notify();
        self.run_compare_dirs(cx);
    }

    pub(super) fn run_compare_dirs(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.clone() else {
            return;
        };
        let local_path = self.local_path.clone();
        let remote_path = self.remote_path.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .sftp_sync_service
                .compare_directories(sid, local_path, remote_path, Some(1))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let SftpOverlay::CompareSync {
                    diffs, comparing, ..
                } = &mut this.overlay
                {
                    *comparing = false;
                    match res {
                        Ok(d) => *diffs = d,
                        Err(err) => {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(
                                    ToastKind::Error,
                                    format!("Compare failed: {err}"),
                                    cx,
                                );
                            });
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn run_sync_dirs(&mut self, direction: SyncDirection, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.clone() else {
            return;
        };
        if let SftpOverlay::CompareSync { syncing, .. } = &mut self.overlay {
            *syncing = true;
            cx.notify();
        }
        let op = SyncOperation {
            direction,
            local_path: self.local_path.clone(),
            remote_path: self.remote_path.clone(),
            delete_extra_files: false,
            preserve_symlinks: false,
            preserve_permissions: false,
            max_file_size: None,
            exclude_patterns: Vec::new(),
            clock_skew_seconds: Some(1),
            verify_checksum: false,
            checksum_algorithm: None,
        };
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .sftp_sync_service
                .sync_directories(sid, op)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.overlay = SftpOverlay::None;
                match res {
                    Ok(()) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "Directory sync completed", cx);
                        });
                        let lp = this.local_path.clone();
                        let rp = this.remote_path.clone();
                        this.load_local_dir(lp, cx);
                        this.load_remote_dir(rp, cx);
                    }
                    Err(err) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Sync failed: {err}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn navigate_up(&mut self, side: PaneSide, cx: &mut Context<Self>) {
        match side {
            PaneSide::Local => {
                let p = super::types::parent_local_path(&self.local_path);
                self.load_local_dir(p, cx);
            }
            PaneSide::Remote => {
                let p = super::types::parent_remote_path(&self.remote_path);
                self.load_remote_dir(p, cx);
            }
        }
    }

    pub(super) fn open_entry(&mut self, side: PaneSide, entry: &BrowserEntry, cx: &mut Context<Self>) {
        if entry.is_directory() || entry.file_type == FileType::Symlink {
            match side {
                PaneSide::Local => self.load_local_dir(entry.path.clone(), cx),
                PaneSide::Remote => self.load_remote_dir(entry.path.clone(), cx),
            }
        } else {
            self.open_file_editor(side, entry.path.clone(), cx);
        }
    }
}
