// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod assets;
mod bridge;
mod components;
mod ipc;
mod notifications;
mod palette;
mod security;
mod shortcuts;
mod single_instance;
mod state;
mod tray;
pub use kerminal_term as terminal;
pub use klpod221_ui::{theme, ui};
mod workspace;

use crate::bridge::emitter::{NativeEventEmitter, UiEvent};
use klpod221_gpui::TokioRuntime;
use klpod221_ui::{CompositeAssetSource, UiKitAssets};
use crate::components::shell::AppShell;
use crate::state::{app_store, AppStore, AppStoreHandle};
use crate::tray::TrayAction;
use crate::workspace::{workspace_store, WorkspaceStore, WorkspaceStoreHandle};
use gpui::{
    actions, px, size, App, AppContext, Bounds, Menu, MenuItem,
    WindowBounds, WindowOptions,
};
use kerminal_core::state::AppState;
use kerminal_mcp::{McpOutputBuffer, McpRuntimeController};
use std::sync::Arc;

actions!(kerminal, [Quit]);

fn open_main_window(cx: &mut App) {
    let ws = workspace_store(cx);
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

    let task = cx.open_window(window_options, move |window, cx| {
        window.on_window_should_close(cx, move |window, cx| {
            let tray_active = cx
                .try_global::<tray::TrayGlobal>()
                .is_some_and(|g| g.0.is_active());
            let keep_bg = tray_active
                && app_store(cx).read(cx).keep_running_in_background
                && cx.windows().len() <= 1;
            if keep_bg {
                #[cfg(target_os = "macos")]
                cx.hide();
                #[cfg(not(target_os = "macos"))]
                window.minimize_window();
                log::debug!(
                    "Window close intercepted; keeping Kerminal running in background (system tray)."
                );
                return false;
            }
            true
        });

        let shell = cx.new(AppShell::new);
        if let Some(focus) = ws.read(cx).active_terminal_focus_handle(cx) {
            window.focus(&focus, cx);
        }
        shell
    });
    cx.spawn(async move |_cx| {
        if let Err(e) = task.await {
            log::error!("Failed to open GPUI window: {e}");
        }
    })
    .detach();
    cx.activate(true);
}

fn shutdown_services(
    cx: &mut App,
    state: &Arc<AppState>,
    mcp: &Arc<McpRuntimeController>,
    ipc_server: &Arc<tokio::sync::Mutex<Option<ipc::server::IpcServerHandle>>>,
    rt: &Arc<TokioRuntime>,
) {
    let ws = workspace_store(cx);
    ws.update(cx, |w, cx| w.close_all_terminals(cx));
    let st = state.clone();
    let mcp = mcp.clone();
    let ipc_server = ipc_server.clone();
    let rt = rt.clone();
    rt.block_on(async move {
        st.terminal_manager.close_all().await;
        if let Some(handle) = ipc_server.lock().await.take() {
            handle.stop().await;
        }
        mcp.stop().await;
        st.tunnel_service.shutdown_all().await;
        st.sftp_transfer_manager.shutdown();
        let _ = st.sync_service.shutdown().await;
    });
}

fn should_detach(opts: &kerminal_cli::GuiLaunchOptions) -> bool {
    use std::io::IsTerminal;
    if opts.foreground
        || std::env::var_os("KERMINAL_DETACHED").is_some()
        || std::env::var_os("CARGO").is_some()
    {
        return false;
    }
    std::io::stdin().is_terminal() || std::io::stdout().is_terminal()
}

fn spawn_detached(raw_args: &[String]) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(raw_args)
        .env("KERMINAL_DETACHED", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid()` is async-signal-safe and detaches the child into its own session
        // so closing the launching terminal does not send SIGHUP to the GUI process.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS);
    }

    cmd.spawn().map(|_| ())
}

fn forward_to_existing_instance(opts: &kerminal_cli::GuiLaunchOptions) {
    let sock = kerminal_cli::ipc::resolve_socket_path();
    let payload = serde_json::json!({
        "cwd": opts.cwd,
        "command": opts.command,
        "title": opts.title,
        "newWindow": opts.new_window,
    });
    if let Err(err) = kerminal_cli::ipc::send_request(&sock, "window_open", payload) {
        log::warn!("Another Kerminal instance is running, but IPC forwarding failed: {err}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let launch_opts = match kerminal_cli::parse_args(&args[1..]) {
        Ok(kerminal_cli::CliAction::Help) => {
            println!("{}", kerminal_cli::help_text());
            return;
        }
        Ok(kerminal_cli::CliAction::Version) => {
            println!("{}", kerminal_cli::version_text());
            return;
        }
        Ok(kerminal_cli::CliAction::Ctl(ctl_args)) => {
            std::process::exit(kerminal_cli::ctl::run(&ctl_args));
        }
        Ok(kerminal_cli::CliAction::Headless(headless_cmd)) => {
            std::process::exit(kerminal_cli::run_headless(headless_cmd));
        }
        Ok(kerminal_cli::CliAction::Gui(opts)) => opts,
        Err(err) => {
            eprintln!("kerminal: {err}");
            std::process::exit(2);
        }
    };

    if should_detach(&launch_opts) {
        if std::env::var_os("KERMINAL_ALLOW_MULTI_INSTANCE").is_none() {
            match single_instance::acquire() {
                Some(guard) => drop(guard),
                None => {
                    forward_to_existing_instance(&launch_opts);
                    return;
                }
            }
        }
        if spawn_detached(&args[1..]).is_ok() {
            return;
        }
    }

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

    let _log_guard = klpod221_core::logging::init(&klpod221_core::logging::LogConfig::new(
        "com.klpod221.kerminal",
        "kerminal.log",
        "warn,kerminal=info,kerminal_core=info,kerminal_mcp=info,kerminal_term=info,klpod221_ui=info",
    ));

    let _instance_guard = if std::env::var_os("KERMINAL_ALLOW_MULTI_INSTANCE").is_some() {
        None
    } else {
        match single_instance::acquire() {
            Some(guard) => Some(guard),
            None => {
                forward_to_existing_instance(&launch_opts);
                return;
            }
        }
    };

    let tokio_rt = Arc::new(TokioRuntime::new("kerminal-tokio", 16).expect("Failed to initialize Tokio runtime"));
    kerminal_core::utils::set_runtime_handle(tokio_rt.handle());
    let app_state = Arc::new(
        tokio_rt
            .block_on(AppState::new())
            .expect("Failed to initialize kerminal-core AppState"),
    );

    let (ui_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
    let mcp_output_buffer = Arc::new(McpOutputBuffer::new());
    let emitter = NativeEventEmitter::new(ui_tx, mcp_output_buffer.clone());
    tokio_rt.block_on(app_state.start_background_services(emitter.clone()));

    let (ipc_handle, ipc_socket_path) = match tokio_rt.block_on(ipc::server::start(
        app_state.clone(),
        mcp_output_buffer.clone(),
        emitter.clone(),
    )) {
        Ok(handle) => {
            let path = handle.socket_path().to_path_buf();
            (Some(handle), Some(path))
        }
        Err(e) => {
            log::warn!("Failed to start local IPC server: {e}");
            (None, None)
        }
    };
    let ipc_server = Arc::new(tokio::sync::Mutex::new(ipc_handle));

    let mcp_controller = Arc::new(McpRuntimeController::new(
        app_state.clone(),
        mcp_output_buffer,
        emitter.clone(),
    ));
    if mcp_controller.settings().enabled {
        let mcp_start = mcp_controller.clone();
        tokio_rt.spawn(async move {
            if let Err(e) = mcp_start.start().await {
                log::warn!("Failed to auto-start MCP HTTP server: {e}");
            }
        });
    }

    let rt_for_app = tokio_rt.clone();
    let app_state_for_app = app_state.clone();
    let emitter_for_app = emitter.clone();
    let mcp_for_app = mcp_controller.clone();
    let ipc_for_app = ipc_server.clone();
    let ipc_path_for_app = ipc_socket_path.clone();

    gpui_platform::application()
        .with_assets(CompositeAssetSource::new(assets::KerminalAssets, UiKitAssets))
        .run(move |cx: &mut App| {
            if let Err(err) = cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(
                assets::FIRA_CODE_NERD_FONT,
            )]) {
                log::warn!("Failed to register bundled FiraCode Nerd Font: {err}");
            }

            klpod221_gpui::apply_theme(cx, false, palette::DEFAULT_ACCENT_HEX);

            let shutdown_state = app_state_for_app.clone();
            let shutdown_mcp = mcp_for_app.clone();
            let shutdown_ipc = ipc_for_app.clone();
            let shutdown_rt = rt_for_app.clone();
            cx.on_window_closed(move |cx, _window_id| {
                if cx.windows().is_empty() {
                    let tray_active = cx
                        .try_global::<tray::TrayGlobal>()
                        .is_some_and(|g| g.0.is_active());
                    let keep_bg =
                        tray_active && app_store(cx).read(cx).keep_running_in_background;
                    if keep_bg {
                        log::debug!("Window closed; keeping Kerminal running in system tray.");
                        return;
                    }
                    shutdown_services(cx, &shutdown_state, &shutdown_mcp, &shutdown_ipc, &shutdown_rt);
                    cx.spawn(async move |cx| {
                        let _ = cx.update(|cx| cx.quit());
                    })
                    .detach();
                }
            })
            .detach();

            let quit_state = app_state_for_app.clone();
            let quit_mcp = mcp_for_app.clone();
            let quit_ipc = ipc_for_app.clone();
            let quit_rt = rt_for_app.clone();
            cx.on_action(move |_: &Quit, cx: &mut App| {
                shutdown_services(cx, &quit_state, &quit_mcp, &quit_ipc, &quit_rt);
                cx.quit();
            });

            cx.set_menus(vec![Menu {
                name: "Kerminal".into(),
                items: vec![MenuItem::action("Quit Kerminal", Quit)],
                disabled: false,
            }]);

            let store = cx.new(|_| {
                AppStore::new(
                    app_state_for_app.clone(),
                    rt_for_app.clone(),
                    emitter_for_app.clone(),
                    mcp_for_app.clone(),
                    ipc_path_for_app.clone(),
                )
            });
            store.update(cx, |s, cx| s.check_auth_status(cx));
            cx.set_global(AppStoreHandle(store.clone()));

            let (mut tray_handle, tray_rx) = tray::TrayHandle::new();
            if store.read(cx).keep_running_in_background {
                if let Err(e) = tray_handle.set_enabled(true) {
                    log::warn!("System tray unavailable: {e}");
                }
            }
            cx.set_global(tray::TrayGlobal(tray_handle));
            let tray_state = app_state_for_app.clone();
            let tray_mcp = mcp_for_app.clone();
            let tray_ipc = ipc_for_app.clone();
            let tray_rt = rt_for_app.clone();
            cx.spawn(async move |cx| {
                while let Ok(action) = tray_rx.recv().await {
                    let _ = cx.update(|cx| match action {
                        TrayAction::Show => {
                            if cx.windows().is_empty() {
                                open_main_window(cx);
                            } else {
                                if let Some(w) = cx.windows().first().cloned() {
                                    let _ = w.update(cx, |_, window, _| {
                                        window.activate_window();
                                    });
                                }
                                cx.activate(true);
                            }
                        }
                        TrayAction::Quit => {
                            shutdown_services(cx, &tray_state, &tray_mcp, &tray_ipc, &tray_rt);
                            cx.quit();
                        }
                    });
                }
            })
            .detach();

            let (open_win_tx, open_win_rx) = async_channel::unbounded::<()>();
            cx.spawn(async move |cx| {
                while open_win_rx.recv().await.is_ok() {
                    let _ = cx.update(|cx| open_main_window(cx));
                }
            })
            .detach();

            let startup = Some(launch_opts.clone());
            let ws = cx.new(|cx| {
                let mut store = WorkspaceStore::new(ui_rx.clone(), cx);
                store.open_window_tx = Some(open_win_tx);
                store.pending_startup_launch = startup;
                store
            });
            cx.set_global(WorkspaceStoreHandle(ws.clone()));

            if store.read(cx).auth_gate == crate::state::AuthGateState::Unlocked {
                ws.update(cx, |w, cx| w.ensure_initial_tab(cx));
            }

            open_main_window(cx);
        });
}
