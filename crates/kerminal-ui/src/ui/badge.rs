// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::Theme;
use crate::ui::size::ControlSize;
use gpui::{div, px, App, IntoElement, ParentElement, Styled, Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Accent,
    Success,
    Danger,
    Neutral,
}

/// Reusable stateless `RenderOnce` badge pill.
#[derive(IntoElement)]
pub struct Badge {
    label: String,
    variant: BadgeVariant,
    size: ControlSize,
}

impl Badge {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Neutral,
            size: ControlSize::Sm,
        }
    }

    pub fn accent(mut self) -> Self {
        self.variant = BadgeVariant::Accent;
        self
    }

    pub fn success(mut self) -> Self {
        self.variant = BadgeVariant::Success;
        self
    }

    pub fn danger(mut self) -> Self {
        self.variant = BadgeVariant::Danger;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn xs(mut self) -> Self {
        self.size = ControlSize::Xs;
        self
    }

    pub fn sm(mut self) -> Self {
        self.size = ControlSize::Sm;
        self
    }

    pub fn md(mut self) -> Self {
        self.size = ControlSize::Md;
        self
    }

    pub fn lg(mut self) -> Self {
        self.size = ControlSize::Lg;
        self
    }

    pub fn xl(mut self) -> Self {
        self.size = ControlSize::Xl;
        self
    }
}

impl gpui::RenderOnce for Badge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = &theme.colors;
        let (bg, border, text_color) = match self.variant {
            BadgeVariant::Accent => (c.accent_bg, c.accent_border, c.accent),
            BadgeVariant::Success => (
                gpui::rgba(0x10b98126),
                gpui::rgba(0x10b9814d),
                gpui::rgb(if theme.is_light { 0x059669 } else { 0x34d399 }),
            ),
            BadgeVariant::Danger => (c.btn_danger_bg, c.btn_danger_border, c.btn_danger_text),
            BadgeVariant::Neutral => (c.btn_secondary_bg, c.border_strong, c.text_secondary),
        };

        let (px_val, py_val, font_val) = match self.size {
            ControlSize::Xs => (6.0, 1.0, 10.0),
            ControlSize::Sm => (8.0, 1.5, 11.0),
            ControlSize::Md => (10.0, 2.0, 12.0),
            ControlSize::Lg => (12.0, 3.0, 13.0),
            ControlSize::Xl => (14.0, 4.0, 14.0),
        };

        div()
            .px(px(px_val))
            .py(px(py_val))
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(font_val))
            .line_height(px(font_val))
            .text_color(text_color)
            .child(self.label)
    }
}
