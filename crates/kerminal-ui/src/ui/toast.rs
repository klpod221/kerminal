// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::{
    div, px, rgb, rgba, App, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, Styled,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
}

pub fn render_toast_stack(
    toasts: &[ToastMessage],
    on_dismiss: impl Fn(u64, &mut App) + Clone + 'static,
) -> impl IntoElement {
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
                    rgba(SUCCESS_BORDER),
                    rgba(SUCCESS_BG),
                    "check",
                    rgb(SUCCESS_BRIGHT),
                ),
                ToastKind::Error => (
                    rgba(DANGER_BORDER),
                    rgba(DANGER_BG_STRONG),
                    "x",
                    rgb(DANGER_ICON),
                ),
                ToastKind::Warning => (
                    rgba(WARNING_BORDER),
                    rgba(WARNING_BG),
                    "triangle-alert",
                    rgb(WARNING_TEXT),
                ),
                ToastKind::Info => (
                    rgba(INFO_BORDER),
                    rgba(BLUE_500_20),
                    "info",
                    rgb(BLUE_400),
                ),
            };
            let toast_id = toast.id;
            let on_dismiss = on_dismiss.clone();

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
                            on_dismiss(toast_id, cx);
                            cx.stop_propagation();
                        }),
                )
        }))
}
