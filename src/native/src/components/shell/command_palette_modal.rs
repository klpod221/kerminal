// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::shortcuts::{fuzzy_score, ShortcutAction};
use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{Badge, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, rgb, rgba, App, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};

pub struct CommandPaletteModal {
    input: Entity<TextInput>,
    selected: usize,
}

impl CommandPaletteModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        let self_weak = cx.entity().downgrade();

        let input = cx.new(|cx| {
            TextInput::new("Type a command or shortcut...", cx)
                .with_left_icon("search")
                .with_on_event(
                move |action, _, app| match action {
                    TextInputAction::Changed => {
                        let _ = self_weak.update(app, |modal, cx| {
                            modal.selected = 0;
                            cx.notify();
                        });
                    }
                    TextInputAction::ArrowUp => {
                        let _ = self_weak.update(app, |modal, cx| {
                            modal.selected = modal.selected.saturating_sub(1);
                            cx.notify();
                        });
                    }
                    TextInputAction::ArrowDown => {
                        let _ = self_weak.update(app, |modal, cx| {
                            let q = modal.input.read(cx).value().to_string();
                            let count = Self::filtered_actions(&q, cx).len();
                            if count > 0 {
                                modal.selected = (modal.selected + 1).min(count - 1);
                            }
                            cx.notify();
                        });
                    }
                    TextInputAction::Submit(q) => {
                        let _ = self_weak.update(app, |modal, cx| {
                            let items = Self::filtered_actions(&q, cx);
                            if let Some((act, ..)) = items.get(modal.selected) {
                                let act = *act;
                                store.update(cx, |s, cx| s.execute_shortcut(act, cx));
                            }
                        });
                    }
                    TextInputAction::Escape => {
                        store.update(app, |s, cx| s.close_modal(cx));
                    }
                },
            )
        });

        Self { input, selected: 0 }
    }

    fn filtered_actions(
        query: &str,
        cx: &App,
    ) -> Vec<(ShortcutAction, &'static str, &'static str, String)> {
        let store = app_store(cx).read(cx);
        let mut matches: Vec<(i32, ShortcutAction, &'static str, &'static str, String)> = store
            .shortcuts
            .shortcuts()
            .iter()
            .filter_map(|sc| {
                let label_score = fuzzy_score(query, sc.label);
                let cat_score = fuzzy_score(query, sc.category.as_str()).map(|s| s - 50);
                let best = match (label_score, cat_score) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                }?;
                Some((
                    best,
                    sc.id,
                    sc.label,
                    sc.category.as_str(),
                    sc.active_binding().format(),
                ))
            })
            .collect();

        if !query.trim().is_empty() {
            matches.sort_by(|a, b| b.0.cmp(&a.0));
        }

        matches
            .into_iter()
            .map(|(_, id, label, cat, binding)| (id, label, cat, binding))
            .collect()
    }
}

impl Focusable for CommandPaletteModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for CommandPaletteModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let query = self.input.read(cx).value().to_string();
        let items = Self::filtered_actions(&query, cx);
        let selected_idx = if items.is_empty() {
            0
        } else {
            self.selected.min(items.len() - 1)
        };

        let rows: Vec<_> = items
            .into_iter()
            .enumerate()
            .map(|(idx, (action, label, category, binding))| {
                let is_selected = idx == selected_idx;
                let store_click = store.clone();
                div()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(if is_selected {
                        rgb(SURFACE_HOVER)
                    } else {
                        rgb(BG_SECONDARY)
                    })
                    .border_1()
                    .border_color(if is_selected {
                        rgba(BORDER_ACCENT_ACTIVE_RGBA)
                    } else {
                        rgba(ZINC_700_40)
                    })
                    .hover(|s| s.bg(rgb(SURFACE_HOVER)).border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        store_click.update(cx, |s, cx| s.execute_shortcut(action, cx));
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Badge::new(category))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(label),
                            ),
                    )
                    .child(Badge::new(binding).accent())
            })
            .collect();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.input.clone())
            .child(
                div()
                    .id("palette-scroll")
                    .max_h(px(360.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows),
            );

        Modal::new("Command Palette", px(560.0), px(500.0), body)
            .icon("search")
            .on_close(move |_, cx| {
                store.update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
