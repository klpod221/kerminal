// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Modal};
use gpui::{
    div, img, linear_color_stop, linear_gradient, px, rgb, rgba, Context, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
};

pub struct AboutModal;

impl AboutModal {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}

fn info_link_row(
    left_icon: &'static str,
    label: &'static str,
    value: &'static str,
    url: &'static str,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_xs()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(rgb(ZINC_400))
                .child(icon(left_icon, 14.0, rgb(ZINC_400)))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .text_color(rgb(ZINC_200))
                .font_weight(FontWeight::MEDIUM)
                .hover(|s| s.text_color(rgb(TEXT_PRIMARY)))
                .child(value)
                .child(icon("external-link", 12.0, rgb(TEXT_DIM)))
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    let _ = open::that(url);
                }),
        )
}

impl Render for AboutModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            // App Header (centered logo, title, badges, tagline)
            .child(
                div()
                    .pt_1()
                    .pb_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(img("images/logo_250.png").size(px(80.0)).mb_2p5())
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Kerminal"),
                    )
                    .child(
                        div()
                            .mt_1p5()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(Badge::new(concat!("v", env!("CARGO_PKG_VERSION"))).accent())
                            .child(Badge::new(env!("CARGO_PKG_LICENSE"))),
                    )
                    .child(
                        div()
                            .mt_2()
                            .max_w(px(360.0))
                            .text_xs()
                            .text_color(rgb(ZINC_400))
                            .text_center()
                            .child("Modern Terminal Emulator & SSH Manager"),
                    ),
            )
            // Links & Author card
            .child(
                div()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgba(ZINC_700_60))
                    .bg(rgba(ZINC_800_40))
                    .p_3p5()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(info_link_row(
                        "user",
                        "Author",
                        "Bùi Thanh Xuân (klpod221)",
                        "https://klpod221.com",
                    ))
                    .child(div().h(px(1.0)).w_full().bg(rgba(ZINC_700_40)))
                    .child(info_link_row(
                        "github",
                        "Repository",
                        "klpod221/kerminal",
                        "https://github.com/klpod221/kerminal",
                    )),
            )
            // Support Kerminal card
            .child(
                div()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgba(ZINC_700_60))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(rgba(ZINC_800_70), 0.0),
                        linear_color_stop(rgba(0x18181bb3), 1.0),
                    ))
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("heart", 16.0, rgb(ROSE_TEXT)))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Support Kerminal"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(ZINC_400))
                            .child("If Kerminal improves your daily terminal workflow, consider sponsoring to support continuous updates and new features."),
                    )
                    .child(
                        div()
                            .pt_1()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_3p5()
                                    .py_2p5()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(rgba(PINK_BORDER))
                                    .bg(rgba(PINK_BG))
                                    .hover(|s| {
                                        s.bg(rgba(PINK_BG_HOVER))
                                            .border_color(rgba(PINK_BORDER_HOVER))
                                    })
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {
                                        let _ = open::that("https://github.com/sponsors/klpod221");
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(icon("github", 15.0, rgb(PINK_TEXT)))
                                            .child("GitHub Sponsors"),
                                    )
                                    .child(icon("external-link", 12.0, rgb(PINK_TEXT))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_3p5()
                                    .py_2p5()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(rgba(AMBER_BORDER))
                                    .bg(rgba(AMBER_BG))
                                    .hover(|s| {
                                        s.bg(rgba(AMBER_BG_HOVER))
                                            .border_color(rgba(AMBER_BORDER_HOVER))
                                    })
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {
                                        let _ = open::that("https://www.buymeacoffee.com/klpod221");
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(icon("coffee", 15.0, rgb(AMBER_TEXT)))
                                            .child("Buy Me a Coffee"),
                                    )
                                    .child(icon("external-link", 12.0, rgb(AMBER_TEXT))),
                            ),
                    ),
            );

        Modal::new("About Kerminal", px(480.0), px(600.0), body)
            .icon("info")
            .on_close(move |_, cx| {
                store.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
