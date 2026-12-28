// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::components::terminal::TerminalView;
use crate::theme::Theme;
use crate::ui::{icon, Badge};
use crate::workspace::workspace_store;
use gpui::{
    div, px, size, App, AppContext, Bounds, Context, Entity, Focusable, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, Styled, TitlebarOptions, Window,
    WindowBounds, WindowOptions,
};

/// Secondary window hosting a detached terminal tab without disconnecting its PTY/SSH session.
pub struct DetachedTabWindow {
    tab_id: String,
    tab_title: String,
    view: Entity<TerminalView>,
    reattached: bool,
}

impl DetachedTabWindow {
    pub fn new(
        tab_id: String,
        tab_title: String,
        view: Entity<TerminalView>,
        cx: &mut Context<Self>,
    ) -> Self {
        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();
        Self {
            tab_id,
            tab_title,
            view,
            reattached: false,
        }
    }
}

impl Render for DetachedTabWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let title = workspace_store(cx)
            .read(cx)
            .detached_tabs
            .get(&self.tab_id)
            .map(|e| e.tab.title.clone())
            .unwrap_or_else(|| self.tab_title.clone());
        self.tab_title = title.clone();

        let tid_reattach = self.tab_id.clone();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(c.bg_primary)
            .font_family("FiraCode Nerd Font")
            .child(
                div()
                    .h(px(32.0))
                    .min_h(px(32.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .bg(c.bg_primary)
                    .border_b_1()
                    .border_color(c.border_subtle)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("terminal", 13.0, c.accent))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_primary)
                                    .truncate()
                                    .child(title),
                            )
                            .child(Badge::new("Detached").accent()),
                    )
                    .child(
                        div()
                            .id("detached-reattach-btn")
                            .px_2p5()
                            .py_1()
                            .rounded_sm()
                            .bg(c.bg_secondary)
                            .border_1()
                            .border_color(c.border_subtle)
                            .hover(|s| s.bg(c.surface_hover))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .cursor_pointer()
                            .child(icon("arrow-left", 12.0, c.text_secondary))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child("Re-attach"),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.reattached = true;
                                    workspace_store(cx).update(cx, |w, cx| {
                                        w.reattach_tab(&tid_reattach, cx);
                                    });
                                    window.remove_window();
                                    cx.stop_propagation();
                                }),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().size_full().child(self.view.clone()))
    }
}

/// Detaches a tab from the main workspace into its own window without closing the session.
pub fn open_detached_tab_window(panel_id: &str, tab_id: &str, cx: &mut App) {
    let Some((tab, view)) = workspace_store(cx).update(cx, |w, cx| w.detach_tab(panel_id, tab_id, cx))
    else {
        return;
    };

    let tab_id_owned = tab.id.clone();
    let title = tab.title.clone();
    let win_title = format!("Kerminal — {title}");
    let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
    let options = WindowOptions {
        app_id: Some("com.klpod221.Kerminal".to_string()),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(win_title.into()),
            ..Default::default()
        }),
        ..Default::default()
    };

    let tab_id_err = tab.id.clone();
    let task = cx.open_window(options, move |window, cx| {
        let focus = view.read(cx).focus_handle(cx);
        let entity = cx.new(|cx| DetachedTabWindow::new(tab_id_owned.clone(), title, view, cx));
        let entity_close = entity.clone();
        let tid_close = tab_id_owned.clone();
        window.on_window_should_close(cx, move |_window, cx| {
            if !entity_close.read(cx).reattached {
                workspace_store(cx).update(cx, |w, cx| w.close_detached_tab(&tid_close, cx));
            }
            true
        });
        window.focus(&focus, cx);
        entity
    });
    cx.spawn(async move |cx| {
        if let Err(err) = task.await {
            log::error!("Failed to open detached tab window: {err}");
            cx.update(|cx| {
                workspace_store(cx).update(cx, |w, cx| {
                    w.reattach_tab(&tab_id_err, cx);
                });
            });
        }
    })
    .detach();
}
