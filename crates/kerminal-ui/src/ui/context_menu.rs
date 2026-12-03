// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, App, Entity, Global, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Styled, Window,
};
use std::sync::Arc;

type ContextMenuCallback = Arc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(Clone)]
pub struct ContextMenuItem {
    pub id: String,
    pub label: String,
    pub icon_name: Option<&'static str>,
    pub shortcut: Option<String>,
    pub danger: bool,
    pub divider_before: bool,
    pub on_click: ContextMenuCallback,
}

impl ContextMenuItem {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon_name: None,
            shortcut: None,
            danger: false,
            divider_before: false,
            on_click: Arc::new(on_click),
        }
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon_name = Some(name);
        self
    }

    #[allow(dead_code)]
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    #[allow(dead_code)]
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn divider_before(mut self) -> Self {
        self.divider_before = true;
        self
    }
}

#[derive(Clone)]
pub struct ContextMenuState {
    pub position: Point<Pixels>,
    pub items: Vec<ContextMenuItem>,
}

/// Global lightweight state for the active floating context menu.
#[derive(Default)]
pub struct ContextMenuStore {
    pub active: Option<ContextMenuState>,
}

impl ContextMenuStore {
    pub fn show(
        &mut self,
        position: Point<Pixels>,
        items: Vec<ContextMenuItem>,
        cx: &mut gpui::Context<Self>,
    ) {
        self.active = Some(ContextMenuState { position, items });
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut gpui::Context<Self>) {
        if self.active.is_some() {
            self.active = None;
            cx.notify();
        }
    }
}

pub struct ContextMenuStoreHandle(pub Entity<ContextMenuStore>);
impl Global for ContextMenuStoreHandle {}

pub fn context_menu_store(cx: &App) -> Entity<ContextMenuStore> {
    cx.global::<ContextMenuStoreHandle>().0.clone()
}

pub fn render_context_menu_overlay(window: &Window, cx: &App) -> Option<impl IntoElement> {
    let store = context_menu_store(cx);
    let state = store.read(cx).active.clone()?;
    let viewport = window.viewport_size();
    let menu_w = px(210.0);
    let est_h = px((state.items.len() as f32) * 30.0 + 16.0);

    let left = state
        .position
        .x
        .min((viewport.width - menu_w - px(8.0)).max(px(8.0)));
    let top = state
        .position
        .y
        .min((viewport.height - est_h - px(8.0)).max(px(8.0)));

    let store_bg = store.clone();
    Some(
        div()
            .id("context-menu-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                store_bg.update(cx, |m, cx| m.close(cx));
            })
            .on_mouse_down(MouseButton::Right, {
                let s = store.clone();
                move |_, _, cx| {
                    s.update(cx, |m, cx| m.close(cx));
                }
            })
            .child(
                div()
                    .id("context-menu-panel")
                    .absolute()
                    .left(left)
                    .top(top)
                    .w(menu_w)
                    .py_1()
                    .bg(rgb(BG_TERTIARY))
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_700))
                    .rounded_md()
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(state.items.into_iter().map(|item| {
                        let store_item = store.clone();
                        let on_click = item.on_click.clone();
                        let text_col = if item.danger {
                            rgb(ROSE_TEXT)
                        } else {
                            rgb(TEXT_SECONDARY)
                        };
                        let icon_col = if item.danger {
                            rgb(ROSE_TEXT)
                        } else {
                            rgb(TEXT_MUTED)
                        };

                        div()
                            .flex()
                            .flex_col()
                            .when(item.divider_before, |el| {
                                el.child(div().h(px(1.0)).my_1().bg(rgb(BORDER_GRAY_800)))
                            })
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!("ctx-{}", item.id)))
                                    .mx_1()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(if item.danger {
                                            rgba(0xef444422)
                                        } else {
                                            rgb(SURFACE_HOVER)
                                        })
                                    })
                                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                        store_item.update(cx, |m, cx| m.close(cx));
                                        on_click(window, cx);
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .min_w_0()
                                            .when_some(item.icon_name, |el, name| {
                                                el.child(icon(name, 13.0, icon_col))
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(text_col)
                                                    .truncate()
                                                    .child(item.label),
                                            ),
                                    )
                                    .when_some(item.shortcut, |el, sc| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_DIM))
                                                .child(sc),
                                        )
                                    }),
                            )
                    })),
            ),
    )
}
