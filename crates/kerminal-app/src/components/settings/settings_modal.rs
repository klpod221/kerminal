// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::auth::MasterPasswordSettingsModal;
use crate::components::settings::{
    AboutModal, BackupRestoreModal, FontSettingsModal, GeneralSettingsModal,
    KeyboardShortcutsModal, McpSettingsModal, ThemeSelectorModal, UpdaterModal,
};
use crate::components::sync::SyncManagerModal;
use crate::state::{app_store, SettingsTab};
use kerminal_mcp::McpRuntimeState;
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Window,
};

pub struct SettingsModal {
    focus_handle: FocusHandle,
    general: Option<Entity<GeneralSettingsModal>>,
    themes: Option<Entity<ThemeSelectorModal>>,
    fonts: Option<Entity<FontSettingsModal>>,
    shortcuts: Option<Entity<KeyboardShortcutsModal>>,
    security: Option<Entity<MasterPasswordSettingsModal>>,
    sync: Option<Entity<SyncManagerModal>>,
    backup: Option<Entity<BackupRestoreModal>>,
    mcp: Option<Entity<McpSettingsModal>>,
    updates: Option<Entity<UpdaterModal>>,
    about: Option<Entity<AboutModal>>,
}

impl SettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        let initial_tab = store.read(cx).settings_tab;
        let mut modal = Self {
            focus_handle: cx.focus_handle(),
            general: None,
            themes: None,
            fonts: None,
            shortcuts: None,
            security: None,
            sync: None,
            backup: None,
            mcp: None,
            updates: None,
            about: None,
        };
        modal.ensure_tab_loaded(initial_tab, cx);

        cx.observe(&store, |this, store, cx| {
            let tab = store.read(cx).settings_tab;
            this.ensure_tab_loaded(tab, cx);
            cx.notify();
        })
        .detach();

        modal
    }

    fn ensure_tab_loaded(&mut self, tab: SettingsTab, cx: &mut Context<Self>) {
        match tab {
            SettingsTab::General if self.general.is_none() => {
                self.general = Some(cx.new(GeneralSettingsModal::new));
            }
            SettingsTab::Themes if self.themes.is_none() => {
                self.themes = Some(cx.new(ThemeSelectorModal::new));
            }
            SettingsTab::Fonts if self.fonts.is_none() => {
                self.fonts = Some(cx.new(FontSettingsModal::new));
            }
            SettingsTab::Shortcuts if self.shortcuts.is_none() => {
                self.shortcuts = Some(cx.new(KeyboardShortcutsModal::new));
            }
            SettingsTab::Security if self.security.is_none() => {
                self.security = Some(cx.new(MasterPasswordSettingsModal::new));
            }
            SettingsTab::Sync if self.sync.is_none() => {
                self.sync = Some(cx.new(SyncManagerModal::new));
            }
            SettingsTab::Backup if self.backup.is_none() => {
                self.backup = Some(cx.new(BackupRestoreModal::new));
            }
            SettingsTab::Mcp if self.mcp.is_none() => {
                self.mcp = Some(cx.new(McpSettingsModal::new));
            }
            SettingsTab::Updates if self.updates.is_none() => {
                self.updates = Some(cx.new(UpdaterModal::new));
            }
            SettingsTab::About if self.about.is_none() => {
                self.about = Some(cx.new(AboutModal::new));
            }
            _ => {}
        }
    }
}

impl Focusable for SettingsModal {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let (active_tab, has_update, mcp_running) = {
            let s = store.read(cx);
            (
                s.settings_tab,
                s.latest_update.as_ref().is_some_and(|u| u.available),
                s.mcp_controller.snapshot().state == McpRuntimeState::Running,
            )
        };

        let nav_item = |id: &'static str,
                        label: &'static str,
                        icon_name: &'static str,
                        tab: SettingsTab,
                        dot: bool| {
            let active = active_tab == tab;
            let store_click = store.clone();
            div()
                .id(id)
                .px_3()
                .py_2()
                .rounded_lg()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .bg(if active {
                    rgba(BLUE_500_20)
                } else {
                    rgba(0x00000000)
                })
                .border_1()
                .border_color(if active {
                    rgba(BLUE_500_40)
                } else {
                    rgba(0x00000000)
                })
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(rgba(ZINC_800_70))
                    }
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(icon(
                            icon_name,
                            14.0,
                            rgb(if active { BLUE_400 } else { TEXT_MUTED }),
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(if active {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                }))
                                .child(label),
                        ),
                )
                .when(dot, |el| {
                    el.child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(rgb(0x34d399)),
                    )
                })
                .on_click(move |_, _, cx| {
                    store_click.update(cx, |s, cx| s.open_settings(tab, cx));
                })
        };

        let sidebar = div()
            .w(px(200.0))
            .flex_shrink_0()
            .h_full()
            .p_3()
            .bg(rgb(BG_SECONDARY))
            .border_r_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .flex_col()
            .gap_1()
            .child(nav_item(
                "set-nav-general",
                "General",
                "settings",
                SettingsTab::General,
                false,
            ))
            .child(nav_item(
                "set-nav-themes",
                "Themes",
                "palette",
                SettingsTab::Themes,
                false,
            ))
            .child(nav_item(
                "set-nav-fonts",
                "Fonts & Display",
                "type",
                SettingsTab::Fonts,
                false,
            ))
            .child(nav_item(
                "set-nav-shortcuts",
                "Shortcuts",
                "keyboard",
                SettingsTab::Shortcuts,
                false,
            ))
            .child(div().my_1().h(px(1.0)).w_full().bg(rgb(BORDER_GRAY_800)))
            .child(nav_item(
                "set-nav-security",
                "Security",
                "lock",
                SettingsTab::Security,
                false,
            ))
            .child(nav_item(
                "set-nav-sync",
                "Sync",
                "cloud",
                SettingsTab::Sync,
                false,
            ))
            .child(nav_item(
                "set-nav-backup",
                "Backup & Restore",
                "archive",
                SettingsTab::Backup,
                false,
            ))
            .child(nav_item(
                "set-nav-mcp",
                "MCP Server",
                "server",
                SettingsTab::Mcp,
                mcp_running,
            ))
            .child(div().my_1().h(px(1.0)).w_full().bg(rgb(BORDER_GRAY_800)))
            .child(nav_item(
                "set-nav-updates",
                "Updates",
                "download",
                SettingsTab::Updates,
                has_update,
            ))
            .child(nav_item(
                "set-nav-about",
                "About",
                "info",
                SettingsTab::About,
                false,
            ));

        let content: gpui::AnyElement = match active_tab {
            SettingsTab::General => self
                .general
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Themes => self
                .themes
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Fonts => self
                .fonts
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Shortcuts => self
                .shortcuts
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Security => self
                .security
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Sync => self
                .sync
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Backup => self
                .backup
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Mcp => self
                .mcp
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::Updates => self
                .updates
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
            SettingsTab::About => self
                .about
                .as_ref()
                .map(|v| v.clone().into_any_element())
                .unwrap_or_else(|| div().into_any_element()),
        };

        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(sidebar)
            .child(div().flex_1().min_w_0().min_h_0().flex().flex_col().child(content));

        Modal::new("Settings", px(880.0), px(600.0), body)
            .icon("settings")
            .fixed_height()
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
