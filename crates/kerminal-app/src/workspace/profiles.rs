// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::workspace::store::WorkspaceStore;
use gpui::Context;
use kerminal_core::models::terminal::profile::{
    CreateTerminalProfileRequest, TerminalProfile, UpdateTerminalProfileRequest,
};

impl WorkspaceStore {
    pub fn default_profile(&self) -> Option<TerminalProfile> {
        self.profiles.iter().find(|p| p.is_default).cloned()
    }

    pub fn load_profiles_async(&mut self, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let db = app_state.database_service.lock().await;
                db.list_terminal_profiles().await.ok()
            },
            |this, maybe, cx| {
                if let Some(list) = maybe {
                    this.profiles = list;
                    cx.notify();
                }
            },
        );
    }

    pub fn create_profile(
        &mut self,
        request: CreateTerminalProfileRequest,
        cx: &mut Context<Self>,
    ) {
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let db = app_state.database_service.lock().await;
                db.create_terminal_profile(request)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.load_profiles_async(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Terminal profile created", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Failed to save profile: {err}"), cx);
                    });
                }
            },
        );
    }

    pub fn update_profile(
        &mut self,
        id: &str,
        request: UpdateTerminalProfileRequest,
        cx: &mut Context<Self>,
    ) {
        let id = id.to_string();
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let db = app_state.database_service.lock().await;
                db.update_terminal_profile(&id, request)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.load_profiles_async(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Terminal profile updated", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Failed to save profile: {err}"), cx);
                    });
                }
            },
        );
    }

    pub fn delete_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_string();
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let db = app_state.database_service.lock().await;
                db.delete_terminal_profile(&id)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.load_profiles_async(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Info, "Terminal profile deleted", cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                    });
                }
            },
        );
    }

    pub fn toggle_default_profile(
        &mut self,
        id: &str,
        is_currently_default: bool,
        cx: &mut Context<Self>,
    ) {
        let id = id.to_string();
        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let db = app_state.database_service.lock().await;
                let res = if is_currently_default {
                    db.clear_default_terminal_profile().await
                } else {
                    db.set_default_terminal_profile(&id).await
                };
                res.map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => this.load_profiles_async(cx),
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Error,
                            format!("Failed to update default: {err}"),
                            cx,
                        );
                    });
                }
            },
        );
    }
}
