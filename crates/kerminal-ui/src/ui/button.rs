// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::{
    div, linear_color_stop, linear_gradient, rgb, rgba, App, FontWeight, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Styled, Window,
};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

/// Reusable stateless `RenderOnce` button matching `src/vue/components/ui/Button.vue`.
#[derive(IntoElement)]
pub struct Button {
    id: gpui::ElementId,
    label: Option<String>,
    icon_name: Option<&'static str>,
    variant: ButtonVariant,
    active: bool,
    on_click: Option<Arc<dyn Fn(&mut Window, &mut App) + 'static>>,
}

impl Button {
    pub fn new(id: impl Into<gpui::ElementId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: Some(label.into()),
            icon_name: None,
            variant: ButtonVariant::Secondary,
            active: false,
            on_click: None,
        }
    }

    pub fn icon_only(id: impl Into<gpui::ElementId>, icon_name: &'static str) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon_name: Some(icon_name),
            variant: ButtonVariant::Ghost,
            active: false,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.variant = ButtonVariant::Primary;
        self
    }

    pub fn icon(mut self, icon_name: &'static str) -> Self {
        self.icon_name = Some(icon_name);
        self
    }

    pub fn danger(mut self) -> Self {
        self.variant = ButtonVariant::Danger;
        self
    }

    pub fn ghost(mut self) -> Self {
        self.variant = ButtonVariant::Ghost;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Arc::new(handler));
        self
    }
}

impl gpui::RenderOnce for Button {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let is_icon_only = self.icon_name.is_some() && self.label.is_none();

        let text_color = match self.variant {
            ButtonVariant::Primary | ButtonVariant::Danger => rgb(TEXT_PRIMARY),
            ButtonVariant::Secondary => {
                if self.active {
                    rgb(ACCENT_BLUE)
                } else {
                    rgb(TEXT_PRIMARY)
                }
            }
            ButtonVariant::Ghost => {
                if self.active {
                    rgb(TEXT_PRIMARY)
                } else {
                    rgb(TEXT_MUTED)
                }
            }
        };

        let mut el = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .gap_1p5()
            .rounded_lg()
            .cursor_pointer()
            .text_xs()
            .font_weight(if self.active || self.variant == ButtonVariant::Primary {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(text_color);

        el = match self.variant {
            ButtonVariant::Primary => el
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(rgb(GRADIENT_CYAN), 0.0),
                    linear_color_stop(rgb(GRADIENT_PURPLE), 1.0),
                ))
                .hover(|s| {
                    s.bg(linear_gradient(
                        90.0,
                        linear_color_stop(rgb(GRADIENT_CYAN_HOVER), 0.0),
                        linear_color_stop(rgb(GRADIENT_PURPLE_HOVER), 1.0),
                    ))
                }),
            ButtonVariant::Secondary => {
                if self.active {
                    el.bg(rgb(BORDER_GRAY_800))
                        .hover(|s| s.bg(rgb(BORDER_GRAY_700)))
                } else {
                    el.bg(rgb(BTN_SECONDARY))
                        .hover(|s| s.bg(rgb(BTN_SECONDARY_HOVER)))
                }
            }
            ButtonVariant::Danger => el
                .bg(rgb(BTN_DANGER))
                .hover(|s| s.bg(rgb(BTN_DANGER_HOVER))),
            ButtonVariant::Ghost => {
                if self.active {
                    el.bg(rgb(BORDER_GRAY_800))
                        .hover(|s| s.bg(rgba(GHOST_HOVER)).text_color(rgb(TEXT_PRIMARY)))
                } else {
                    el.bg(rgba(0x00000000))
                        .hover(|s| s.bg(rgba(GHOST_HOVER)).text_color(rgb(TEXT_PRIMARY)))
                }
            }
        };

        el = if is_icon_only {
            el.px_2().py_1p5()
        } else {
            el.px_3().py_1p5()
        };

        if let Some(name) = self.icon_name {
            el = el.child(icon(name, 15.0, text_color));
        }

        if let Some(lbl) = self.label {
            el = el.child(lbl);
        }

        if let Some(cb) = self.on_click {
            el = el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cb(window, cx);
            });
        }
        el
    }
}
