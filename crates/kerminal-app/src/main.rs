// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod assets;
mod bridge;
mod components;
mod logging;
mod notifications;
mod security;
mod shortcuts;
mod single_instance;
mod state;
pub use kerminal_term as terminal;
pub use kerminal_ui::{theme, ui};
mod workspace;

use crate::bridge::emitter::{NativeEventEmitter, UiEvent};
use crate::bridge::runtime::TokioRuntime;
use crate::components::shell::AppShell;
use crate::state::{AppStore, AppStoreHandle};
use crate::workspace::{workspace_store, WorkspaceStore, WorkspaceStoreHandle};
use gpui::{
    actions, px, size, App, AppContext, Application, Bounds, Menu, MenuItem, WindowBounds,
    WindowOptions,
};
use kerminal_core::state::AppState;
use std::sync::Arc;

actions!(kerminal, [Quit]);

fn shutdown_services(cx: &mut App, state: &Arc<AppState>, rt: &Arc<TokioRuntime>) {
    let ws = workspace_store(cx);
    ws.update(cx, |w, cx| w.close_all_terminals(cx));
    let st = state.clone();
    let rt = rt.clone();
    rt.block_on(async move {
        st.tunnel_service.shutdown_all().await;
        st.sftp_transfer_manager.shutdown();
        let _ = st.sync_service.shutdown().await;
    });
}

fn main() {
    // WSLg Weston exposes xdg_wm_base v1 while gpui 0.2.2 Wayland requires v2..=5;
    // transparently fall back to WSLg's XWayland DISPLAY so `cargo run` works out of the box.
    if (std::env::var_os("WSL_DISTRO_NAME").is_some() || std::path::Path::new("/mnt/wslg").exists())
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::remove_var("WAYLAND_DISPLAY");
        if std::env::var_os("DISPLAY").is_none() {
            std::env::set_var("DISPLAY", ":0");
        }
    }

    let _log_guard = logging::init();

    let _instance_guard = if std::env::var_os("KERMINAL_ALLOW_MULTI_INSTANCE").is_some() {
        None
    } else {
        match single_instance::acquire() {
            Some(guard) => Some(guard),
            None => {
                log::info!("Another Kerminal instance is already running; exiting.");
                return;
            }
        }
    };

    let tokio_rt = Arc::new(TokioRuntime::new().expect("Failed to initialize Tokio runtime"));
    kerminal_core::utils::set_runtime_handle(tokio_rt.handle());
    let app_state = Arc::new(
        tokio_rt
            .block_on(AppState::new())
            .expect("Failed to initialize kerminal-core AppState"),
    );

    let (ui_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
    let emitter = NativeEventEmitter::new(ui_tx);
    tokio_rt.block_on(app_state.start_background_services(emitter.clone()));

    let rt_for_app = tokio_rt.clone();
    let app_state_for_app = app_state.clone();
    let emitter_for_app = emitter.clone();

    Application::new()
        .with_assets(assets::KerminalAssets)
        .run(move |cx: &mut App| {
            if let Err(err) = cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(
                assets::FIRA_CODE_NERD_FONT,
            )]) {
                log::warn!("Failed to register bundled FiraCode Nerd Font: {err}");
            }

            let shutdown_state = app_state_for_app.clone();
            let shutdown_rt = rt_for_app.clone();
            cx.on_window_closed(move |cx| {
                if cx.windows().is_empty() {
                    shutdown_services(cx, &shutdown_state, &shutdown_rt);
                    cx.spawn(async move |cx| {
                        let _ = cx.update(|cx| cx.quit());
                    })
                    .detach();
                }
            })
            .detach();

            let quit_state = app_state_for_app.clone();
            let quit_rt = rt_for_app.clone();
            cx.on_action(move |_: &Quit, cx: &mut App| {
                shutdown_services(cx, &quit_state, &quit_rt);
                cx.quit();
            });

            cx.set_menus(vec![Menu {
                name: "Kerminal".into(),
                items: vec![MenuItem::action("Quit Kerminal", Quit)],
            }]);

            let store = cx.new(|_| {
                AppStore::new(
                    app_state_for_app.clone(),
                    rt_for_app.clone(),
                    emitter_for_app.clone(),
                )
            });
            store.update(cx, |s, cx| s.check_auth_status(cx));
            cx.set_global(AppStoreHandle(store.clone()));

            let ws = cx.new(|cx| WorkspaceStore::new(ui_rx.clone(), cx));
            cx.set_global(WorkspaceStoreHandle(ws.clone()));

            if store.read(cx).auth_gate == crate::state::AuthGateState::Unlocked {
                ws.update(cx, |w, cx| w.ensure_initial_tab(cx));
            }

            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            let window_options = WindowOptions {
                app_id: Some("com.klpod221.Kerminal".to_string()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Kerminal".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            cx.open_window(window_options, move |window, cx| {
                let shell = cx.new(AppShell::new);
                if let Some(focus) = ws.read(cx).active_terminal_focus_handle(cx) {
                    window.focus(&focus);
                }
                shell
            })
            .expect("Failed to open GPUI window");

            cx.activate(true);
        });
}
