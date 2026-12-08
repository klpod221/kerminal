// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

impl SftpBrowserView {
    pub(in crate::components::sftp) fn upload_paths(&mut self, local_paths: Vec<String>, cx: &mut Context<Self>) {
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

    pub(in crate::components::sftp) fn download_paths(&mut self, remote_paths: Vec<String>, cx: &mut Context<Self>) {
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

    pub(in crate::components::sftp) fn copy_external_to_local(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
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
                        let lp = this.local_path.clone();
                        this.load_local_dir(lp, cx);
                        if this.session_id.is_some() {
                            let rp = this.remote_path.clone();
                            this.load_remote_dir(rp, cx);
                        }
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
