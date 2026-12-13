// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Button, Modal};
use gpui::{
    div, px, rgb, ClipboardItem, Context, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, SharedString, StatefulInteractiveElement,
    Styled, Window,
};

/// Keyboard-driven modal for copying visible URLs, paths, IPs, UUIDs, and git hashes.
pub struct QuickSelectModal {
    focus_handle: FocusHandle,
}

impl QuickSelectModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }

    fn pick_index(&self, idx: usize, cx: &mut Context<Self>) {
        let store = app_store(cx);
        let value = store.read(cx).pending_quick_select.get(idx).cloned();
        if let Some(text) = value {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            store.update(cx, |s, cx| {
                s.push_toast(ToastKind::Success, format!("Copied: {text}"), cx);
                s.pending_quick_select.clear();
                s.close_modal(cx);
            });
        }
    }
}

impl Focusable for QuickSelectModal {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for QuickSelectModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let matches = app_store(cx).read(cx).pending_quick_select.clone();
        let entity = cx.entity().clone();

        let body = div()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "escape" {
                    app_store(cx).update(cx, |s, cx| {
                        s.pending_quick_select.clear();
                        s.close_modal(cx);
                    });
                    cx.stop_propagation();
                    return;
                }
                if key.len() == 1 {
                    let ch = key.as_bytes()[0].to_ascii_lowercase();
                    if ch.is_ascii_lowercase() {
                        let idx = (ch - b'a') as usize;
                        this.pick_index(idx, cx);
                        cx.stop_propagation();
                    }
                }
            }))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child("Press a letter key or click an item to copy it to the clipboard."),
            )
            .child(
                div()
                    .id("quick-select-scroll")
                    .max_h(px(340.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(matches.into_iter().enumerate().take(26).map(|(idx, text)| {
                        let hint = ((b'A' + idx as u8) as char).to_string();
                        let ent = entity.clone();
                        div()
                            .id(SharedString::from(format!("qs-item-{idx}")))
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(rgb(BG_SECONDARY))
                            .border_1()
                            .border_color(rgb(BORDER_GRAY_800))
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                            .child(Badge::new(hint).accent())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .truncate()
                                    .child(text),
                            )
                            .child(icon("copy", 12.0, rgb(TEXT_DIM)))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                ent.update(cx, |this, cx| this.pick_index(idx, cx));
                                cx.stop_propagation();
                            })
                    })),
            );

        let footer = div().flex().justify_end().w_full().child(
            Button::new("qs-close-btn", "Close").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| {
                    s.pending_quick_select.clear();
                    s.close_modal(cx);
                });
            }),
        );

        Modal::new("Quick Select", px(580.0), px(460.0), body)
            .icon("copy")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| {
                    s.pending_quick_select.clear();
                    s.close_modal(cx);
                });
            })
            .into_any_element()
    }
}
