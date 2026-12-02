// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod assets;
mod bridge;
mod components;
mod security;
mod shortcuts;
mod state;
mod terminal;
mod theme;
mod ui;

use crate::bridge::emitter::{NativeEventEmitter, UiEvent};
use crate::bridge::runtime::TokioRuntime;
use crate::components::shell::AppShell;
use crate::components::terminal::TerminalView;
use crate::state::{AppStore, AppStoreHandle};
use crate::terminal::session::{PtyWriteCallback, TerminalSession};
use gpui::{px, size, App, AppContext, Application, Bounds, Focusable, WindowBounds, WindowOptions};
use kerminal_core::models::terminal::{
    CreateTerminalRequest, LocalConfig, TerminalConfig, TerminalType, WriteTerminalRequest,
};
use kerminal_core::state::AppState;
use std::sync::{Arc, OnceLock};

fn main() {
    env_logger::init();

    let tokio_rt = Arc::new(TokioRuntime::new().expect("Failed to initialize Tokio runtime"));
    let app_state = Arc::new(
        tokio_rt
            .block_on(AppState::new())
            .expect("Failed to initialize kerminal-core AppState"),
    );

    let (ui_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
    let (wakeup_tx, wakeup_rx) = async_channel::bounded::<()>(1);

    let emitter = NativeEventEmitter::new(ui_tx);
    tokio_rt.block_on(app_state.start_background_services(emitter.clone()));

    let terminal_manager = app_state.terminal_manager.clone();

    let created = tokio_rt
        .block_on(terminal_manager.create_terminal(
            CreateTerminalRequest {
                config: TerminalConfig {
                    terminal_type: TerminalType::Local,
                    local_config: Some(LocalConfig::default()),
                    ssh_profile_id: None,
                    terminal_profile_id: None,
                    ssh_config_host: None,
                    ssh_config_password: None,
                },
                title: Some("Local Terminal".to_string()),
            },
            Some(emitter.clone()),
        ))
        .expect("Failed to create initial local terminal");

    let terminal_id = created.terminal_id;

    let pty_write_cell: Arc<OnceLock<PtyWriteCallback>> = Arc::new(OnceLock::new());
    let tm_for_write = terminal_manager.clone();
    let rt_for_write = tokio_rt.clone();
    let tid_for_write = terminal_id.clone();
    let _ = pty_write_cell.set(Arc::new(move |text: String| {
        let manager = tm_for_write.clone();
        let tid = tid_for_write.clone();
        rt_for_write.spawn(async move {
            let _ = manager
                .write_to_terminal(WriteTerminalRequest {
                    terminal_id: tid,
                    data: text,
                })
                .await;
        });
    }));

    let pty_write_cb = pty_write_cell
        .get()
        .expect("pty_write_cb initialized")
        .clone();
    let session = TerminalSession::new(80, 24, wakeup_tx, pty_write_cb);
    emitter.register_session(terminal_id.clone(), session.clone());

    let tid_for_app = terminal_id.clone();
    let tm_for_app = terminal_manager.clone();
    let rt_for_app = tokio_rt.clone();
    let app_state_for_app = app_state.clone();

    Application::new()
        .with_assets(assets::KerminalAssets)
        .run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let store = cx.new(|_| {
            let mut s = AppStore::new(app_state_for_app.clone(), rt_for_app.clone());
            s.active_terminal_id = Some(tid_for_app.clone());
            s
        });
        cx.set_global(AppStoreHandle(store));

        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let window_options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Kerminal Native".into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let tid = tid_for_app.clone();
        let tm = tm_for_app.clone();
        let rt = rt_for_app.clone();
        let sess = session.clone();
        let w_rx = wakeup_rx.clone();
        let u_rx = ui_rx.clone();

        cx.open_window(window_options, move |window, cx| {
            let term_view =
                cx.new(|cx| TerminalView::new(tid, sess, tm, rt, w_rx, u_rx, cx));

            let shell = cx.new(|cx| AppShell::new(term_view.clone(), cx));
            let term_focus = term_view.read(cx).focus_handle(cx);
            window.focus(&term_focus);
            shell
        })
        .expect("Failed to open GPUI window");

        cx.activate(true);
    });

    emitter.unregister_session(&terminal_id);
    let _ = tokio_rt.block_on(terminal_manager.close_terminal(terminal_id));
}
