// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared form & list UI primitives eliminating per-modal boilerplate.

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, App, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Styled, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Error,
    Warning,
    Info,
}

pub fn field_label(text: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_SECONDARY))
        .child(text)
}

pub fn form_field(label: &'static str, input: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(field_label(label))
        .child(input)
}

pub fn chip(
    id: impl Into<SharedString>,
    text: impl Into<String>,
    selected: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .px_2p5()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .bg(if selected {
            rgba(BLUE_500_20)
        } else {
            rgb(BG_SECONDARY)
        })
        .border_1()
        .border_color(if selected {
            rgba(BORDER_ACCENT_ACTIVE_RGBA)
        } else {
            rgba(ZINC_700_60)
        })
        .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
        .text_xs()
        .text_color(if selected {
            rgb(TEXT_PRIMARY)
        } else {
            rgb(TEXT_MUTED)
        })
        .child(text.into())
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_click(window, cx);
            cx.stop_propagation();
        })
}

pub fn checkbox(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    checked: bool,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_toggle(window, cx);
            cx.stop_propagation();
        })
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded_sm()
                .border_1()
                .border_color(if checked {
                    rgba(BORDER_ACCENT_ACTIVE_RGBA)
                } else {
                    rgba(ZINC_700_60)
                })
                .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                .bg(if checked {
                    rgba(BLUE_500_20)
                } else {
                    rgb(BG_SECONDARY)
                })
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |el| el.child(icon("check", 11.0, rgb(ACCENT_BLUE)))),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(TEXT_SECONDARY))
                .child(label.into()),
        )
}

/// Pill-style on/off toggle switch.
pub fn toggle_switch(
    id: impl Into<SharedString>,
    checked: bool,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex_shrink_0()
        .w(px(36.0))
        .h(px(20.0))
        .p(px(2.0))
        .rounded_full()
        .cursor_pointer()
        .flex()
        .items_center()
        .bg(if checked {
            rgb(ACCENT_BLUE)
        } else {
            rgb(BORDER_GRAY_700)
        })
        .when(checked, |el| el.justify_end())
        .when(!checked, |el| el.justify_start())
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded_full()
                .bg(gpui::rgb(0xffffff)),
        )
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_toggle(window, cx);
            cx.stop_propagation();
        })
}

pub fn alert_box(kind: AlertKind, text: impl Into<String>) -> impl IntoElement {
    let (bg, border, icon_name, icon_col, text_col) = match kind {
        AlertKind::Error => (
            rgba(DANGER_BG),
            rgba(DANGER_BORDER),
            "triangle-alert",
            rgb(DANGER_ICON),
            rgb(DANGER_TEXT),
        ),
        AlertKind::Warning => (
            rgba(AMBER_BG),
            rgba(AMBER_BORDER),
            "triangle-alert",
            rgb(AMBER_TEXT),
            rgb(AMBER_TEXT),
        ),
        AlertKind::Info => (
            rgba(BLUE_500_20),
            rgba(BLUE_500_40),
            "info",
            rgb(BLUE_400),
            rgb(TEXT_SECONDARY),
        ),
    };

    div()
        .p_3()
        .rounded_lg()
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_start()
        .gap_2p5()
        .child(icon(icon_name, 15.0, icon_col))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(text_col)
                .child(text.into()),
        )
}

pub fn empty_state(
    icon_name: &'static str,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    action: Option<AnyElement>,
) -> impl IntoElement {
    div()
        .p_8()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2p5()
        .child(
            div()
                .p_3()
                .rounded_full()
                .bg(rgb(BG_TERTIARY))
                .child(icon(icon_name, 24.0, rgb(TEXT_MUTED))),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT_PRIMARY))
                .child(title.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(TEXT_MUTED))
                .child(subtitle.into()),
        )
        .when_some(action, |el, btn| el.child(div().pt_1().child(btn)))
}

pub fn confirm_delete_button(
    id: impl Into<SharedString>,
    confirming: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .px_1p5()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .when(confirming, |el| el.bg(rgba(DANGER_BG_STRONG)))
        .hover(|s| s.bg(rgba(DANGER_BG_HOVER)))
        .child(if confirming {
            div()
                .text_xs()
                .text_color(rgb(ROSE_TEXT))
                .child("Confirm?")
                .into_any_element()
        } else {
            icon("trash-2", 13.0, rgb(ROSE_TEXT)).into_any_element()
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_click(window, cx);
            cx.stop_propagation();
        })
}
