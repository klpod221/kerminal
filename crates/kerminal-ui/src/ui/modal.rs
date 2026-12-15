// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, App, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, StatefulInteractiveElement, Styled, Window,
};
use std::sync::Arc;

/// Reusable `RenderOnce` modal.
#[derive(IntoElement)]
pub struct Modal {
    title: String,
    icon_name: Option<&'static str>,
    width: Pixels,
    max_height: Pixels,
    fixed_height: bool,
    body: AnyElement,
    footer: Option<AnyElement>,
    on_close: Option<Arc<dyn Fn(&mut Window, &mut App) + 'static>>,
}

impl Modal {
    pub fn new(
        title: impl Into<String>,
        width: Pixels,
        max_height: Pixels,
        body: impl IntoElement,
    ) -> Self {
        Self {
            title: title.into(),
            icon_name: None,
            width,
            max_height,
            fixed_height: false,
            body: body.into_any_element(),
            footer: None,
            on_close: None,
        }
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon_name = Some(name);
        self
    }

    pub fn fixed_height(mut self) -> Self {
        self.fixed_height = true;
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Arc::new(handler));
        self
    }
}

impl gpui::RenderOnce for Modal {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let on_close_bg = self.on_close.clone();
        let on_close_btn = self.on_close;

        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000080))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if let Some(cb) = &on_close_bg {
                    cb(window, cx);
                }
                cx.stop_propagation();
            })
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(self.width)
                    .max_w(gpui::relative(0.92))
                    .when(self.fixed_height, |el| {
                        el.h(self.max_height).max_h(gpui::relative(0.9))
                    })
                    .when(!self.fixed_height, |el| el.max_h(self.max_height))
                    .occlude()
                    .flex()
                    .flex_col()
                    .bg(rgb(BG_TERTIARY))
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_700))
                    .rounded_lg()
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
                    .on_scroll_wheel(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_4()
                            .py_3p5()
                            .border_b_1()
                            .border_color(rgb(BORDER_GRAY_700))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .when_some(self.icon_name, |el, name| {
                                        el.child(
                                            div()
                                                .p_2()
                                                .rounded_lg()
                                                .bg(rgb(ZINC_800))
                                                .child(icon(name, 18.0, rgb(ZINC_200))),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(self.title),
                                    ),
                            )
                            .child(
                                div()
                                    .p_1p5()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(GHOST_HOVER)))
                                    .child(icon("x", 15.0, rgb(TEXT_MUTED)))
                                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                        if let Some(cb) = &on_close_btn {
                                            cb(window, cx);
                                        }
                                    }),
                            ),
                    )
                    .child(if self.fixed_height {
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(self.body)
                            .into_any_element()
                    } else {
                        div()
                            .id("modal-body-scroll")
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .child(self.body)
                            .into_any_element()
                    })
                    .when_some(self.footer, |el, f| {
                        el.child(
                            div()
                                .px_4()
                                .py_3()
                                .border_t_1()
                                .border_color(rgb(BORDER_GRAY_700))
                                .bg(rgb(BG_SECONDARY))
                                .child(f),
                        )
                    }),
            )
    }
}
