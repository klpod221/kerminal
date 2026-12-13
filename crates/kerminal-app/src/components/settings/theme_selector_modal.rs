// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, SettingsTab, ToastKind};
use crate::theme::iterm_import::parse_itermcolors;
use crate::theme::presets::BUILTIN_THEMES;
use crate::theme::ui_tokens::*;
use crate::theme::ThemePalette;
use crate::ui::{icon, Button};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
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
        let (active_name, appearance_mode) = {
            let s = store.read(cx);
            (
                s.settings.terminal_theme.clone(),
                s.settings.appearance_mode,
            )
        };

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
        let store_import = store.clone();
        let custom_themes = store.read(cx).settings.custom_themes.clone();
        for custom in custom_themes {
            let palette = ThemePalette::from_theme(&custom.colors);
            let cname = custom.name.clone();
            let is_active = active_name == cname;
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
                        let name = cname.clone();
                        store_click.update(cx, |s, cx| s.select_theme(name, cx));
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
                                            .child(custom.name),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Imported theme"),
                                    ),
                            )
                            .when(is_active, |el| {
                                el.child(icon("check", 14.0, rgb(ACCENT_BLUE)))
                            }),
                    ),
            );
        }

        let appearance_card = div()
            .p_3()
            .rounded_md()
            .bg(rgb(BG_SECONDARY))
            .border_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Appearance Mode"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Follow system appearance or force Dark / Light"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(
                        [
                            crate::theme::AppearanceMode::Dark,
                            crate::theme::AppearanceMode::Light,
                            crate::theme::AppearanceMode::System,
                        ]
                        .into_iter()
                        .map(|mode| {
                            let is_sel = appearance_mode == mode;
                            let st = store.clone();
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "appearance-mode-{}",
                                    mode.label().to_lowercase()
                                )))
                                .px_2p5()
                                .py_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .bg(if is_sel {
                                    rgba(BLUE_500_20)
                                } else {
                                    rgb(BG_PRIMARY)
                                })
                                .border_1()
                                .border_color(if is_sel {
                                    rgba(BLUE_500_40)
                                } else {
                                    rgb(BORDER_GRAY_800)
                                })
                                .text_xs()
                                .text_color(rgb(if is_sel {
                                    ACCENT_BLUE
                                } else {
                                    TEXT_MUTED
                                }))
                                .child(mode.label())
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    st.update(cx, |s, cx| s.set_appearance_mode(mode, cx));
                                })
                        }),
                    ),
            );

        div()
            .flex_1()
            .min_h_0()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(appearance_card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .truncate()
                            .child("28 built-in + imported themes"),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("import-itermcolors-btn", "Import .itermcolors")
                                    .icon("upload")
                                    .on_click(move |_, cx| {
                                        let Some(path) = rfd::FileDialog::new()
                                            .add_filter("iTerm2 Color Scheme", &["itermcolors"])
                                            .pick_file()
                                        else {
                                            return;
                                        };
                                        let stem = path
                                            .file_stem()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("Imported Theme")
                                            .to_string();
                                        match std::fs::read_to_string(&path)
                                            .map_err(|e| e.to_string())
                                            .and_then(|xml| parse_itermcolors(&xml, &stem))
                                        {
                                            Ok(theme) => {
                                                let name = theme.name.clone();
                                                store_import.update(cx, |s, cx| {
                                                    s.add_custom_theme(theme, cx);
                                                    s.push_toast(
                                                        ToastKind::Success,
                                                        format!("Imported theme '{name}'"),
                                                        cx,
                                                    );
                                                });
                                            }
                                            Err(err) => {
                                                store_import.update(cx, |s, cx| {
                                                    s.push_toast(
                                                        ToastKind::Error,
                                                        format!("Import failed: {err}"),
                                                        cx,
                                                    );
                                                });
                                            }
                                        }
                                    }),
                            )
                            .child(
                                Button::new("open-fonts-from-themes", "Display & Fonts →")
                                    .active(true)
                                    .on_click(move |_, cx| {
                                        store_fonts.update(cx, |s, cx| {
                                            s.open_settings(SettingsTab::Fonts, cx);
                                        });
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .id("theme-grid-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .gap_2p5()
                    .children(cards),
            )
    }
}
