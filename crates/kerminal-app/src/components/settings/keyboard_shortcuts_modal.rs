// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::shortcuts::ShortcutCategory;
use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{Badge, Button, Kbd, ListRow};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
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
        let theme = Theme::active(cx);
        let c = theme.colors;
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
                    ListRow::new(format!("sc-row-{}-{:?}", category.as_str(), sc.id))
                        .leading(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(c.text_secondary).child(sc.label))
                                .when(is_custom, |el| el.child(Badge::new("Custom").accent())),
                        )
                        .trailing(Kbd::new(binding_text))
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
                            .text_color(c.text_muted)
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
                        .bg(gpui::rgb(0x450a0a))
                        .border_1()
                        .border_color(gpui::rgb(0x991b1b))
                        .text_xs()
                        .text_color(gpui::rgb(0xfca5a5))
                        .child(format!("Shortcut conflict(s): {conflict_summary}")),
                )
            })
            .child(
                div()
                    .id("shortcuts-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(sections),
            );

        let store_reset = store;
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(body.flex_1().min_h_0().p_5())
            .child(
                div()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(
                        Button::new("shortcuts-reset", "Reset All")
                            .danger()
                            .on_click(move |_, cx| {
                                store_reset.update(cx, |s, cx| s.reset_shortcuts(cx));
                            }),
                    ),
            )
    }
}
