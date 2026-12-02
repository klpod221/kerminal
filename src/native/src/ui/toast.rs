// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{ToastKind, ToastMessage};
use crate::theme::ui_tokens::*;
use gpui::{div, rgb, IntoElement, ParentElement, Styled};

pub fn render_toast_stack(toasts: &[ToastMessage]) -> impl IntoElement {
    div()
        .absolute()
        .bottom_4()
        .right_4()
        .flex()
        .flex_col()
        .gap_2()
        .children(toasts.iter().map(|toast| {
            let (bg, border, text_col) = match toast.kind {
                ToastKind::Success => (rgb(0x064e3b), rgb(0x10b981), rgb(0xd1fae5)),
                ToastKind::Error => (rgb(0x450a0a), rgb(0xef4444), rgb(0xfecaca)),
                ToastKind::Info => (rgb(BG_TERTIARY), rgb(ACCENT_BLUE), rgb(TEXT_PRIMARY)),
            };
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(bg)
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(text_col)
                .shadow_md()
                .child(toast.text.clone())
        }))
}
