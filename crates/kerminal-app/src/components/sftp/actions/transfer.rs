// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn is_descendant_remote(parent: &str, candidate: &str) -> bool {
    let p = parent.trim_end_matches('/');
    let c = candidate.trim_end_matches('/');
    if p.is_empty() || p == "/" {
        return true;
    }
    c == p || c.starts_with(&format!("{p}/"))
}

fn copy_local_dir_rec(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_local_dir_rec(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

impl SftpBrowserView {
    pub(in crate::components::sftp) fn transfer_paths(
        &mut self,
        from: PaneSide,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let to = from.opposite();
        let src_ep = self.pane(from).endpoint.clone();
        let dst_ep = self.pane(to).endpoint.clone();
        let dst_root = self.pane(to).path.clone();

        match (src_ep, dst_ep) {
            (PaneEndpoint::Local, PaneEndpoint::Local) => {
                self.copy_local_to_local(to, paths, dst_root, cx);
            }
            (
                PaneEndpoint::Local,
                PaneEndpoint::Remote {
                    session_id: dst_sid,
                    ..
                },
            ) => {
                self.upload_local_to_remote(to, dst_sid, paths, dst_root, cx);
            }
            (
                PaneEndpoint::Remote {
                    session_id: src_sid,
                    ..
                },
                PaneEndpoint::Local,
            ) => {
                self.download_remote_to_local(to, src_sid, paths, dst_root, cx);
            }
            (
                PaneEndpoint::Remote {
                    session_id: src_sid,
                    ..
                },
                PaneEndpoint::Remote {
                    session_id: dst_sid,
                    ..
                },
            ) => {
                self.copy_remote_to_remote(to, src_sid, dst_sid, paths, dst_root, cx);
            }
            _ => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Warning,
                        "Connect both panes before transferring",
                        cx,
                    );
                });
            }
        }
    }

    pub(in crate::components::sftp) fn handle_external_drop(
        &mut self,
        target_side: PaneSide,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let dst_root = self.pane(target_side).path.clone();
        match self.pane(target_side).endpoint.clone() {
            PaneEndpoint::Local => {
                self.copy_local_to_local(target_side, paths, dst_root, cx);
            }
            PaneEndpoint::Remote { session_id, .. } => {
                self.upload_local_to_remote(target_side, session_id, paths, dst_root, cx);
            }
            PaneEndpoint::Disconnected => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Warning, "Connect this pane first", cx);
                });
            }
        }
    }

    fn copy_local_to_local(
        &mut self,
        dst_side: PaneSide,
        paths: Vec<String>,
        dest_root: String,
        cx: &mut Context<Self>,
    ) {
        let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                let mut copied = 0usize;
                let dest_dir = Path::new(&dest_root);
                for src_str in paths {
                    let src = Path::new(&src_str);
                    if src.parent() == Some(dest_dir) {
                        continue;
                    }
                    let Some(name) = src.file_name() else {
                        continue;
                    };
                    let dst = dest_dir.join(name);
                    if src.is_dir() {
                        if dest_dir.starts_with(src) {
                            return Err(format!(
                                "Cannot copy folder '{}' into itself",
                                src.display()
                            ));
                        }
                        copy_local_dir_rec(src, &dst).map_err(|e| e.to_string())?;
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
                        s.push_toast(ToastKind::Success, format!("Copied {n} item(s)"), cx);
                    });
                    this.reload_pane(dst_side, cx);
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

    fn upload_local_to_remote(
        &mut self,
        dst_side: PaneSide,
        dst_sid: String,
        local_paths: Vec<String>,
        remote_root: String,
        cx: &mut Context<Self>,
    ) {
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
                    .create_directory(dst_sid.clone(), rdir)
                    .await;
            }

            let mut queued = 0usize;
            let mut last_err = None;
            for (lp, rp) in files_to_upload {
                match app_state
                    .sftp_transfer_manager
                    .upload_file(dst_sid.clone(), lp, rp, Some(emitter.clone()))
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
                this.reload_pane(dst_side, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn download_remote_to_local(
        &mut self,
        dst_side: PaneSide,
        src_sid: String,
        remote_paths: Vec<String>,
        local_root: String,
        cx: &mut Context<Self>,
    ) {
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
                match app_state
                    .sftp_service
                    .stat(src_sid.clone(), rp.clone())
                    .await
                {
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
                                .list_directory(src_sid.clone(), cur_remote.clone())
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
                    .download_file(src_sid.clone(), rp, lp, Some(emitter.clone()))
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
                this.reload_pane(dst_side, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn copy_remote_to_remote(
        &mut self,
        dst_side: PaneSide,
        src_sid: String,
        dst_sid: String,
        remote_paths: Vec<String>,
        dst_root: String,
        cx: &mut Context<Self>,
    ) {
        let same_session = src_sid == dst_sid;
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let mut copied = 0usize;
            let mut last_err = None;

            for src_path in remote_paths {
                let name = src_path.rsplit('/').next().unwrap_or("item");
                if name.is_empty() {
                    continue;
                }
                if same_session && parent_remote_path(&src_path) == dst_root.trim_end_matches('/') {
                    continue;
                }
                match app_state
                    .sftp_service
                    .stat(src_sid.clone(), src_path.clone())
                    .await
                {
                    Ok(entry) if entry.is_directory() => {
                        if same_session && is_descendant_remote(&src_path, &dst_root) {
                            last_err = Some(format!("Cannot copy folder '{name}' into itself"));
                            continue;
                        }
                        let root_dst = join_remote_path(&dst_root, name);
                        let mut stack = vec![(src_path, root_dst)];
                        while let Some((cur_src, cur_dst)) = stack.pop() {
                            if let Err(e) = app_state
                                .sftp_service
                                .create_directory(dst_sid.clone(), cur_dst.clone())
                                .await
                            {
                                last_err = Some(e.to_string());
                                continue;
                            }
                            match app_state
                                .sftp_service
                                .list_directory(src_sid.clone(), cur_src)
                                .await
                            {
                                Ok(children) => {
                                    for child in children {
                                        let child_dst = join_remote_path(&cur_dst, &child.name);
                                        if child.is_directory() {
                                            stack.push((child.path, child_dst));
                                        } else {
                                            match app_state
                                                .sftp_service
                                                .copy_between_sessions(
                                                    src_sid.clone(),
                                                    child.path,
                                                    dst_sid.clone(),
                                                    child_dst,
                                                )
                                                .await
                                            {
                                                Ok(()) => copied += 1,
                                                Err(e) => last_err = Some(e.to_string()),
                                            }
                                        }
                                    }
                                }
                                Err(e) => last_err = Some(e.to_string()),
                            }
                        }
                    }
                    Ok(_) => {
                        let dst_path = join_remote_path(&dst_root, name);
                        match app_state
                            .sftp_service
                            .copy_between_sessions(
                                src_sid.clone(),
                                src_path,
                                dst_sid.clone(),
                                dst_path,
                            )
                            .await
                        {
                            Ok(()) => copied += 1,
                            Err(e) => last_err = Some(e.to_string()),
                        }
                    }
                    Err(e) => last_err = Some(e.to_string()),
                }
            }

            let _ = tx.send((copied, last_err)).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok((copied, last_err)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(err) = last_err {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Remote copy error: {err}"), cx);
                    });
                } else if copied > 0 {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Success,
                            format!("Copied {copied} remote file(s)"),
                            cx,
                        );
                    });
                }
                this.reload_pane(dst_side, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::components::sftp) fn refresh_transfers_once(&mut self, cx: &mut Context<Self>) {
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

    pub(in crate::components::sftp) fn start_transfer_polling(&mut self, cx: &mut Context<Self>) {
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
                        crate::notifications::send_os_notification(
                            "SFTP Transfer Complete",
                            "Your file transfer has finished.",
                        );
                        this.reload_both_panes(cx);
                    }

                    if !has_active {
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

    pub(in crate::components::sftp) fn transfer_action(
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
}
