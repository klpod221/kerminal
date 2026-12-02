// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, App, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, Window,
};
use std::sync::Arc;

pub const PRESET_COLORS: &[&str] = &[
    "#3b82f6", // Blue
    "#06b6d4", // Cyan
    "#10b981", // Emerald
    "#8b5cf6", // Violet
    "#ec4899", // Pink
    "#f59e0b", // Amber
    "#ef4444", // Red
    "#6366f1", // Indigo
    "#14b8a6", // Teal
    "#f97316", // Orange
];

pub fn parse_hex_color(hex: &str) -> Option<u32> {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6 {
        u32::from_str_radix(trimmed, 16).ok()
    } else {
        None
    }
}

type ColorSelectCallback = Arc<dyn Fn(String, &mut Window, &mut App) + 'static>;

/// Reusable preset swatch color picker matching `src/vue/components/ui/ColorPicker.vue`.
#[derive(IntoElement)]
pub struct ColorPicker {
    selected: String,
    on_select: ColorSelectCallback,
}

impl ColorPicker {
    pub fn new(
        selected: impl Into<String>,
        on_select: impl Fn(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            selected: selected.into(),
            on_select: Arc::new(on_select),
        }
    }
}

impl gpui::RenderOnce for ColorPicker {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(PRESET_COLORS.iter().enumerate().map(|(idx, &hex)| {
                let is_selected = self.selected.eq_ignore_ascii_case(hex);
                let color_val = parse_hex_color(hex).unwrap_or(ACCENT_BLUE);
                let cb = self.on_select.clone();
                let hex_owned = hex.to_string();

                div()
                    .id(gpui::SharedString::from(format!("color-swatch-{idx}")))
                    .w(px(26.0))
                    .h(px(26.0))
                    .rounded_full()
                    .bg(rgb(color_val))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .border_2()
                    .border_color(if is_selected {
                        rgb(TEXT_PRIMARY)
                    } else {
                        rgb(BORDER_GRAY_800)
                    })
                    .hover(|s| s.border_color(rgb(TEXT_SECONDARY)))
                    .when(is_selected, |el| {
                        el.child(icon("check", 13.0, rgb(TEXT_PRIMARY)))
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cb(hex_owned.clone(), window, cx);
                        cx.stop_propagation();
                    })
            }))
    }
}
