// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::workspace::store::WorkspaceStore;
use gpui::{App, Context};
use kerminal_core::models::terminal::profile::{
    CreateTerminalProfileRequest, TerminalProfile, UpdateTerminalProfileRequest,
};

impl WorkspaceStore {
    pub fn default_profile(&self) -> Option<TerminalProfile> {
        self.profiles.iter().find(|p| p.is_default).cloned()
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

    pub fn toggle_default_profile(
        &mut self,
        id: &str,
        is_currently_default: bool,
        cx: &mut Context<Self>,
    ) {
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
