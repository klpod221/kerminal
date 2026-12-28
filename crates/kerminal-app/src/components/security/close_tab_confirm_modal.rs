// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{icon, Button, Modal};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, Context, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, Styled, Window,
};

/// Confirmation modal shown before closing an active terminal tab.
pub struct CloseTabConfirmModal {
    focus_handle: FocusHandle,
    dont_ask_again: bool,
}

impl CloseTabConfirmModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            dont_ask_again: false,
        }
    }
}

impl Focusable for CloseTabConfirmModal {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CloseTabConfirmModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let store = app_store(cx);
        let Some(pending) = store.read(cx).pending_close_tab.clone() else {
            return div().into_any_element();
        };

        let kind_label = if pending.is_ssh {
            "SSH session"
        } else {
            "terminal session"
        };
        let checked = self.dont_ask_again;
        let entity = cx.entity().clone();
        let panel_id = pending.panel_id.clone();
        let tab_id = pending.tab_id.clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2p5()
                    .child(icon("triangle-alert", 16.0, p.amber_text))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .child(format!("Close \"{}\"?", pending.title)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child(format!(
                                        "Closing this tab will terminate the active {kind_label}."
                                    )),
                            ),
                    ),
            )
            .child(
                div()
                    .id("close-tab-dont-ask")
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        entity.update(cx, |this, cx| {
                            this.dont_ask_again = !this.dont_ask_again;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .w(px(14.0))
                            .h(px(14.0))
                            .rounded(px(3.0))
                            .border_1()
                            .border_color(if checked {
                                c.accent
                            } else {
                                gpui::rgba(0x71717a88)
                            })
                            .bg(if checked {
                                c.accent_bg
                            } else {
                                gpui::rgba(0x00000000)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(checked, |el| el.child(icon("check", 10.0, c.accent))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_secondary)
                            .child("Don't ask again when closing active tabs"),
                    ),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(
                div()
                    .track_focus(&self.focus_handle)
                    .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                        if ev.keystroke.key == "escape" {
                            app_store(cx).update(cx, |s, cx| {
                                s.pending_close_tab = None;
                                s.close_modal(cx);
                            });
                            cx.stop_propagation();
                        }
                    }))
                    .child(Button::new("close-tab-cancel-btn", "Cancel").on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| {
                            s.pending_close_tab = None;
                            s.close_modal(cx);
                        });
                    })),
            )
            .child(
                Button::new("close-tab-confirm-btn", "Close Tab")
                    .danger()
                    .on_click(move |_, cx| {
                        app_store(cx).update(cx, |s, cx| {
                            if checked {
                                s.set_confirm_close_tab(false, cx);
                            }
                            s.pending_close_tab = None;
                            s.close_modal(cx);
                        });
                        workspace_store(cx)
                            .update(cx, |w, cx| w.close_tab(&panel_id, &tab_id, cx));
                    }),
            );

        Modal::new("Close Active Session?", px(440.0), px(250.0), body)
            .icon("x")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| {
                    s.pending_close_tab = None;
                    s.close_modal(cx);
                });
            })
            .into_any_element()
    }
}
