// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};

const MAX_PREVIEW_LINES: usize = 500;
const MAX_PREVIEW_BYTES: usize = 16 * 1024;

fn build_preview(text: &str) -> (String, usize, bool) {
    let total_lines = text.lines().count().max(1);
    let mut preview = String::new();
    let mut lines_taken = 0usize;
    let mut truncated = false;

    for line in text.lines() {
        if lines_taken >= MAX_PREVIEW_LINES || preview.len() + line.len() + 1 > MAX_PREVIEW_BYTES {
            truncated = true;
            break;
        }
        if !preview.is_empty() {
            preview.push('\n');
        }
        preview.push_str(line);
        lines_taken += 1;
    }

    (preview, total_lines, truncated)
}

/// Preview modal shown before pasting multi-line text into a terminal session.
pub struct MultilinePasteModal {
    focus_handle: FocusHandle,
}

impl MultilinePasteModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for MultilinePasteModal {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MultilinePasteModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let Some(pending) = store.read(cx).pending_multiline_paste.clone() else {
            return div().into_any_element();
        };

        let (preview, line_count, truncated) = build_preview(&pending.text);
        let target_count = pending.targets.len();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("file-text", 14.0, rgb(AMBER_TEXT)))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Review multi-line content before pasting into the terminal."),
                            ),
                    )
                    .child(Badge::new(format!("{line_count} lines"))),
            )
            .when(target_count > 1, |el| {
                el.child(
                    div()
                        .rounded_md()
                        .border_1()
                        .border_color(rgba(0xf59e0b44))
                        .bg(rgba(0xf59e0b14))
                        .px_2p5()
                        .py_1p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(rgb(0xfbbf24))
                        .child(icon("radio", 13.0, rgb(0xfbbf24)))
                        .child(format!(
                            "Broadcast active: this paste will be sent to {target_count} terminals."
                        )),
                )
            })
            .child(
                div()
                    .id("multiline-paste-preview")
                    .h(px(200.0))
                    .w_full()
                    .overflow_y_scroll()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .bg(rgb(BG_PRIMARY))
                    .p_2p5()
                    .text_xs()
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(preview),
            )
            .when(truncated, |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_DIM))
                        .child(format!(
                            "Preview truncated (showing first {MAX_PREVIEW_LINES} lines / 16 KB)."
                        )),
                )
            });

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
                        match ev.keystroke.key.as_str() {
                            "escape" => {
                                app_store(cx).update(cx, |s, cx| s.cancel_multiline_paste(cx));
                                cx.stop_propagation();
                            }
                            "enter" => {
                                app_store(cx).update(cx, |s, cx| s.confirm_multiline_paste(cx));
                                cx.stop_propagation();
                            }
                            _ => {}
                        }
                    }))
                    .child(Button::new("paste-cancel-btn", "Cancel").on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.cancel_multiline_paste(cx));
                    })),
            )
            .child(
                Button::new("paste-confirm-btn", "Paste")
                    .primary()
                    .on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.confirm_multiline_paste(cx));
                    }),
            );

        Modal::new("Confirm Multiline Paste", px(560.0), px(400.0), body)
            .icon("triangle-alert")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.cancel_multiline_paste(cx));
            })
            .into_any_element()
    }
}
