// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::context_menu::{context_menu_store, ContextMenuItem};
use crate::ui::icon::icon;
use crate::ui::size::ControlSize;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, Styled,
    Window,
};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

impl SelectOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

pub fn select_field(
    id: impl Into<SharedString>,
    options: Vec<SelectOption>,
    selected_value: Option<String>,
    placeholder: impl Into<String>,
    left_icon: Option<&'static str>,
    compact: bool,
    on_select: impl Fn(String, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let size = if compact {
        ControlSize::Sm
    } else {
        ControlSize::Md
    };
    select_field_sized(
        id,
        options,
        selected_value,
        placeholder,
        left_icon,
        size,
        on_select,
    )
}

pub fn select_field_sized(
    id: impl Into<SharedString>,
    options: Vec<SelectOption>,
    selected_value: Option<String>,
    placeholder: impl Into<String>,
    left_icon: Option<&'static str>,
    size: ControlSize,
    on_select: impl Fn(String, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let selected_label = selected_value
        .as_deref()
        .and_then(|v| options.iter().find(|o| o.value == v))
        .map(|o| o.label.clone());
    let has_value = selected_label.is_some();
    let display_text = selected_label.unwrap_or_else(|| placeholder.into());
    let icon_size = size.icon_size_px();
    let on_select = Arc::new(on_select);

    div()
        .id(id.into())
        .w_full()
        .h(px(size.height_px()))
        .px(px(size.padding_x_px()))
        .rounded(px(size.radius_px()))
        .text_size(px(size.font_size_px()))
        .line_height(px(size.font_size_px()))
        .bg(rgb(BG_INPUT))
        .border_1()
        .border_color(rgb(BORDER_INPUT))
        .hover(|s| s.border_color(rgb(BORDER_INPUT_HOVER)))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(size.gap_px()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(size.gap_px()))
                .when_some(left_icon, |el, name| {
                    el.child(icon(name, icon_size, rgb(TEXT_MUTED)))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pt(px(2.0))
                        .truncate()
                        .text_color(if has_value {
                            rgb(TEXT_PRIMARY)
                        } else {
                            rgb(TEXT_MUTED)
                        })
                        .child(display_text),
                ),
        )
        .child(icon("chevron-down", 13.0, rgb(TEXT_MUTED)))
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            let pos = event.position;
            let items: Vec<ContextMenuItem> = options
                .iter()
                .enumerate()
                .map(|(i, opt)| {
                    let is_sel = selected_value.as_deref() == Some(opt.value.as_str());
                    let val = opt.value.clone();
                    let cb = on_select.clone();
                    let mut item = ContextMenuItem::new(
                        format!("sel-opt-{i}-{}", opt.value),
                        opt.label.clone(),
                        move |window, cx| {
                            cb(val.clone(), window, cx);
                        },
                    );
                    if is_sel {
                        item = item.icon("check");
                    }
                    item
                })
                .collect();
            context_menu_store(cx).update(cx, |m, cx| m.show(pos, items, cx));
            cx.stop_propagation();
        })
}
