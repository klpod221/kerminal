// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

impl SftpBrowserView {
    pub(in crate::components::sftp) fn create_folder(
        &mut self,
        side: PaneSide,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = name.trim().to_string();
        if !is_safe_entry_name(&trimmed) {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Invalid folder name", cx);
            });
            return;
        }
        self.overlay = SftpOverlay::None;

        let cur_path = self.pane(side).path.clone();
        match self.pane(side).endpoint.clone() {
            PaneEndpoint::Disconnected => {}
            PaneEndpoint::Local => {
                let target = Path::new(&cur_path).join(&trimmed);
                match std::fs::create_dir_all(&target) {
                    Ok(()) => self.reload_pane(side, cx),
                    Err(e) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Mkdir failed: {e}"), cx);
                        });
                    }
                }
            }
            PaneEndpoint::Remote { session_id, .. } => {
                let target = join_remote_path(&cur_path, &trimmed);
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .create_directory(session_id, target)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| match res {
                        Ok(()) => this.reload_pane(side, cx),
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

    pub(in crate::components::sftp) fn rename_entry(
        &mut self,
        side: PaneSide,
        old_path: String,
        new_name: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = new_name.trim().to_string();
        if !is_safe_entry_name(&trimmed) {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Invalid file or folder name", cx);
            });
            return;
        }
        self.overlay = SftpOverlay::None;

        let cur_path = self.pane(side).path.clone();
        match self.pane(side).endpoint.clone() {
            PaneEndpoint::Disconnected => {}
            PaneEndpoint::Local => {
                let parent = Path::new(&old_path)
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| Path::new(&cur_path).to_path_buf());
                let new_path = parent.join(&trimmed);
                match std::fs::rename(&old_path, &new_path) {
                    Ok(()) => self.reload_pane(side, cx),
                    Err(e) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Rename failed: {e}"), cx);
                        });
                    }
                }
            }
            PaneEndpoint::Remote { session_id, .. } => {
                let parent = parent_remote_path(&old_path);
                let new_path = join_remote_path(&parent, &trimmed);
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .rename(session_id, old_path, new_path)
                        .await
                        .map_err(|e| e.to_string());
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| match res {
                        Ok(()) => this.reload_pane(side, cx),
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

    pub(in crate::components::sftp) fn delete_entries(
        &mut self,
        side: PaneSide,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.overlay = SftpOverlay::None;
        if paths.is_empty() {
            return;
        }

        match self.pane(side).endpoint.clone() {
            PaneEndpoint::Disconnected => {}
            PaneEndpoint::Local => {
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
                self.reload_pane(side, cx);
            }
            PaneEndpoint::Remote { session_id, .. } => {
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let mut last_err = None;
                    for p in paths {
                        if let Err(e) = app_state
                            .sftp_service
                            .delete(session_id.clone(), p, true)
                            .await
                        {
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
                        this.reload_pane(side, cx);
                    });
                })
                .detach();
            }
        }
    }

    pub(in crate::components::sftp) fn chmod_entry(
        &mut self,
        side: PaneSide,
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

        let Some(sid) = self.pane(side).endpoint.session_id().map(str::to_string) else {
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
                    this.reload_pane(side, cx);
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

    pub(in crate::components::sftp) fn open_file_editor(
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

        match self.pane(side).endpoint.clone() {
            PaneEndpoint::Disconnected => {}
            PaneEndpoint::Local => {
                let path_clone = path.clone();
                let title_clone = title.clone();
                let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res =
                        tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, bool), String> {
                            use std::io::Read;
                            let meta =
                                std::fs::metadata(&path_clone).map_err(|e| e.to_string())?;
                            let truncated = meta.len() > MAX_EDIT_BYTES as u64;
                            let file =
                                std::fs::File::open(&path_clone).map_err(|e| e.to_string())?;
                            let mut buf =
                                Vec::with_capacity((meta.len() as usize).min(MAX_EDIT_BYTES));
                            file.take(MAX_EDIT_BYTES as u64)
                                .read_to_end(&mut buf)
                                .map_err(|e| e.to_string())?;
                            Ok((buf, truncated))
                        })
                        .await
                        .unwrap_or_else(|e| Err(format!("Read task error: {e}")));
                    let _ = tx.send(res).await;
                });

                cx.spawn(async move |this, cx| {
                    let Ok(res) = rx.recv().await else {
                        return;
                    };
                    let _ = this.update(cx, |this, cx| match res {
                        Ok((bytes, truncated)) => {
                            let is_binary = bytes.contains(&0);
                            let content = if is_binary {
                                String::new()
                            } else {
                                String::from_utf8_lossy(&bytes).to_string()
                            };
                            let ent_save = cx.entity().clone();
                            let title_for_ed = title_clone.clone();
                            let editor = cx.new(|cx| {
                                CodeEditor::new(&content, &title_for_ed, cx)
                                    .read_only(is_binary || truncated)
                                    .with_on_save(move |_, cx| {
                                        ent_save.update(cx, |this, cx| {
                                            this.save_open_file(false, cx);
                                        });
                                    })
                            });
                            this.overlay = SftpOverlay::FileEditor {
                                side,
                                path,
                                title: title_clone,
                                editor,
                                revision: None,
                                is_binary,
                                truncated,
                                saving: false,
                                conflict_error: None,
                                confirm_discard: false,
                            };
                            cx.notify();
                        }
                        Err(e) => {
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(ToastKind::Error, format!("Read failed: {e}"), cx);
                            });
                        }
                    });
                })
                .detach();
            }
            PaneEndpoint::Remote { session_id, .. } => {
                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                let path_req = path.clone();
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let res = app_state
                        .sftp_service
                        .read_text_file(session_id, path_req, MAX_EDIT_BYTES)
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
                                confirm_discard: false,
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

    pub(in crate::components::sftp) fn save_open_file(
        &mut self,
        force_overwrite: bool,
        cx: &mut Context<Self>,
    ) {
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
                (
                    *side,
                    path.clone(),
                    editor.clone(),
                    revision.clone(),
                    *is_binary || *truncated,
                )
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

        match self.pane(side).endpoint.clone() {
            PaneEndpoint::Disconnected => {
                if let SftpOverlay::FileEditor { saving, .. } = &mut self.overlay {
                    *saving = false;
                }
            }
            PaneEndpoint::Local => {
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
                        if let SftpOverlay::FileEditor {
                            saving,
                            editor,
                            confirm_discard,
                            ..
                        } = &mut this.overlay
                        {
                            *saving = false;
                            if res.is_ok() {
                                *confirm_discard = false;
                                editor.update(cx, |ed, cx| ed.mark_saved(cx));
                            }
                        }
                        match res {
                            Ok(()) => {
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(ToastKind::Success, "File saved", cx);
                                });
                                this.reload_pane(side, cx);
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
            PaneEndpoint::Remote { session_id, .. } => {
                let (tx, rx) = async_channel::bounded(1);
                tokio_rt.spawn(async move {
                    let req = WriteTextFileRequest {
                        session_id,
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
                                    confirm_discard,
                                    editor,
                                    ..
                                } = &mut this.overlay
                                {
                                    *saving = false;
                                    *revision = Some(resp.new_revision);
                                    *conflict_error = None;
                                    *confirm_discard = false;
                                    editor.update(cx, |ed, cx| ed.mark_saved(cx));
                                }
                                app_store(cx).update(cx, |s, cx| {
                                    s.push_toast(ToastKind::Success, "Remote file saved", cx);
                                });
                                this.reload_pane(side, cx);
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

    pub(in crate::components::sftp) fn reload_open_file(&mut self, cx: &mut Context<Self>) {
        let (side, path) = match &self.overlay {
            SftpOverlay::FileEditor { side, path, .. } => (*side, path.clone()),
            _ => return,
        };
        self.open_file_editor(side, path, cx);
    }

    pub(in crate::components::sftp) fn open_search_dialog(
        &mut self,
        side: PaneSide,
        cx: &mut Context<Self>,
    ) {
        if !self.pane(side).endpoint.is_remote() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "Remote search requires an SSH pane", cx);
            });
            return;
        }
        let ent = cx.entity().clone();
        let query_input = cx.new(|cx| {
            TextInput::new("Search text in remote directory...", cx)
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(q) = action {
                        ent.update(cx, |this, cx| this.run_remote_search(side, q, cx));
                    }
                })
        });
        self.overlay = SftpOverlay::SearchRemote {
            side,
            query_input,
            results: Vec::new(),
            searching: false,
        };
        cx.notify();
    }

    pub(in crate::components::sftp) fn run_remote_search(
        &mut self,
        side: PaneSide,
        query: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let Some(sid) = self.pane(side).endpoint.session_id().map(str::to_string) else {
            return;
        };
        if let SftpOverlay::SearchRemote { searching, .. } = &mut self.overlay {
            *searching = true;
            cx.notify();
        }

        let remote_path = self.pane(side).path.clone();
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

    pub(in crate::components::sftp) fn open_compare_dialog(&mut self, cx: &mut Context<Self>) {
        let Some((local_side, remote_side)) = self.local_remote_pair() else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Warning,
                    "Compare & Sync requires one Local pane and one Remote pane",
                    cx,
                );
            });
            return;
        };
        self.overlay = SftpOverlay::CompareSync {
            local_side,
            remote_side,
            diffs: Vec::new(),
            direction: SyncDirection::LocalToRemote,
            comparing: true,
            syncing: false,
        };
        cx.notify();
        self.run_compare_dirs(cx);
    }

    pub(in crate::components::sftp) fn run_compare_dirs(&mut self, cx: &mut Context<Self>) {
        let (local_side, remote_side) = match &self.overlay {
            SftpOverlay::CompareSync {
                local_side,
                remote_side,
                ..
            } => (*local_side, *remote_side),
            _ => return,
        };
        let Some(sid) = self
            .pane(remote_side)
            .endpoint
            .session_id()
            .map(str::to_string)
        else {
            return;
        };
        let local_path = self.pane(local_side).path.clone();
        let remote_path = self.pane(remote_side).path.clone();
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

    pub(in crate::components::sftp) fn run_sync_dirs(
        &mut self,
        direction: SyncDirection,
        cx: &mut Context<Self>,
    ) {
        let (local_side, remote_side) = match &self.overlay {
            SftpOverlay::CompareSync {
                local_side,
                remote_side,
                ..
            } => (*local_side, *remote_side),
            _ => return,
        };
        let Some(sid) = self
            .pane(remote_side)
            .endpoint
            .session_id()
            .map(str::to_string)
        else {
            return;
        };
        if let SftpOverlay::CompareSync { syncing, .. } = &mut self.overlay {
            *syncing = true;
            cx.notify();
        }
        let op = SyncOperation {
            direction,
            local_path: self.pane(local_side).path.clone(),
            remote_path: self.pane(remote_side).path.clone(),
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
                        this.reload_pane(local_side, cx);
                        this.reload_pane(remote_side, cx);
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
}
