// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use gpui::{div, rgb, rgba, App, IntoElement, ParentElement, Styled, Window};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Accent,
    Success,
    Danger,
    Neutral,
}

/// Reusable stateless `RenderOnce` badge pill matching `src/vue/components/ui/Badge.vue`.
#[derive(IntoElement)]
pub struct Badge {
    label: String,
    variant: BadgeVariant,
}

impl Badge {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Neutral,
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

    #[allow(dead_code)]
    pub fn danger(mut self) -> Self {
        self.variant = BadgeVariant::Danger;
        self
    }
}

impl gpui::RenderOnce for Badge {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (bg, border, text_color) = match self.variant {
            BadgeVariant::Accent => (rgba(BLUE_500_20), rgba(BLUE_500_40), rgb(BLUE_400)),
            BadgeVariant::Success => (rgba(0x10b98126), rgba(0x10b9814d), rgb(0x34d399)),
            BadgeVariant::Danger => (rgba(0xef444426), rgba(0xef44444d), rgb(0xfca5a5)),
            BadgeVariant::Neutral => (rgba(ZINC_800_70), rgba(ZINC_700_60), rgb(TEXT_SECONDARY)),
        };

        div()
            .px_2p5()
            .py_0p5()
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_xs()
            .text_color(text_color)
            .child(self.label)
    }
}
