// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal};
use crate::theme::presets::BUILTIN_THEMES;
use crate::theme::ui_tokens::*;
use crate::theme::ThemePalette;
use crate::ui::{icon, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};

pub struct ThemeSelectorModal;

impl ThemeSelectorModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self
    }
}

impl Render for ThemeSelectorModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let active_name = store.read(cx).settings.terminal_theme.clone();

        let mut cards = Vec::with_capacity(BUILTIN_THEMES.len());
        for &(name, builder) in BUILTIN_THEMES {
            let theme = builder();
            let palette = ThemePalette::from_theme(&theme);
            let is_active = active_name == name;
            let store_click = store.clone();

            cards.push(
                div()
                    .w(px(195.0))
                    .p_3()
                    .rounded_md()
                    .bg(if is_active {
                        rgb(SURFACE_HOVER)
                    } else {
                        rgb(BG_SECONDARY)
                    })
                    .border_1()
                    .border_color(if is_active {
                        rgba(BORDER_ACCENT_ACTIVE_RGBA)
                    } else {
                        rgba(ZINC_700_60)
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        store_click.update(cx, |s, cx| s.select_theme(name.to_string(), cx));
                    })
                    .child(
                        div()
                            .h(px(36.0))
                            .w_full()
                            .rounded_sm()
                            .bg(palette.background)
                            .border_1()
                            .border_color(rgb(BORDER_GRAY_700))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.foreground)
                                    .child("Aa"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().size(px(8.0)).rounded_full().bg(palette.ansi[1]))
                                    .child(div().size(px(8.0)).rounded_full().bg(palette.ansi[2]))
                                    .child(div().size(px(8.0)).rounded_full().bg(palette.ansi[3]))
                                    .child(div().size(px(8.0)).rounded_full().bg(palette.ansi[4])),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child(if palette.is_light {
                                                "Light theme"
                                            } else {
                                                "Dark theme"
                                            }),
                                    ),
                            )
                            .when(is_active, |el| {
                                el.child(icon("check", 14.0, rgb(ACCENT_BLUE)))
                            }),
                    ),
            );
        }

        let store_fonts = store.clone();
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
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child("28 built-in themes — click any card to preview live"),
                    )
                    .child(
                        Button::new("open-fonts-from-themes", "Display & Fonts →")
                            .active(true)
                            .on_click(move |_, cx| {
                                store_fonts.update(cx, |s, cx| {
                                    s.open_modal(ActiveModal::FontSettings, cx);
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .id("theme-grid-scroll")
                    .max_h(px(430.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .gap_2p5()
                    .children(cards),
            );

        let store_done = store.clone();
        let footer = div()
            .flex()
            .justify_end()
            .child(Button::new("themes-done", "Done").on_click(move |_, cx| {
                store_done.update(cx, |s, cx| s.close_modal(cx));
            }));

        Modal::new("Terminal Themes", px(660.0), px(580.0), body)
            .icon("palette")
            .footer(footer)
            .on_close(move |_, cx| {
                store.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
