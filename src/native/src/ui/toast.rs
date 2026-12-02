// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind, ToastMessage};
use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::{
    div, px, rgb, rgba, App, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Styled,
};

pub fn render_toast_stack(toasts: &[ToastMessage], cx: &App) -> impl IntoElement {
    let store = app_store(cx);
    div()
        .absolute()
        .bottom_4()
        .right_4()
        .flex()
        .flex_col()
        .gap_2()
        .children(toasts.iter().map(|toast| {
            let (border, icon_bg, icon_name, icon_col) = match toast.kind {
                ToastKind::Success => (
                    rgba(0x15803d80),
                    rgba(0x22c55e33),
                    "check",
                    rgb(0x4ade80),
                ),
                ToastKind::Error => (
                    rgba(0xb91c1c80),
                    rgba(0xef444433),
                    "x",
                    rgb(0xf87171),
                ),
                ToastKind::Warning => (
                    rgba(0xa1620780),
                    rgba(0xeab30833),
                    "triangle-alert",
                    rgb(0xfacc15),
                ),
                ToastKind::Info => (
                    rgba(0x1d4ed880),
                    rgba(0x3b82f633),
                    "info",
                    rgb(0x60a5fa),
                ),
            };
            let toast_id = toast.id;
            let store_close = store.clone();

            div()
                .min_w(px(280.0))
                .max_w(px(460.0))
                .px_3p5()
                .py_2p5()
                .rounded_lg()
                .bg(rgb(BG_TERTIARY))
                .border_1()
                .border_color(border)
                .shadow_lg()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .p_1p5()
                        .rounded_md()
                        .bg(icon_bg)
                        .child(icon(icon_name, 14.0, icon_col)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(toast.text.clone()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("toast-close-{toast_id}")))
                        .p_1()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                        .child(icon("x", 13.0, rgb(TEXT_MUTED)))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            store_close.update(cx, |s, cx| s.dismiss_toast(toast_id, cx));
                            cx.stop_propagation();
                        }),
                )
        }))
}
