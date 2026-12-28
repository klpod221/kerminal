// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::agent::{AgentSkillModal, AiAgentPanel};
use crate::components::auth::{
    MasterPasswordChangeModal, MasterPasswordGate, ResetConfirmModal,
};
use crate::components::saved_commands::{
    SavedCommandDrawer, SavedCommandGroupModal, SavedCommandModal,
};
use crate::components::security::{
    CloseTabConfirmModal, DangerousCommandModal, MultilinePasteModal,
};
use crate::components::settings::SettingsModal;
use crate::components::sftp::SftpBrowserView;
use crate::components::shell::{render_top_bar, CommandPaletteModal};
use crate::components::ssh::{
    SshConfigPasswordModal, SshGroupModal, SshKeyManagerModal, SshKeyModal, SshProfileDrawer,
    SshProfileModal,
};
use crate::components::sync::{ConflictResolutionModal, ExternalDatabaseModal};
use crate::components::terminal::{HistorySearchModal, SshHostKeyModal, TerminalToolsDrawer};
use crate::components::terminal_profiles::{TerminalProfileDrawer, TerminalProfileModal};
use crate::components::tunnels::{TunnelListModal, TunnelModal};
use crate::state::{app_store, ActiveDrawer, ActiveModal, ActiveView, AuthGateState};
use crate::theme::Theme;
use crate::ui::{
    context_menu_store, render_context_menu_overlay, render_toast_stack, ContextMenuStore,
    ContextMenuStoreHandle,
};
use crate::workspace::{workspace_store, PanelManagerView};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyView, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window,
};

/// Root shell composing `TopBar`, active view (`PanelManagerView` / `SFTP`),
/// `MasterPasswordGate`, lazy `ActiveDrawer`, lazy `ActiveModal`, `ContextMenu`, and toast stack.
pub struct AppShell {
    focus_handle: FocusHandle,
    ui_font: gpui::SharedString,
    panel_manager: Entity<PanelManagerView>,
    agent_panel: Option<Entity<AiAgentPanel>>,
    sftp_view: Option<Entity<SftpBrowserView>>,
    auth_gate_view: Option<Entity<MasterPasswordGate>>,
    active_drawer: Option<(ActiveDrawer, AnyView)>,
    active_modal: Option<(ActiveModal, AnyView)>,
    pending_focus: Option<FocusHandle>,
    agent_panel_width: f32,
    resizing_agent_panel: bool,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let ctx_menu = cx.new(|_| ContextMenuStore::default());
        cx.set_global(ContextMenuStoreHandle(ctx_menu.clone()));
        cx.observe(&ctx_menu, |_, _, cx| cx.notify()).detach();

        let panel_manager = cx.new(PanelManagerView::new);
        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();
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

        store.update(cx, |s, cx| s.check_updates_background(cx));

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

            if store.read(cx).agent_panel_open && this.agent_panel.is_none() {
                this.agent_panel = Some(cx.new(AiAgentPanel::new));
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
                    ActiveDrawer::SavedCommands => {
                        let entity = cx.new(SavedCommandDrawer::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_drawer, AnyView::from(entity)))
                    }
                    ActiveDrawer::TerminalTools => {
                        let entity = cx.new(TerminalToolsDrawer::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_drawer, AnyView::from(entity)))
                    }
                };
            }

            let desired_modal = store.read(cx).active_modal;
            let current_modal = this.active_modal.as_ref().map(|(m, _)| *m);
            if current_modal != Some(desired_modal) {
                this.active_modal = match desired_modal {
                    ActiveModal::None => {
                        // Restore keyboard focus to the active terminal whenever
                        // any modal closes, regardless of which close path was
                        // used (button click, Enter, Escape, backdrop click).
                        next_focus = workspace_store(cx)
                            .read(cx)
                            .active_terminal_focus_handle(cx);
                        None
                    }
                    ActiveModal::CommandPalette => {
                        let entity = cx.new(CommandPaletteModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::Settings => {
                        let entity = cx.new(SettingsModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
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
                    ActiveModal::SavedCommandEditor => {
                        let entity = cx.new(SavedCommandModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::SavedCommandGroupEditor => {
                        let entity = cx.new(SavedCommandGroupModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::ExternalDatabaseEditor => {
                        let entity = cx.new(ExternalDatabaseModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::ConflictResolution => Some((
                        desired_modal,
                        AnyView::from(cx.new(ConflictResolutionModal::new)),
                    )),
                    ActiveModal::MultilinePaste => {
                        let entity = cx.new(MultilinePasteModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::CloseTabConfirm => {
                        let entity = cx.new(CloseTabConfirmModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                    ActiveModal::AgentSkillGuide => {
                        let entity = cx.new(AgentSkillModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired_modal, AnyView::from(entity)))
                    }
                };
            }

            if store.read(cx).active_view == ActiveView::Sftp && this.sftp_view.is_none() {
                let sftp = cx.new(SftpBrowserView::new);
                this.sftp_view = Some(sftp);
            }

            if next_focus.is_some() {
                this.pending_focus = next_focus;
            }
            cx.notify();
        })
        .detach();

        let ui_font = crate::theme::Theme::resolve_system_ui_font(cx);

        Self {
            focus_handle: cx.focus_handle(),
            ui_font,
            panel_manager,
            agent_panel: None,
            sftp_view: None,
            auth_gate_view,
            active_drawer: None,
            active_modal: None,
            pending_focus: initial_focus,
            agent_panel_width: 460.0,
            resizing_agent_panel: false,
        }
    }

    fn restore_terminal_focus(window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = workspace_store(cx).read(cx).active_terminal_focus_handle(cx) {
            window.focus(&focus, cx);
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
                if store.read(cx).active_modal == ActiveModal::DangerousCommand {
                    store.update(cx, |s, cx| s.cancel_dangerous_command(cx));
                } else {
                    store.update(cx, |s, cx| s.close_modal(cx));
                }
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
            store.update(cx, |s, cx| s.execute_shortcut(action, cx));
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
        let theme = Theme::active(cx);
        let c = theme.colors;
        if let Some(focus_handle) = self.pending_focus.take() {
            window.focus(&focus_handle, cx);
        }

        let (active_view, toasts, unlocked, appearance_mode, agent_panel_open) = {
            let s = app_store(cx).read(cx);
            (
                s.active_view,
                s.toasts.clone(),
                s.auth_gate == AuthGateState::Unlocked,
                s.settings.appearance_mode,
                s.agent_panel_open,
            )
        };
        let system_is_light = matches!(
            window.appearance(),
            gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight
        );
        let ui_colors = crate::theme::UiThemeColors::for_mode(appearance_mode, system_is_light);
        if crate::theme::Theme::active(cx).is_light != ui_colors.is_light {
            klpod221_gpui::apply_theme(
                cx,
                ui_colors.is_light,
                crate::palette::DEFAULT_ACCENT_HEX,
            );
        }

        let agent_panel_view = if agent_panel_open {
            self.agent_panel.clone()
        } else {
            None
        };

        let main_content = match active_view {
            ActiveView::Workspace => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .child(self.panel_manager.clone()),
            ActiveView::Sftp => {
                if let Some(sftp) = &self.sftp_view {
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .h_full()
                        .child(sftp.clone())
                } else {
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(c.bg_primary)
                        .text_sm()
                        .text_color(c.text_muted)
                        .child("Loading SFTP Browser...")
                }
            }
        };

        let workspace_with_sidecar = div()
            .flex_1()
            .min_h_0()
            .size_full()
            .flex()
            .flex_row()
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, window, cx| {
                if this.resizing_agent_panel {
                    let vp_w = f32::from(window.viewport_size().width);
                    let next_w = (vp_w - f32::from(ev.position.x)).clamp(320.0, 900.0);
                    if (this.agent_panel_width - next_w).abs() >= 1.0 {
                        this.agent_panel_width = next_w;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(|this, _, _, _| {
                this.resizing_agent_panel = false;
            }))
            .child(main_content)
            .when_some(agent_panel_view, |el, panel| {
                let w = self.agent_panel_width;
                el.child(
                    div()
                        .id("agent-sidecar-resizer")
                        .w(px(4.0))
                        .flex_shrink_0()
                        .h_full()
                        .bg(c.border_subtle)
                        .hover(|s| s.bg(c.accent))
                        .cursor_col_resize()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.resizing_agent_panel = true;
                                cx.stop_propagation();
                            }),
                        ),
                )
                .child(
                    div()
                        .w(px(w))
                        .flex_shrink_0()
                        .h_full()
                        .child(panel),
                )
            });

        let context_menu = render_context_menu_overlay(window, cx);

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family(self.ui_font.clone())
            .bg(c.bg_primary)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_global_key_down))
            .when(unlocked, |el| {
                let drawer_view = self.active_drawer.as_ref().map(|(_, v)| v.clone());
                let modal_view = self.active_modal.as_ref().map(|(_, v)| v.clone());
                el.child(render_top_bar(ui_colors, cx)).child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(workspace_with_sidecar)
                        .when_some(drawer_view, |inner, drawer| inner.child(drawer))
                        .when_some(modal_view, |inner, modal| inner.child(modal)),
                )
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
                if !unlocked {
                    self.active_modal.as_ref().map(|(_, v)| v.clone())
                } else {
                    None
                },
                |el, modal| el.child(modal),
            )
            .when_some(context_menu, |el, menu| el.child(menu))
            .when(!toasts.is_empty(), |el| {
                let store = app_store(cx);
                el.child(render_toast_stack(&toasts, move |id, cx| {
                    store.update(cx, |s, cx| s.dismiss_toast(id, cx));
                }))
            })
    }
}
