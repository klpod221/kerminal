// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::shortcuts::ShortcutCategory;
use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};

pub struct KeyboardShortcutsModal;

impl KeyboardShortcutsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self
    }
}

impl Render for KeyboardShortcutsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let shortcuts_reg = &store.read(cx).shortcuts;
        let conflicts = shortcuts_reg.detect_conflicts();

        let mut sections = Vec::new();
        for category in ShortcutCategory::ALL {
            let rows: Vec<_> = shortcuts_reg
                .shortcuts()
                .iter()
                .filter(|sc| sc.category == category)
                .map(|sc| {
                    let binding_text = sc.active_binding().format();
                    let is_custom = sc.is_customized();
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(BG_SECONDARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(rgb(TEXT_SECONDARY)).child(sc.label))
                                .when(is_custom, |el| el.child(Badge::new("Custom").accent())),
                        )
                        .child(Badge::new(binding_text).accent())
                })
                .collect();

            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_MUTED))
                            .child(category.as_str()),
                    )
                    .children(rows),
            );
        }

        let conflict_summary = conflicts
            .iter()
            .map(|c| format!("{} ({} actions)", c.binding_label, c.actions.len()))
            .collect::<Vec<_>>()
            .join(", ");

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .when(!conflicts.is_empty(), |el| {
                el.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(0x450a0a))
                        .border_1()
                        .border_color(rgb(0x991b1b))
                        .text_xs()
                        .text_color(rgb(0xfca5a5))
                        .child(format!("Shortcut conflict(s): {conflict_summary}")),
                )
            })
            .child(
                div()
                    .id("shortcuts-scroll")
                    .max_h(px(430.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(sections),
            );

        let store_reset = store.clone();
        let store_close = store.clone();
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                Button::new("shortcuts-reset", "Reset All")
                    .danger()
                    .on_click(move |_, cx| {
                        store_reset.update(cx, |s, cx| s.reset_shortcuts(cx));
                    }),
            )
            .child(
                Button::new("shortcuts-close", "Close").on_click(move |_, cx| {
                    store_close.update(cx, |s, cx| s.close_modal(cx));
                }),
            );

        Modal::new("Keyboard Shortcuts (27)", px(560.0), px(580.0), body)
            .icon("keyboard")
            .footer(footer)
            .on_close(move |_, cx| {
                store.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
