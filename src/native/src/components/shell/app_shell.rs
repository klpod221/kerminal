// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::security::DangerousCommandModal;
use crate::components::settings::{
    AboutModal, BackupRestoreModal, FontSettingsModal, KeyboardShortcutsModal, ThemeSelectorModal,
};
use crate::components::shell::{render_top_bar, CommandPaletteModal};
use crate::components::terminal::{HistorySearchModal, SshHostKeyModal, TerminalView};
use crate::state::{app_store, ActiveModal, ActiveView};
use crate::theme::ui_tokens::*;
use crate::ui::render_toast_stack;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, rgb, AnyView, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window,
};

/// Lean root shell that composes `TopBar`, active view, lazy modal `AnyView`, and toasts.
pub struct AppShell {
    focus_handle: FocusHandle,
    terminal_view: Entity<TerminalView>,
    active_modal: Option<(ActiveModal, AnyView)>,
    pending_focus: Option<FocusHandle>,
}

impl AppShell {
    pub fn new(terminal_view: Entity<TerminalView>, cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |this, store, cx| {
            let desired = store.read(cx).active_modal;
            let current = this.active_modal.as_ref().map(|(m, _)| *m);
            if current != Some(desired) {
                let mut next_focus = None;
                this.active_modal = match desired {
                    ActiveModal::None => None,
                    ActiveModal::CommandPalette => {
                        let entity = cx.new(CommandPaletteModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired, AnyView::from(entity)))
                    }
                    ActiveModal::ThemeSelector => Some((
                        desired,
                        AnyView::from(cx.new(ThemeSelectorModal::new)),
                    )),
                    ActiveModal::FontSettings => {
                        let entity = cx.new(FontSettingsModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired, AnyView::from(entity)))
                    }
                    ActiveModal::KeyboardShortcuts => Some((
                        desired,
                        AnyView::from(cx.new(KeyboardShortcutsModal::new)),
                    )),
                    ActiveModal::BackupRestore => Some((
                        desired,
                        AnyView::from(cx.new(BackupRestoreModal::new)),
                    )),
                    ActiveModal::About => {
                        Some((desired, AnyView::from(cx.new(AboutModal::new))))
                    }
                    ActiveModal::DangerousCommand => {
                        let entity = cx.new(DangerousCommandModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired, AnyView::from(entity)))
                    }
                    ActiveModal::HistorySearch => {
                        let entity = cx.new(HistorySearchModal::new);
                        next_focus = Some(entity.read(cx).focus_handle(cx));
                        Some((desired, AnyView::from(entity)))
                    }
                    ActiveModal::SshHostKey => {
                        Some((desired, AnyView::from(cx.new(SshHostKeyModal::new))))
                    }
                };
                this.pending_focus = next_focus;
            }
            cx.notify();
        })
        .detach();

        Self {
            focus_handle: cx.focus_handle(),
            terminal_view,
            active_modal: None,
            pending_focus: None,
        }
    }

    fn on_global_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = app_store(cx);
        let has_modal = store.read(cx).active_modal != ActiveModal::None;

        if event.keystroke.key.as_str() == "escape" && has_modal {
            store.update(cx, |s, cx| s.close_modal(cx));
            let term_focus = self.terminal_view.read(cx).focus_handle(cx);
            window.focus(&term_focus);
            cx.stop_propagation();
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
        if let Some(focus_handle) = self.pending_focus.take() {
            window.focus(&focus_handle);
        }

        let (active_view, toasts) = {
            let s = app_store(cx).read(cx);
            (s.active_view, s.toasts.clone())
        };

        let main_content = match active_view {
            ActiveView::Workspace => div().flex_1().size_full().child(self.terminal_view.clone()),
            ActiveView::Dashboard => div()
                .flex_1()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(BG_PRIMARY))
                .text_sm()
                .text_color(rgb(TEXT_MUTED))
                .child("Dashboard — scheduled in Phase 7 (switch back to Workspace in TopBar)"),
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

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family("FiraCode Nerd Font")
            .bg(rgb(BG_PRIMARY))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_global_key_down))
            .child(render_top_bar(cx))
            .child(main_content)
            .when_some(self.active_modal.as_ref().map(|(_, v)| v.clone()), |el, modal| {
                el.child(modal)
            })
            .when(!toasts.is_empty(), |el| el.child(render_toast_stack(&toasts)))
    }
}
