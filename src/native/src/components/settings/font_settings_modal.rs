// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Button, Modal, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, App, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::utils::system::get_system_fonts;

pub struct FontSettingsModal {
    search_input: Entity<TextInput>,
    system_fonts: Vec<String>,
}

impl FontSettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        let self_weak = cx.entity().downgrade();
        let store_esc = store.clone();
        let search_input = cx.new(|cx| {
            TextInput::new("Search fonts...", cx)
                .with_left_icon("search")
                .with_on_event(move |action, _, app| match action {
                TextInputAction::Changed => {
                    let _ = self_weak.update(app, |_, cx| cx.notify());
                }
                TextInputAction::Escape => {
                    store_esc.update(app, |s, cx| s.close_modal(cx));
                }
                _ => {}
            })
        });

        Self {
            search_input,
            system_fonts: get_system_fonts(),
        }
    }
}

impl Focusable for FontSettingsModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search_input.read(cx).focus_handle(cx)
    }
}

impl Render for FontSettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let (active_font, font_size, ui_scale, eff_size, palette) = {
            let s = &store.read(cx).settings;
            (
                s.font_family.clone(),
                s.font_size,
                s.ui_scale,
                s.effective_font_size(),
                s.palette.clone(),
            )
        };

        let query = self.search_input.read(cx).value().trim().to_ascii_lowercase();
        let filtered_fonts: Vec<String> = self
            .system_fonts
            .iter()
            .filter(|f| query.is_empty() || f.to_ascii_lowercase().contains(&query))
            .take(80)
            .cloned()
            .collect();

        let font_rows: Vec<_> = filtered_fonts
            .into_iter()
            .map(|font_name| {
                let is_active = font_name == active_font;
                let lower = font_name.to_ascii_lowercase();
                let is_mono = lower.contains("mono")
                    || lower.contains("code")
                    || lower.contains("nerd")
                    || lower.contains("hack");
                let store_click = store.clone();
                let name_for_click = font_name.clone();

                div()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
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
                    .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let name = name_for_click.clone();
                        store_click.update(cx, |s, cx| s.set_font_family(name, cx));
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(font_name),
                            )
                            .when(is_mono, |el| el.child(Badge::new("Mono").success())),
                    )
                    .when(is_active, |el| el.child(icon("check", 14.0, rgb(ACCENT_BLUE))))
            })
            .collect();

        let size_presets = [
            ("Small (11px)", 11.0f32),
            ("Medium (13px)", 13.0),
            ("Large (16px)", 16.0),
        ];
        let scale_presets = [100u16, 125, 150, 175, 200];

        let store_minus = store.clone();
        let store_plus = store.clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(palette.background)
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_700))
                    .font_family(active_font)
                    .text_size(px(eff_size))
                    .text_color(palette.foreground)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child("❯ echo \"Kerminal Native — Tiếng Việt IME ✓\"")
                    .child("❯ ls -lah │ -> => != === ┌──┐"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(format!("Font Size: {:.0}px", font_size)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .children(size_presets.into_iter().map(|(lbl, sz)| {
                                let active = (font_size - sz).abs() < 0.1;
                                let store_sz = store.clone();
                                Button::new(lbl, lbl).active(active).on_click(move |_, cx| {
                                    store_sz.update(cx, |s, cx| s.set_font_size(sz, cx));
                                })
                            }))
                            .child(Button::new("font-minus", "−").on_click(move |_, cx| {
                                store_minus
                                    .update(cx, |s, cx| s.set_font_size(font_size - 1.0, cx));
                            }))
                            .child(Button::new("font-plus", "+").on_click(move |_, cx| {
                                store_plus
                                    .update(cx, |s, cx| s.set_font_size(font_size + 1.0, cx));
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(format!("Display Scale: {ui_scale}%")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .children(scale_presets.into_iter().map(|sc| {
                                let store_sc = store.clone();
                                let label = format!("{sc}%");
                                Button::new(("scale", sc as u64), label)
                                    .active(ui_scale == sc)
                                    .on_click(move |_, cx| {
                                        store_sc.update(cx, |s, cx| s.set_ui_scale(sc, cx));
                                    })
                            })),
                    ),
            )
            .child(self.search_input.clone())
            .child(
                div()
                    .id("fonts-scroll")
                    .max_h(px(210.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(font_rows),
            );

        let store_reset = store.clone();
        let store_done = store.clone();
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                Button::new("fonts-reset", "Reset to Defaults")
                    .danger()
                    .on_click(move |_, cx| {
                        store_reset.update(cx, |s, cx| s.reset_display_defaults(cx));
                    }),
            )
            .child(Button::new("fonts-done", "Done").on_click(move |_, cx| {
                store_done.update(cx, |s, cx| s.close_modal(cx));
            }));

        Modal::new("Display & Font Settings", px(620.0), px(620.0), body)
            .icon("type")
            .footer(footer)
            .on_close(move |_, cx| {
                store.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
