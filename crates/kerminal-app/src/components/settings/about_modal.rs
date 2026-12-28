// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::palette::StatusPalette;
use crate::theme::{Theme, ThemeColors};
use crate::ui::{icon, Badge};
use gpui::{
    div, img, linear_color_stop, linear_gradient, px, rgba, Context, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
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
    c: ThemeColors,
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
                .text_color(c.text_muted)
                .child(icon(left_icon, 14.0, c.text_muted))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .text_color(c.text_secondary)
                .font_weight(FontWeight::MEDIUM)
                .hover(move |s| s.text_color(c.text_primary))
                .child(value)
                .child(icon("external-link", 12.0, c.text_dim))
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    let _ = open::that(url);
                }),
        )
}

impl Render for AboutModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let card_grad_end = if theme.is_light {
            c.bg_tertiary
        } else {
            rgba(0x18181bb3)
        };

        div()
            .id("about-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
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
                            .text_color(c.text_primary)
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
                            .text_color(c.text_muted)
                            .text_center()
                            .child("Modern Terminal Emulator & SSH Manager built in Pure Rust with GPUI"),
                    ),
            )
            // Links & Author card
            .child(
                div()
                    .rounded_xl()
                    .border_1()
                    .border_color(c.border_subtle)
                    .bg(c.bg_tertiary)
                    .p_3p5()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(info_link_row(
                        "user",
                        "Author",
                        "Bùi Thanh Xuân (klpod221)",
                        "https://klpod221.com",
                        c,
                    ))
                    .child(div().h(px(1.0)).w_full().bg(c.border_subtle))
                    .child(info_link_row(
                        "github",
                        "Repository",
                        "klpod221/kerminal",
                        "https://github.com/klpod221/kerminal",
                        c,
                    )),
            )
            // Support Kerminal card
            .child(
                div()
                    .rounded_xl()
                    .border_1()
                    .border_color(c.border_subtle)
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(c.bg_tertiary, 0.0),
                        linear_color_stop(card_grad_end, 1.0),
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
                            .child(icon("heart", 16.0, p.rose_text))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_primary)
                                    .child("Support Kerminal"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("If Kerminal improves your daily terminal and SSH workflow, consider sponsoring to support continuous updates and new features."),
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
                                    .border_color(p.pink_border)
                                    .bg(p.pink_bg)
                                    .hover(move |s| {
                                        s.bg(p.pink_bg_hover)
                                            .border_color(p.pink_border_hover)
                                    })
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {
                                        let _ = open::that("https://github.com/sponsors/klpod221");
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(icon("github", 15.0, p.pink_text))
                                            .child("GitHub Sponsors"),
                                    )
                                    .child(icon("external-link", 12.0, p.pink_text)),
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
                                    .border_color(p.amber_border)
                                    .bg(p.amber_bg)
                                    .hover(move |s| {
                                        s.bg(p.amber_bg_hover)
                                            .border_color(p.amber_border_hover)
                                    })
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c.text_primary)
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {
                                        let _ = open::that("https://www.buymeacoffee.com/klpod221");
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(icon("coffee", 15.0, p.amber_text))
                                            .child("Buy Me a Coffee"),
                                    )
                                    .child(icon("external-link", 12.0, p.amber_text)),
                            ),
                    ),
            )
    }
}
