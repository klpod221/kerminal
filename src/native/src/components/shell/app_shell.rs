// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::auth::{
    MasterPasswordChangeModal, MasterPasswordGate, MasterPasswordSettingsModal, ResetConfirmModal,
};
use crate::components::security::DangerousCommandModal;
use crate::components::settings::{
    AboutModal, BackupRestoreModal, FontSettingsModal, KeyboardShortcutsModal, ThemeSelectorModal,
};
use crate::components::shell::{render_top_bar, CommandPaletteModal};
use crate::components::ssh::{
    SshConfigPasswordModal, SshGroupModal, SshKeyManagerModal, SshKeyModal, SshProfileDrawer,
    SshProfileModal,
};
use crate::components::terminal::{HistorySearchModal, SshHostKeyModal};
use crate::components::terminal_profiles::{TerminalProfileDrawer, TerminalProfileModal};
use crate::components::tunnels::{TunnelListModal, TunnelModal};
use crate::shortcuts::ShortcutAction;
use crate::state::{app_store, ActiveDrawer, ActiveModal, ActiveView, AuthGateState};
use crate::theme::ui_tokens::*;
use crate::ui::{
    context_menu_store, render_context_menu_overlay, render_toast_stack, ContextMenuStore,
    ContextMenuStoreHandle,
};
use crate::workspace::{workspace_store, PanelManagerView, SplitDirection};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, rgb, AnyView, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window,
};

/// Root shell composing `TopBar`, active view (`PanelManagerView` / `Dashboard` / `SFTP`),
/// `MasterPasswordGate`, lazy `ActiveDrawer`, lazy `ActiveModal`, `ContextMenu`, and toast stack.
pub struct AppShell {
    focus_handle: FocusHandle,
    panel_manager: Entity<PanelManagerView>,
    auth_gate_view: Option<Entity<MasterPasswordGate>>,
    active_drawer: Option<(ActiveDrawer, AnyView)>,
    active_modal: Option<(ActiveModal, AnyView)>,
    pending_focus: Option<FocusHandle>,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let ctx_menu = cx.new(|_| ContextMenuStore::default());
        cx.set_global(ContextMenuStoreHandle(ctx_menu.clone()));
        cx.observe(&ctx_menu, |_, _, cx| cx.notify()).detach();

        let panel_manager = cx.new(PanelManagerView::new);
        let store = app_store(cx);
        let initial_gate = store.read(cx).auth_gate;
        let auth_gate_view = if initial_gate != AuthGateState::Unlocked {
            Some(cx.new(MasterPasswordGate::new))
        } else {
            None
        };
        let initial_focus = auth_gate_view
            .as_ref()
            .map(|v| v.read(cx).focus_handle(cx));

        cx.observe(&store, |this, store, cx| {
            let mut next_focus = None;
            let gate = store.read(cx).auth_gate;
            if gate != AuthGateState::Unlocked {
                if this.auth_gate_view.is_none() {
                    let v = cx.new(MasterPasswordGate::new);
                    next_focus = Some(v.read(cx).focus_handle(cx));
                    this.auth_gate_view = Some(v);
                }
            } else if this.auth_gate_view.is_some() {
                this.auth_gate_view = None;
                next_focus = workspace_store(cx)
                    .read(cx)
                    .active_terminal_focus_handle(cx);
            }

            let desired_drawer = store.read(cx).active_drawer;
            let current_drawer = this.active_drawer.as_ref().map(|(d, _)| *d);
            if current_drawer != Some(desired_drawer) {
                this.active_drawer = match desired_drawer {
                    ActiveDrawer::None => None,
                    ActiveDrawer::TerminalProfiles => {
                        let entity = cx.new(TerminalProfileDrawer::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_drawer, AnyView::from(entity)))
                    }
                    ActiveDrawer::SshProfiles => {
                        let entity = cx.new(SshProfileDrawer::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_drawer, AnyView::from(entity)))
                    }
                };
            }

            let desired_modal = store.read(cx).active_modal;
            let current_modal = this.active_modal.as_ref().map(|(m, _)| *m);
            if current_modal != Some(desired_modal) {
                this.active_modal = match desired_modal {
                    ActiveModal::None => None,
                    ActiveModal::CommandPalette => {
                        let entity = cx.new(CommandPaletteModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::ThemeSelector => Some((
                        desired_modal,
                        AnyView::from(cx.new(ThemeSelectorModal::new)),
                    )),
                    ActiveModal::FontSettings => {
                        let entity = cx.new(FontSettingsModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::KeyboardShortcuts => Some((
                        desired_modal,
                        AnyView::from(cx.new(KeyboardShortcutsModal::new)),
                    )),
                    ActiveModal::BackupRestore => Some((
                        desired_modal,
                        AnyView::from(cx.new(BackupRestoreModal::new)),
                    )),
                    ActiveModal::About => {
                        Some((desired_modal, AnyView::from(cx.new(AboutModal::new))))
                    }
                    ActiveModal::DangerousCommand => {
                        let entity = cx.new(DangerousCommandModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::HistorySearch => {
                        let entity = cx.new(HistorySearchModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::SshHostKey => {
                        Some((desired_modal, AnyView::from(cx.new(SshHostKeyModal::new))))
                    }
                    ActiveModal::TerminalProfileEditor => {
                        let entity = cx.new(TerminalProfileModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::MasterPasswordSettings => Some((
                        desired_modal,
                        AnyView::from(cx.new(MasterPasswordSettingsModal::new)),
                    )),
                    ActiveModal::MasterPasswordChange => {
                        let entity = cx.new(MasterPasswordChangeModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::ResetMasterPassword => {
                        let entity = cx.new(ResetConfirmModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::SshProfileEditor => {
                        let entity = cx.new(SshProfileModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::SshGroupEditor => {
                        let entity = cx.new(SshGroupModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::SshConfigPassword => {
                        let entity = cx.new(SshConfigPasswordModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::SshKeyManager => Some((
                        desired_modal,
                        AnyView::from(cx.new(SshKeyManagerModal::new)),
                    )),
                    ActiveModal::SshKeyEditor => {
                        let entity = cx.new(SshKeyModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::TunnelList => Some((
                        desired_modal,
                        AnyView::from(cx.new(TunnelListModal::new)),
                    )),
                    ActiveModal::TunnelEditor => {
                        let entity = cx.new(TunnelModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                };
            }

            if next_focus.is_some() {
                this.pending_focus = next_focus;
            }
            cx.notify();
        })
        .detach();

        Self {
            focus_handle: cx.focus_handle(),
            panel_manager,
            auth_gate_view,
            active_drawer: None,
            active_modal: None,
            pending_focus: initial_focus,
        }
    }

    fn restore_terminal_focus(window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = workspace_store(cx).read(cx).active_terminal_focus_handle(cx) {
            window.focus(&focus);
        }
    }

    fn on_global_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key.as_str() == "escape" {
            let has_ctx = context_menu_store(cx).read(cx).active.is_some();
            if has_ctx {
                context_menu_store(cx).update(cx, |m, cx| m.close(cx));
                cx.stop_propagation();
                return;
            }

            let store = app_store(cx);
            let (has_modal, has_drawer) = {
                let s = store.read(cx);
                (
                    s.active_modal != ActiveModal::None,
                    s.active_drawer != ActiveDrawer::None,
                )
            };
            if has_modal {
                store.update(cx, |s, cx| s.close_modal(cx));
                Self::restore_terminal_focus(window, cx);
                cx.stop_propagation();
                return;
            }
            if has_drawer {
                store.update(cx, |s, cx| s.close_drawer(cx));
                Self::restore_terminal_focus(window, cx);
                cx.stop_propagation();
                return;
            }
        }

        let store = app_store(cx);
        if store.read(cx).auth_gate != AuthGateState::Unlocked {
            return;
        }

        let matched = store.read(cx).shortcuts.match_keystroke(&event.keystroke);
        if let Some(action) = matched {
            let ws = workspace_store(cx);
            let handled_workspace = match action {
                ShortcutAction::SplitVertical => {
                    let pid = ws.read(cx).active_panel_id.clone();
                    if let Some(id) = pid {
                        ws.update(cx, |w, cx| w.split_panel(&id, SplitDirection::Vertical, cx));
                    }
                    true
                }
                ShortcutAction::SplitHorizontal => {
                    let pid = ws.read(cx).active_panel_id.clone();
                    if let Some(id) = pid {
                        ws.update(cx, |w, cx| w.split_panel(&id, SplitDirection::Horizontal, cx));
                    }
                    true
                }
                ShortcutAction::NewTab => {
                    let def = ws.read(cx).default_profile();
                    ws.update(cx, |w, cx| w.add_tab(None, def, cx));
                    true
                }
                ShortcutAction::CloseTab => {
                    ws.update(cx, |w, cx| w.close_active_tab(cx));
                    true
                }
                ShortcutAction::NextTab => {
                    ws.update(cx, |w, cx| w.next_tab(cx));
                    true
                }
                ShortcutAction::ToggleBroadcast => {
                    ws.update(cx, |w, cx| w.toggle_broadcast(cx));
                    true
                }
                ShortcutAction::FocusNextPanel => {
                    ws.update(cx, |w, cx| w.focus_adjacent_panel(true, cx));
                    true
                }
                ShortcutAction::FocusPreviousPanel => {
                    ws.update(cx, |w, cx| w.focus_adjacent_panel(false, cx));
                    true
                }
                ShortcutAction::SwitchToTab1 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(0, cx));
                    true
                }
                ShortcutAction::SwitchToTab2 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(1, cx));
                    true
                }
                ShortcutAction::SwitchToTab3 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(2, cx));
                    true
                }
                ShortcutAction::SwitchToTab4 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(3, cx));
                    true
                }
                ShortcutAction::SwitchToTab5 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(4, cx));
                    true
                }
                ShortcutAction::SwitchToTab6 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(5, cx));
                    true
                }
                ShortcutAction::SwitchToTab7 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(6, cx));
                    true
                }
                ShortcutAction::SwitchToTab8 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(7, cx));
                    true
                }
                ShortcutAction::SwitchToTab9 => {
                    ws.update(cx, |w, cx| w.select_tab_by_index(8, cx));
                    true
                }
                ShortcutAction::OpenWorkspace => {
                    ws.update(cx, |w, cx| w.ensure_initial_tab(cx));
                    store.update(cx, |s, cx| s.set_active_view(ActiveView::Workspace, cx));
                    true
                }
                _ => false,
            };

            if !handled_workspace {
                store.update(cx, |s, cx| s.execute_shortcut(action, cx));
            } else if store.read(cx).active_modal == ActiveModal::CommandPalette {
                store.update(cx, |s, cx| s.close_modal(cx));
            }
            cx.stop_propagation();
        }
    }
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(focus_handle) = self.pending_focus.take() {
            window.focus(&focus_handle);
        }

        let (active_view, toasts, unlocked) = {
            let s = app_store(cx).read(cx);
            (
                s.active_view,
                s.toasts.clone(),
                s.auth_gate == AuthGateState::Unlocked,
            )
        };

        let main_content = match active_view {
            ActiveView::Workspace => div()
                .flex_1()
                .min_h_0()
                .size_full()
                .child(self.panel_manager.clone()),
            ActiveView::Dashboard => div()
                .flex_1()
                .size_full()
                .flex()
                .flex_col()
                .gap_2()
                .items_center()
                .justify_center()
                .bg(rgb(BG_PRIMARY))
                .text_sm()
                .text_color(rgb(TEXT_MUTED))
                .child("Dashboard — scheduled in Phase 7 (press Ctrl+T or click Workspace to open a terminal)"),
            ActiveView::Sftp => div()
                .flex_1()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(BG_PRIMARY))
                .text_sm()
                .text_color(rgb(TEXT_MUTED))
                .child("Dual-Pane SFTP Browser — scheduled in Phase 6"),
        };

        let context_menu = render_context_menu_overlay(window, cx);

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family("FiraCode Nerd Font")
            .bg(rgb(BG_PRIMARY))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_global_key_down))
            .when(unlocked, |el| {
                el.child(render_top_bar(cx)).child(main_content)
            })
            .when_some(
                if !unlocked {
                    self.auth_gate_view.clone()
                } else {
                    None
                },
                |el, gate| el.child(gate),
            )
            .when_some(
                if unlocked {
                    self.active_drawer.as_ref().map(|(_, v)| v.clone())
                } else {
                    None
                },
                |el, drawer| el.child(drawer),
            )
            .when_some(self.active_modal.as_ref().map(|(_, v)| v.clone()), |el, modal| {
                el.child(modal)
            })
            .when_some(context_menu, |el, menu| el.child(menu))
            .when(!toasts.is_empty(), |el| el.child(render_toast_stack(&toasts, cx)))
    }
}
