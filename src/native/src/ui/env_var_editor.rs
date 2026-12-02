// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::{icon, Button, TextInput};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, Styled, Window,
};
use std::collections::HashMap;

struct EnvRow {
    id: u64,
    key: Entity<TextInput>,
    value: Entity<TextInput>,
}

/// Collapsible KEY=VALUE environment variable editor matching `src/vue/components/ui/EnvVarEditor.vue`.
pub struct EnvVarEditor {
    rows: Vec<EnvRow>,
    next_id: u64,
    expanded: bool,
}

impl EnvVarEditor {
    pub fn new(initial: Option<HashMap<String, String>>, cx: &mut Context<Self>) -> Self {
        let mut rows = Vec::new();
        let mut next_id = 1;
        if let Some(map) = initial {
            let mut pairs: Vec<(String, String)> = map.into_iter().collect();
            pairs.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, v) in pairs {
                let key_input = cx.new(|cx| {
                    let mut t = TextInput::new("KEY", cx);
                    t.set_value(k, cx);
                    t
                });
                let val_input = cx.new(|cx| {
                    let mut t = TextInput::new("VALUE", cx);
                    t.set_value(v, cx);
                    t
                });
                rows.push(EnvRow {
                    id: next_id,
                    key: key_input,
                    value: val_input,
                });
                next_id += 1;
            }
        }
        Self {
            rows,
            next_id,
            expanded: false,
        }
    }

    pub fn add_row(&mut self, cx: &mut Context<Self>) {
        let key_input = cx.new(|cx| TextInput::new("KEY", cx));
        let val_input = cx.new(|cx| TextInput::new("VALUE", cx));
        self.rows.push(EnvRow {
            id: self.next_id,
            key: key_input,
            value: val_input,
        });
        self.next_id += 1;
        self.expanded = true;
        cx.notify();
    }

    pub fn remove_row(&mut self, id: u64, cx: &mut Context<Self>) {
        self.rows.retain(|r| r.id != id);
        cx.notify();
    }

    pub fn collect(&self, cx: &gpui::App) -> Option<HashMap<String, String>> {
        let mut map = HashMap::new();
        for row in &self.rows {
            let k = row.key.read(cx).value().trim().to_string();
            let v = row.value.read(cx).value().to_string();
            if !k.is_empty() {
                map.insert(k, v);
            }
        }
        if map.is_empty() {
            None
        } else {
            Some(map)
        }
    }
}

impl Render for EnvVarEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.rows.len();
        let chevron = if self.expanded {
            "chevron-up"
        } else {
            "chevron-down"
        };

        div()
            .flex()
            .flex_col()
            .rounded_md()
            .border_1()
            .border_color(rgb(BORDER_GRAY_800))
            .bg(rgb(BG_SECONDARY))
            .child(
                div()
                    .id("env-editor-toggle")
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.expanded = !this.expanded;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(format!("Environment Variables ({count})")),
                            ),
                    )
                    .child(icon(chevron, 14.0, rgb(TEXT_MUTED))),
            )
            .when(self.expanded, |el| {
                let entity_add = cx.entity().clone();
                el.child(
                    div()
                        .p_3()
                        .border_t_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(self.rows.iter().map(|row| {
                            let row_id = row.id;
                            let entity_del = cx.entity().clone();
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(150.0)).child(row.key.clone()))
                                .child(div().flex_1().child(row.value.clone()))
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("env-del-{row_id}")))
                                        .p_1p5()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(0xef444422)))
                                        .child(icon("trash-2", 14.0, rgb(ROSE_TEXT)))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            entity_del.update(cx, |this, cx| {
                                                this.remove_row(row_id, cx);
                                            });
                                        }),
                                )
                        }))
                        .child(
                            div().pt_1().child(
                                Button::new("env-add-btn", "Add Variable")
                                    .ghost()
                                    .on_click(move |_, cx| {
                                        entity_add.update(cx, |this, cx| this.add_row(cx));
                                    }),
                            ),
                        ),
                )
            })
    }
}
