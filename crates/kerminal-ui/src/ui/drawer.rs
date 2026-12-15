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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerPosition {
    Left,
    Right,
}

type DrawerCloseCallback = Arc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Reusable `RenderOnce` slide-over drawer.
#[derive(IntoElement)]
pub struct Drawer {
    title: String,
    position: DrawerPosition,
    width: Pixels,
    icon_name: Option<&'static str>,
    header_action: Option<AnyElement>,
    body: AnyElement,
    footer: Option<AnyElement>,
    on_close: Option<DrawerCloseCallback>,
}

impl Drawer {
    pub fn new(title: impl Into<String>, body: impl IntoElement) -> Self {
        Self {
            title: title.into(),
            position: DrawerPosition::Left,
            width: px(360.0),
            icon_name: None,
            header_action: None,
            body: body.into_any_element(),
            footer: None,
            on_close: None,
        }
    }

    pub fn position(mut self, position: DrawerPosition) -> Self {
        self.position = position;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon_name = Some(name);
        self
    }

    pub fn header_action(mut self, el: impl IntoElement) -> Self {
        self.header_action = Some(el.into_any_element());
        self
    }

    pub fn footer(mut self, el: impl IntoElement) -> Self {
        self.footer = Some(el.into_any_element());
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Arc::new(handler));
        self
    }
}

impl gpui::RenderOnce for Drawer {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let on_close_bg = self.on_close.clone();
        let on_close_btn = self.on_close;

        let panel = div()
            .w(self.width)
            .h_full()
            .occlude()
            .flex()
            .flex_col()
            .bg(rgb(BG_SECONDARY))
            .when(self.position == DrawerPosition::Left, |el| {
                el.border_r_1().border_color(rgb(BORDER_GRAY_800))
            })
            .when(self.position == DrawerPosition::Right, |el| {
                el.border_l_1().border_color(rgb(BORDER_GRAY_800))
            })
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .px_4()
                    .py_3()
                    .bg(rgb(BG_PRIMARY))
                    .border_b_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when_some(self.icon_name, |el, name| {
                                        el.child(
                                            div()
                                                .p_1p5()
                                                .rounded_md()
                                                .bg(rgba(BLUE_500_20))
                                                .child(icon(name, 14.0, rgb(BLUE_400))),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(self.title),
                                    ),
                            )
                            .child(
                                div()
                                    .id("drawer-close-btn")
                                    .p_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                    .child(icon("x", 15.0, rgb(TEXT_MUTED)))
                                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                        if let Some(cb) = &on_close_btn {
                                            cb(window, cx);
                                        }
                                        cx.stop_propagation();
                                    }),
                            ),
                    )
                    .when_some(self.header_action, |el, action| el.child(action)),
            )
            .child(
                div()
                    .id("drawer-scroll-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.body),
            )
            .when_some(self.footer, |el, footer| {
                el.child(
                    div()
                        .px_4()
                        .py_3()
                        .bg(rgb(BG_PRIMARY))
                        .border_t_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .child(footer),
                )
            });

        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .when(self.position == DrawerPosition::Right, |el| {
                el.justify_end()
            })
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
            .child(panel)
    }
}
