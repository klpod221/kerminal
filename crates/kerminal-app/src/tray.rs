// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use image::imageops::FilterType;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Quit,
}

pub struct TrayHandle {
    tray: Option<TrayIcon>,
    listener_started: bool,
    action_tx: async_channel::Sender<TrayAction>,
}

pub struct TrayGlobal(pub TrayHandle);
impl gpui::Global for TrayGlobal {}

fn load_tray_icon() -> Result<Icon, String> {
    let img = image::load_from_memory(crate::assets::LOGO_BYTES)
        .map_err(|e| format!("Failed to decode logo PNG: {e}"))?;
    let resized = img.resize_exact(32, 32, FilterType::Triangle).to_rgba8();
    Icon::from_rgba(resized.into_raw(), 32, 32)
        .map_err(|e| format!("Failed to build tray icon: {e}"))
}

impl TrayHandle {
    /// Creates a lazy tray controller without showing an OS tray icon yet.
    pub fn new() -> (Self, async_channel::Receiver<TrayAction>) {
        let (action_tx, action_rx) = async_channel::unbounded::<TrayAction>();
        (
            Self {
                tray: None,
                listener_started: false,
                action_tx,
            },
            action_rx,
        )
    }

    /// Returns `true` when the OS tray icon is currently active/visible.
    pub fn is_active(&self) -> bool {
        self.tray.is_some()
    }

    /// Shows or hides (drops) the OS system tray icon dynamically.
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), String> {
        if !enabled {
            self.tray = None;
            return Ok(());
        }

        if self.tray.is_some() {
            return Ok(());
        }

        let icon = load_tray_icon()?;

        let menu = Menu::new();
        let show_item = MenuItem::with_id("tray-show", "Show Kerminal", true, None);
        let quit_item = MenuItem::with_id("tray-quit", "Quit Kerminal", true, None);
        menu.append(&show_item)
            .map_err(|e| format!("Failed to append tray menu item: {e}"))?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| format!("Failed to append tray separator: {e}"))?;
        menu.append(&quit_item)
            .map_err(|e| format!("Failed to append tray quit item: {e}"))?;

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Kerminal")
            .with_icon(icon)
            .build()
            .map_err(|e| format!("Failed to create tray icon: {e}"))?;

        self.tray = Some(tray);

        if !self.listener_started {
            let tx_menu = self.action_tx.clone();
            std::thread::Builder::new()
                .name("kerminal-tray-menu".to_string())
                .spawn(move || {
                    let menu_rx = MenuEvent::receiver();
                    while let Ok(event) = menu_rx.recv() {
                        match event.id.as_ref() {
                            "tray-show" => {
                                let _ = tx_menu.send_blocking(TrayAction::Show);
                            }
                            "tray-quit" => {
                                let _ = tx_menu.send_blocking(TrayAction::Quit);
                            }
                            _ => {}
                        }
                    }
                })
                .map_err(|e| format!("Failed to spawn tray menu thread: {e}"))?;

            let tx_click = self.action_tx.clone();
            std::thread::Builder::new()
                .name("kerminal-tray-click".to_string())
                .spawn(move || {
                    let icon_rx = TrayIconEvent::receiver();
                    while let Ok(event) = icon_rx.recv() {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let _ = tx_click.send_blocking(TrayAction::Show);
                        }
                    }
                })
                .map_err(|e| format!("Failed to spawn tray click thread: {e}"))?;

            self.listener_started = true;
        }

        Ok(())
    }
}
