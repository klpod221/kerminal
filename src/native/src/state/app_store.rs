// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::runtime::TokioRuntime;
use crate::security::DangerousCommandPattern;
use crate::shortcuts::{ShortcutAction, ShortcutRegistry};
use crate::theme::{CustomTheme, ThemePalette};
use gpui::{App, Context, Entity, Global};
use kerminal_core::core::ssh_host_key::SshHostKeyInspection;
use kerminal_core::models::terminal::WriteTerminalRequest;
use kerminal_core::services::settings::SettingsStore;
use kerminal_core::state::AppState;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Dashboard,
    Workspace,
    Sftp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    CommandPalette,
    ThemeSelector,
    FontSettings,
    KeyboardShortcuts,
    BackupRestore,
    About,
    DangerousCommand,
    HistorySearch,
    #[allow(dead_code)]
    SshHostKey,
}

#[derive(Debug, Clone)]
pub struct PendingDangerousCommand {
    pub terminal_id: String,
    pub command: String,
    pub pattern: DangerousCommandPattern,
    pub affected_terminals: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PendingSshHostKey {
    pub host: String,
    pub port: u16,
    pub inspection: SshHostKeyInspection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
}

/// Persistent UI & terminal settings backed by `kerminal_core::services::settings::SettingsStore`.
pub struct SettingsState {
    pub terminal_theme: String,
    pub custom_themes: Vec<CustomTheme>,
    pub font_family: String,
    pub font_size: f32,
    pub ui_scale: u16,
    pub security_protection_enabled: bool,
    pub palette: Arc<ThemePalette>,
}

impl SettingsState {
    pub fn load(store: &SettingsStore) -> Self {
        let terminal_theme = store
            .get::<String>("terminal-theme")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Default".to_string());

        let custom_themes = store
            .get::<Vec<CustomTheme>>("custom-themes")
            .unwrap_or_default();

        let font_family = store
            .get::<String>("font-family")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "FiraCode Nerd Font".to_string());

        let font_size = store
            .get::<f32>("font-size")
            .unwrap_or(14.0)
            .clamp(8.0, 24.0);

        let ui_scale = store
            .get::<u16>("ui-scale")
            .unwrap_or(100)
            .clamp(75, 200);

        let security_protection_enabled = store
            .get::<bool>("security-protection-enabled")
            .unwrap_or(true);

        let palette = ThemePalette::by_name(&terminal_theme, &custom_themes);

        Self {
            terminal_theme,
            custom_themes,
            font_family,
            font_size,
            ui_scale,
            security_protection_enabled,
            palette,
        }
    }

    pub fn effective_font_size(&self) -> f32 {
        (self.font_size * (self.ui_scale as f32 / 100.0)).clamp(8.0, 36.0)
    }

    pub fn set_theme(&mut self, name: String, store: &SettingsStore) {
        self.terminal_theme = name.clone();
        self.palette = ThemePalette::by_name(&name, &self.custom_themes);
        let _ = store.set("terminal-theme", &self.terminal_theme);
    }

    pub fn set_font_family(&mut self, family: String, store: &SettingsStore) {
        self.font_family = family;
        let _ = store.set("font-family", &self.font_family);
    }

    pub fn set_font_size(&mut self, size: f32, store: &SettingsStore) {
        self.font_size = size.clamp(8.0, 24.0);
        let _ = store.set("font-size", &self.font_size);
    }

    pub fn set_ui_scale(&mut self, scale: u16, store: &SettingsStore) {
        self.ui_scale = scale.clamp(75, 200);
        let _ = store.set("ui-scale", &self.ui_scale);
    }

    pub fn zoom_in(&mut self, store: &SettingsStore) {
        self.set_ui_scale(self.ui_scale.saturating_add(10), store);
    }

    pub fn zoom_out(&mut self, store: &SettingsStore) {
        self.set_ui_scale(self.ui_scale.saturating_sub(10), store);
    }

    pub fn reset_zoom(&mut self, store: &SettingsStore) {
        self.set_ui_scale(100, store);
    }

    pub fn reset_display_defaults(&mut self, store: &SettingsStore) {
        self.set_font_family("FiraCode Nerd Font".to_string(), store);
        self.set_font_size(14.0, store);
        self.set_ui_scale(100, store);
    }
}

/// Global handle to the reactive `AppStore` entity (Pinia-equivalent in GPUI).
pub struct AppStoreHandle(pub Entity<AppStore>);

impl Global for AppStoreHandle {}

/// Returns the global `Entity<AppStore>`.
pub fn app_store(cx: &App) -> Entity<AppStore> {
    cx.global::<AppStoreHandle>().0.clone()
}

/// Central reactive application store observed by shell, terminal, and modal components.
pub struct AppStore {
    pub app_state: Arc<AppState>,
    pub tokio_rt: Arc<TokioRuntime>,
    pub settings: SettingsState,
    pub shortcuts: ShortcutRegistry,
    pub active_view: ActiveView,
    pub active_modal: ActiveModal,
    pub active_terminal_id: Option<String>,
    pub pending_dangerous_command: Option<PendingDangerousCommand>,
    pub pending_ssh_host_key: Option<PendingSshHostKey>,
    pub toasts: Vec<ToastMessage>,
    next_toast_id: u64,
}

impl AppStore {
    pub fn new(app_state: Arc<AppState>, tokio_rt: Arc<TokioRuntime>) -> Self {
        let settings = SettingsState::load(&app_state.settings_store);
        let shortcuts = ShortcutRegistry::load(&app_state.settings_store);
        Self {
            app_state,
            tokio_rt,
            settings,
            shortcuts,
            active_view: ActiveView::Workspace,
            active_modal: ActiveModal::None,
            active_terminal_id: None,
            pending_dangerous_command: None,
            pending_ssh_host_key: None,
            toasts: Vec::new(),
            next_toast_id: 1,
        }
    }

    pub fn set_active_view(&mut self, view: ActiveView, cx: &mut Context<Self>) {
        if self.active_view != view {
            self.active_view = view;
            cx.notify();
        }
    }

    pub fn open_modal(&mut self, modal: ActiveModal, cx: &mut Context<Self>) {
        if self.active_modal == modal {
            self.active_modal = ActiveModal::None;
        } else {
            self.active_modal = modal;
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.active_modal != ActiveModal::None {
            self.active_modal = ActiveModal::None;
            self.pending_dangerous_command = None;
            self.pending_ssh_host_key = None;
            cx.notify();
        }
    }

    pub fn set_active_terminal_id(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.active_terminal_id = id;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn toggle_security_protection(&mut self, cx: &mut Context<Self>) {
        self.settings.security_protection_enabled = !self.settings.security_protection_enabled;
        let _ = self.app_state.settings_store.set(
            "security-protection-enabled",
            &self.settings.security_protection_enabled,
        );
        let status = if self.settings.security_protection_enabled {
            "enabled"
        } else {
            "disabled"
        };
        self.push_toast(
            ToastKind::Info,
            format!("Dangerous command protection {status}"),
            cx,
        );
        cx.notify();
    }

    pub fn trigger_dangerous_command(
        &mut self,
        pending: PendingDangerousCommand,
        cx: &mut Context<Self>,
    ) {
        self.pending_dangerous_command = Some(pending);
        self.active_modal = ActiveModal::DangerousCommand;
        cx.notify();
    }

    pub fn cancel_dangerous_command(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_dangerous_command.take() {
            let mut targets = pending.affected_terminals;
            if targets.is_empty() {
                targets.push(pending.terminal_id);
            }
            let manager = self.app_state.terminal_manager.clone();
            self.tokio_rt.spawn(async move {
                for tid in targets {
                    let _ = manager
                        .write_to_terminal(WriteTerminalRequest {
                            terminal_id: tid,
                            data: "\x03".to_string(),
                        })
                        .await;
                }
            });
            self.push_toast(ToastKind::Info, "Dangerous command cancelled (Ctrl+C)", cx);
        }
        self.active_modal = ActiveModal::None;
        cx.notify();
    }

    pub fn confirm_dangerous_command(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_dangerous_command.take() {
            let mut targets = pending.affected_terminals;
            if targets.is_empty() {
                targets.push(pending.terminal_id);
            }
            let manager = self.app_state.terminal_manager.clone();
            self.tokio_rt.spawn(async move {
                for tid in targets {
                    let _ = manager
                        .write_to_terminal(WriteTerminalRequest {
                            terminal_id: tid,
                            data: "\r".to_string(),
                        })
                        .await;
                }
            });
        }
        self.active_modal = ActiveModal::None;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn open_ssh_host_key_modal(
        &mut self,
        pending: PendingSshHostKey,
        cx: &mut Context<Self>,
    ) {
        self.pending_ssh_host_key = Some(pending);
        self.active_modal = ActiveModal::SshHostKey;
        cx.notify();
    }

    pub fn select_theme(&mut self, name: String, cx: &mut Context<Self>) {
        self.settings
            .set_theme(name, &self.app_state.settings_store);
        cx.notify();
    }

    pub fn set_font_family(&mut self, family: String, cx: &mut Context<Self>) {
        self.settings
            .set_font_family(family, &self.app_state.settings_store);
        cx.notify();
    }

    pub fn set_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.settings
            .set_font_size(size, &self.app_state.settings_store);
        cx.notify();
    }

    pub fn set_ui_scale(&mut self, scale: u16, cx: &mut Context<Self>) {
        self.settings
            .set_ui_scale(scale, &self.app_state.settings_store);
        cx.notify();
    }

    pub fn reset_display_defaults(&mut self, cx: &mut Context<Self>) {
        self.settings
            .reset_display_defaults(&self.app_state.settings_store);
        self.push_toast(ToastKind::Info, "Display settings reset to defaults", cx);
        cx.notify();
    }

    pub fn reset_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.shortcuts.reset_all(&self.app_state.settings_store);
        self.push_toast(ToastKind::Info, "Keyboard shortcuts reset to defaults", cx);
        cx.notify();
    }

    pub fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>, cx: &mut Context<Self>) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastMessage {
            id,
            kind,
            text: text.into(),
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let _ = this.update(cx, |store, cx| {
                store.toasts.retain(|t| t.id != id);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn execute_shortcut(&mut self, action: ShortcutAction, cx: &mut Context<Self>) {
        if self.active_modal == ActiveModal::CommandPalette {
            self.active_modal = ActiveModal::None;
        }
        match action {
            ShortcutAction::OpenCommandPalette => {
                self.open_modal(ActiveModal::CommandPalette, cx);
                return;
            }
            ShortcutAction::ZoomIn => {
                self.settings.zoom_in(&self.app_state.settings_store);
                self.push_toast(
                    ToastKind::Info,
                    format!("Zoom: {}%", self.settings.ui_scale),
                    cx,
                );
            }
            ShortcutAction::ZoomOut => {
                self.settings.zoom_out(&self.app_state.settings_store);
                self.push_toast(
                    ToastKind::Info,
                    format!("Zoom: {}%", self.settings.ui_scale),
                    cx,
                );
            }
            ShortcutAction::ResetZoom => {
                self.settings.reset_zoom(&self.app_state.settings_store);
                self.push_toast(ToastKind::Info, "Zoom reset to 100%", cx);
            }
            ShortcutAction::OpenWorkspace => {
                self.set_active_view(ActiveView::Workspace, cx);
            }
            ShortcutAction::OpenFileBrowser => {
                self.set_active_view(ActiveView::Sftp, cx);
            }
            ShortcutAction::HistorySearch => {
                self.open_modal(ActiveModal::HistorySearch, cx);
                return;
            }
            other => {
                self.push_toast(
                    ToastKind::Info,
                    format!("{other:?} will be wired in upcoming phases"),
                    cx,
                );
            }
        }
        cx.notify();
    }
}
