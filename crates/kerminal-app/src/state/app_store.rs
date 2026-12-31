// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bridge::emitter::NativeEventEmitter;
use klpod221_gpui::TokioRuntime;
use crate::security::DangerousCommandPattern;
use crate::shortcuts::{ShortcutAction, ShortcutRegistry};
use crate::theme::{CustomTheme, ThemePalette};
use gpui::{App, Context, Entity, Global};
use kerminal_core::core::ssh_host_key::SshHostKeyInspection;
use kerminal_core::models::ssh::{SSHConfigHost, SSHProfile};
use kerminal_core::models::sync::conflict::ConflictResolution;
use kerminal_core::models::terminal::WriteTerminalRequest;
use kerminal_core::services::settings::SettingsStore;
use kerminal_core::services::updater::{check_for_updates, UpdateInfo};
use kerminal_core::state::AppState;
use kerminal_mcp::McpRuntimeController;
pub use klpod221_ui::ui::{ToastKind, ToastMessage};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Workspace,
    Sftp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthGateState {
    NeedsSetup,
    Locked,
    Unlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveDrawer {
    None,
    TerminalProfiles,
    SshProfiles,
    SavedCommands,
    TerminalTools,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Themes,
    Fonts,
    Shortcuts,
    Security,
    Sync,
    Backup,
    Mcp,
    Updates,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    CommandPalette,
    Settings,
    DangerousCommand,
    HistorySearch,
    SshHostKey,
    TerminalProfileEditor,
    MasterPasswordChange,
    ResetMasterPassword,
    SshProfileEditor,
    SshGroupEditor,
    SshConfigPassword,
    SshKeyManager,
    SshKeyEditor,
    TunnelList,
    TunnelEditor,
    SavedCommandEditor,
    SavedCommandGroupEditor,
    ExternalDatabaseEditor,
    ConflictResolution,
    MultilinePaste,
    CloseTabConfirm,
    AgentSkillGuide,
}

#[derive(Debug, Clone)]
pub struct PendingMultilinePaste {
    pub text: String,
    pub bracketed_paste: bool,
    pub targets: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PendingCloseTab {
    pub panel_id: String,
    pub tab_id: String,
    pub title: String,
    pub is_ssh: bool,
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
    pub retry_profile: Option<SSHProfile>,
    pub retry_config_host: Option<(SSHConfigHost, Option<String>)>,
    pub retry_sftp_connect: Option<(usize, String)>,
}

/// Persistent UI & terminal settings backed by `kerminal_core::services::settings::SettingsStore`.
pub struct SettingsState {
    pub terminal_theme: String,
    pub custom_themes: Vec<CustomTheme>,
    pub appearance_mode: crate::theme::AppearanceMode,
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

        let appearance_mode = store
            .get::<crate::theme::AppearanceMode>("appearance-mode")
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
            appearance_mode,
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
    pub emitter: Arc<NativeEventEmitter>,
    pub mcp_controller: Arc<McpRuntimeController>,
    pub ipc_socket_path: Option<PathBuf>,
    pub settings: SettingsState,
    pub shortcuts: ShortcutRegistry,
    pub auth_gate: AuthGateState,
    pub active_view: ActiveView,
    pub active_drawer: ActiveDrawer,
    pub active_modal: ActiveModal,
    pub settings_tab: SettingsTab,
    pub editing_terminal_profile_id: Option<String>,
    pub editing_ssh_profile_id: Option<String>,
    pub editing_ssh_group_id: Option<String>,
    pub editing_ssh_key_id: Option<String>,
    pub editing_tunnel_id: Option<String>,
    pub editing_saved_command_id: Option<String>,
    pub editing_saved_command_group_id: Option<String>,
    pub editing_external_db_id: Option<String>,
    pub resolving_conflict: Option<ConflictResolution>,
    pub pending_ssh_config_host: Option<SSHConfigHost>,
    pub pending_sftp_profile_id: Option<String>,
    pub pending_sftp_pane_connect: Option<(usize, String)>,
    pub active_terminal_id: Option<String>,
    pub pending_dangerous_command: Option<PendingDangerousCommand>,
    pub pending_ssh_host_key: Option<PendingSshHostKey>,
    pub pending_multiline_paste: Option<PendingMultilinePaste>,
    pub pending_close_tab: Option<PendingCloseTab>,
    pub confirm_close_tab: bool,
    pub keep_running_in_background: bool,
    pub show_ssh_config_hosts: bool,
    pub copy_on_select: bool,
    pub right_click_paste: bool,
    pub agent_panel_open: bool,
    pub latest_update: Option<UpdateInfo>,
    pub toasts: Vec<ToastMessage>,
    next_toast_id: u64,
    pub ssh_rev: u64,
    pub settings_rev: u64,
    pub sftp_rev: u64,
}

impl AppStore {
    pub fn new(
        app_state: Arc<AppState>,
        tokio_rt: Arc<TokioRuntime>,
        emitter: Arc<NativeEventEmitter>,
        mcp_controller: Arc<McpRuntimeController>,
        ipc_socket_path: Option<PathBuf>,
    ) -> Self {
        let settings = SettingsState::load(&app_state.settings_store);
        let shortcuts = ShortcutRegistry::load(&app_state.settings_store);
        let confirm_close_tab = app_state
            .settings_store
            .get::<bool>("confirm-close-tab")
            .unwrap_or(true);
        let keep_running_in_background = app_state
            .settings_store
            .get::<bool>("keep-running-in-background")
            .unwrap_or(false);
        let show_ssh_config_hosts = app_state
            .settings_store
            .get::<bool>("show-ssh-config-hosts")
            .unwrap_or(true);
        let copy_on_select = app_state
            .settings_store
            .get::<bool>("copy-on-select")
            .unwrap_or(false);
        let right_click_paste = app_state
            .settings_store
            .get::<bool>("right-click-paste")
            .unwrap_or(false);
        Self {
            app_state,
            tokio_rt,
            emitter,
            mcp_controller,
            ipc_socket_path,
            settings,
            shortcuts,
            auth_gate: AuthGateState::Unlocked,
            active_view: ActiveView::Workspace,
            active_drawer: ActiveDrawer::None,
            active_modal: ActiveModal::None,
            settings_tab: SettingsTab::General,
            editing_terminal_profile_id: None,
            editing_ssh_profile_id: None,
            editing_ssh_group_id: None,
            editing_ssh_key_id: None,
            editing_tunnel_id: None,
            editing_saved_command_id: None,
            editing_saved_command_group_id: None,
            editing_external_db_id: None,
            resolving_conflict: None,
            pending_ssh_config_host: None,
            pending_sftp_profile_id: None,
            pending_sftp_pane_connect: None,
            active_terminal_id: None,
            pending_dangerous_command: None,
            pending_ssh_host_key: None,
            pending_multiline_paste: None,
            pending_close_tab: None,
            confirm_close_tab,
            keep_running_in_background,
            show_ssh_config_hosts,
            copy_on_select,
            right_click_paste,
            agent_panel_open: false,
            latest_update: None,
            toasts: Vec::new(),
            next_toast_id: 1,
            ssh_rev: 0,
            settings_rev: 0,
            sftp_rev: 0,
        }
    }

    pub fn bump_ssh_rev(&mut self, cx: &mut Context<Self>) {
        self.ssh_rev = self.ssh_rev.wrapping_add(1);
        cx.notify();
    }

    pub fn bump_settings_rev(&mut self, cx: &mut Context<Self>) {
        self.settings_rev = self.settings_rev.wrapping_add(1);
        cx.notify();
    }

    pub fn bump_sftp_rev(&mut self, cx: &mut Context<Self>) {
        self.sftp_rev = self.sftp_rev.wrapping_add(1);
        cx.notify();
    }

    pub fn check_updates_background(&self, cx: &mut Context<Self>) {
        let tokio_rt = self.tokio_rt.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            if let Ok(info) = check_for_updates(env!("CARGO_PKG_VERSION")).await {
                let _ = tx.send(info).await;
            }
        });
        cx.spawn(async move |this, cx| {
            let Ok(info) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.latest_update = Some(info);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_auth_status(&mut self, cx: &mut Context<Self>) {
        let auth = &self.app_state.auth_service;
        let status_res = self
            .tokio_rt
            .block_on(auth.get_master_password_status());

        self.auth_gate = match status_res {
            Ok(val) => {
                let is_setup = val.get("isSetup").and_then(|v| v.as_bool()).unwrap_or(false);
                let is_unlocked = val
                    .get("isUnlocked")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !is_setup {
                    AuthGateState::NeedsSetup
                } else if is_unlocked {
                    AuthGateState::Unlocked
                } else {
                    match self.tokio_rt.block_on(auth.try_auto_unlock()) {
                        Ok(true) => AuthGateState::Unlocked,
                        _ => AuthGateState::Locked,
                    }
                }
            }
            Err(_) => AuthGateState::NeedsSetup,
        };
        cx.notify();
    }

    pub fn set_auth_unlocked(&mut self, cx: &mut Context<Self>) {
        self.auth_gate = AuthGateState::Unlocked;
        self.active_modal = ActiveModal::None;
        self.active_drawer = ActiveDrawer::None;
        cx.notify();
    }

    pub fn lock_session(&mut self, cx: &mut Context<Self>) {
        let app_state = self.app_state.clone();
        self.tokio_rt.spawn(async move {
            app_state.auth_service.lock_session().await;
        });
        self.auth_gate = AuthGateState::Locked;
        self.active_modal = ActiveModal::None;
        self.active_drawer = ActiveDrawer::None;
        self.push_toast(ToastKind::Info, "Vault locked", cx);
        cx.notify();
    }

    pub fn set_active_view(&mut self, view: ActiveView, cx: &mut Context<Self>) {
        if self.active_view != view {
            self.active_view = view;
            cx.notify();
        }
    }

    pub fn open_drawer(&mut self, drawer: ActiveDrawer, cx: &mut Context<Self>) {
        if self.active_drawer == drawer {
            self.active_drawer = ActiveDrawer::None;
        } else {
            self.active_drawer = drawer;
        }
        cx.notify();
    }

    pub fn close_drawer(&mut self, cx: &mut Context<Self>) {
        if self.active_drawer != ActiveDrawer::None {
            self.active_drawer = ActiveDrawer::None;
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

    pub fn open_settings(&mut self, tab: SettingsTab, cx: &mut Context<Self>) {
        self.settings_tab = tab;
        self.active_modal = ActiveModal::Settings;
        cx.notify();
    }

    pub fn open_terminal_profile_editor(
        &mut self,
        profile_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.editing_terminal_profile_id = profile_id;
        self.active_modal = ActiveModal::TerminalProfileEditor;
        cx.notify();
    }

    pub fn open_ssh_profile_editor(
        &mut self,
        profile_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.editing_ssh_profile_id = profile_id;
        self.active_modal = ActiveModal::SshProfileEditor;
        cx.notify();
    }

    pub fn open_ssh_group_editor(&mut self, group_id: Option<String>, cx: &mut Context<Self>) {
        self.editing_ssh_group_id = group_id;
        self.active_modal = ActiveModal::SshGroupEditor;
        cx.notify();
    }

    pub fn open_ssh_key_editor(&mut self, key_id: Option<String>, cx: &mut Context<Self>) {
        self.editing_ssh_key_id = key_id;
        self.active_modal = ActiveModal::SshKeyEditor;
        cx.notify();
    }

    pub fn open_tunnel_editor(&mut self, tunnel_id: Option<String>, cx: &mut Context<Self>) {
        self.editing_tunnel_id = tunnel_id;
        self.active_modal = ActiveModal::TunnelEditor;
        cx.notify();
    }

    pub fn open_saved_command_editor(&mut self, cmd_id: Option<String>, cx: &mut Context<Self>) {
        self.editing_saved_command_id = cmd_id;
        self.active_modal = ActiveModal::SavedCommandEditor;
        cx.notify();
    }

    pub fn open_saved_command_group_editor(
        &mut self,
        group_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.editing_saved_command_group_id = group_id;
        self.active_modal = ActiveModal::SavedCommandGroupEditor;
        cx.notify();
    }

    pub fn open_ssh_config_password(&mut self, host: SSHConfigHost, cx: &mut Context<Self>) {
        self.pending_ssh_config_host = Some(host);
        self.active_modal = ActiveModal::SshConfigPassword;
        cx.notify();
    }

    pub fn open_sftp_with_profile(&mut self, profile_id: String, cx: &mut Context<Self>) {
        self.pending_sftp_profile_id = Some(profile_id);
        self.active_view = ActiveView::Sftp;
        self.active_drawer = ActiveDrawer::None;
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.active_modal != ActiveModal::None {
            self.active_modal = ActiveModal::None;
            self.editing_terminal_profile_id = None;
            self.editing_ssh_profile_id = None;
            self.editing_ssh_group_id = None;
            self.editing_ssh_key_id = None;
            self.editing_tunnel_id = None;
            self.editing_saved_command_id = None;
            self.editing_saved_command_group_id = None;
            self.editing_external_db_id = None;
            self.resolving_conflict = None;
            self.pending_ssh_config_host = None;
            self.pending_dangerous_command = None;
            self.pending_ssh_host_key = None;
            cx.notify();
        }
    }

    pub fn set_active_terminal_id(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.active_terminal_id = id;
        cx.notify();
    }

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

    pub fn open_ssh_host_key_modal(
        &mut self,
        pending: PendingSshHostKey,
        cx: &mut Context<Self>,
    ) {
        self.pending_ssh_host_key = Some(pending);
        self.active_modal = ActiveModal::SshHostKey;
        cx.notify();
    }

    pub fn open_multiline_paste_modal(
        &mut self,
        pending: PendingMultilinePaste,
        cx: &mut Context<Self>,
    ) {
        self.pending_multiline_paste = Some(pending);
        self.active_modal = ActiveModal::MultilinePaste;
        cx.notify();
    }

    pub fn cancel_multiline_paste(&mut self, cx: &mut Context<Self>) {
        self.pending_multiline_paste = None;
        self.active_modal = ActiveModal::None;
        cx.notify();
    }

    pub fn confirm_multiline_paste(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_multiline_paste.take() {
            let payload = if pending.bracketed_paste {
                format!("\x1b[200~{}\x1b[201~", pending.text)
            } else {
                pending.text
            };
            let targets = pending.targets;
            let manager = self.app_state.terminal_manager.clone();
            self.tokio_rt.spawn(async move {
                for tid in targets {
                    let _ = manager
                        .write_to_terminal(WriteTerminalRequest {
                            terminal_id: tid,
                            data: payload.clone(),
                        })
                        .await;
                }
            });
        }
        self.active_modal = ActiveModal::None;
        cx.notify();
    }

    pub fn open_close_tab_confirm_modal(
        &mut self,
        pending: PendingCloseTab,
        cx: &mut Context<Self>,
    ) {
        self.pending_close_tab = Some(pending);
        self.active_modal = ActiveModal::CloseTabConfirm;
        cx.notify();
    }

    pub fn add_custom_theme(&mut self, theme: CustomTheme, cx: &mut Context<Self>) {
        let name = theme.name.clone();
        if let Some(existing) = self
            .settings
            .custom_themes
            .iter_mut()
            .find(|t| t.name == name)
        {
            *existing = theme;
        } else {
            self.settings.custom_themes.push(theme);
        }
        let _ = self
            .app_state
            .settings_store
            .set("custom-themes", &self.settings.custom_themes);
        self.select_theme(name, cx);
    }

    pub fn set_confirm_close_tab(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.confirm_close_tab = enabled;
        let _ = self
            .app_state
            .settings_store
            .set("confirm-close-tab", &enabled);
        cx.notify();
    }

    pub fn set_keep_running_in_background(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.keep_running_in_background = enabled;
        let _ = self
            .app_state
            .settings_store
            .set("keep-running-in-background", &enabled);
        if cx.has_global::<crate::tray::TrayGlobal>() {
            if let Err(e) = cx
                .global_mut::<crate::tray::TrayGlobal>()
                .0
                .set_enabled(enabled)
            {
                log::warn!("Failed to update system tray: {e}");
            }
        }
        cx.notify();
    }

    pub fn set_show_ssh_config_hosts(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.show_ssh_config_hosts = enabled;
        let _ = self
            .app_state
            .settings_store
            .set("show-ssh-config-hosts", &enabled);
        cx.notify();
    }

    pub fn set_copy_on_select(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.copy_on_select = enabled;
        let _ = self
            .app_state
            .settings_store
            .set("copy-on-select", &enabled);
        cx.notify();
    }

    pub fn set_right_click_paste(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.right_click_paste = enabled;
        let _ = self
            .app_state
            .settings_store
            .set("right-click-paste", &enabled);
        cx.notify();
    }

    pub fn toggle_agent_panel(&mut self, cx: &mut Context<Self>) {
        self.agent_panel_open = !self.agent_panel_open;
        cx.notify();
    }

    pub fn set_agent_panel_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.agent_panel_open = open;
        cx.notify();
    }

    pub fn select_theme(&mut self, name: String, cx: &mut Context<Self>) {
        self.settings
            .set_theme(name, &self.app_state.settings_store);
        cx.notify();
    }

    pub fn set_appearance_mode(
        &mut self,
        mode: crate::theme::AppearanceMode,
        cx: &mut Context<Self>,
    ) {
        self.settings.appearance_mode = mode;
        let _ = self
            .app_state
            .settings_store
            .set("appearance-mode", &mode);
        if mode == crate::theme::AppearanceMode::Light && self.settings.terminal_theme == "Default"
        {
            self.settings
                .set_theme("VSCode Light".to_string(), &self.app_state.settings_store);
        } else if mode == crate::theme::AppearanceMode::Dark
            && self.settings.terminal_theme == "VSCode Light"
        {
            self.settings
                .set_theme("Default".to_string(), &self.app_state.settings_store);
        }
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

    pub fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|t| t.id != id);
        cx.notify();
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
                cx.defer(|cx| {
                    crate::workspace::workspace_store(cx)
                        .update(cx, |w, cx| w.ensure_initial_tab(cx));
                });
            }
            ShortcutAction::OpenFileBrowser => {
                self.set_active_view(ActiveView::Sftp, cx);
            }
            ShortcutAction::HistorySearch => {
                self.open_modal(ActiveModal::HistorySearch, cx);
                return;
            }
            ShortcutAction::OpenSSHProfiles => {
                self.open_drawer(ActiveDrawer::SshProfiles, cx);
                return;
            }
            ShortcutAction::OpenSavedCommands => {
                self.open_drawer(ActiveDrawer::SavedCommands, cx);
                return;
            }
            ShortcutAction::SplitVertical
            | ShortcutAction::SplitHorizontal
            | ShortcutAction::NewTab
            | ShortcutAction::CloseTab
            | ShortcutAction::NextTab
            | ShortcutAction::ToggleBroadcast
            | ShortcutAction::FocusNextPanel
            | ShortcutAction::FocusPreviousPanel
            | ShortcutAction::SwitchToTab1
            | ShortcutAction::SwitchToTab2
            | ShortcutAction::SwitchToTab3
            | ShortcutAction::SwitchToTab4
            | ShortcutAction::SwitchToTab5
            | ShortcutAction::SwitchToTab6
            | ShortcutAction::SwitchToTab7
            | ShortcutAction::SwitchToTab8
            | ShortcutAction::SwitchToTab9 => {
                cx.defer(move |cx| {
                    let ws = crate::workspace::workspace_store(cx);
                    match action {
                        ShortcutAction::SplitVertical => {
                            let pid = ws.read(cx).active_panel_id.clone();
                            if let Some(id) = pid {
                                ws.update(cx, |w, cx| {
                                    w.split_panel(&id, crate::workspace::SplitDirection::Vertical, cx)
                                });
                            }
                        }
                        ShortcutAction::SplitHorizontal => {
                            let pid = ws.read(cx).active_panel_id.clone();
                            if let Some(id) = pid {
                                ws.update(cx, |w, cx| {
                                    w.split_panel(
                                        &id,
                                        crate::workspace::SplitDirection::Horizontal,
                                        cx,
                                    )
                                });
                            }
                        }
                        ShortcutAction::NewTab => {
                            let def = ws.read(cx).default_profile();
                            ws.update(cx, |w, cx| w.add_tab(None, def, cx));
                        }
                        ShortcutAction::CloseTab => ws.update(cx, |w, cx| w.close_active_tab(cx)),
                        ShortcutAction::NextTab => ws.update(cx, |w, cx| w.next_tab(cx)),
                        ShortcutAction::ToggleBroadcast => {
                            ws.update(cx, |w, cx| w.toggle_broadcast(cx))
                        }
                        ShortcutAction::FocusNextPanel => {
                            ws.update(cx, |w, cx| w.focus_adjacent_panel(true, cx))
                        }
                        ShortcutAction::FocusPreviousPanel => {
                            ws.update(cx, |w, cx| w.focus_adjacent_panel(false, cx))
                        }
                        ShortcutAction::SwitchToTab1 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(0, cx))
                        }
                        ShortcutAction::SwitchToTab2 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(1, cx))
                        }
                        ShortcutAction::SwitchToTab3 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(2, cx))
                        }
                        ShortcutAction::SwitchToTab4 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(3, cx))
                        }
                        ShortcutAction::SwitchToTab5 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(4, cx))
                        }
                        ShortcutAction::SwitchToTab6 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(5, cx))
                        }
                        ShortcutAction::SwitchToTab7 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(6, cx))
                        }
                        ShortcutAction::SwitchToTab8 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(7, cx))
                        }
                        ShortcutAction::SwitchToTab9 => {
                            ws.update(cx, |w, cx| w.select_tab_by_index(8, cx))
                        }
                        _ => {}
                    }
                });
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
