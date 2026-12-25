// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::Theme;
use crate::ui::icon::icon;
use crate::ui::size::ControlSize;
use gpui::{
    div, px, App, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled,
    Window,
};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

/// Reusable stateless `RenderOnce` button.
#[derive(IntoElement)]
pub struct Button {
    id: gpui::ElementId,
    label: Option<String>,
    icon_name: Option<&'static str>,
    variant: ButtonVariant,
    size: ControlSize,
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
            size: ControlSize::Md,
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
            size: ControlSize::Sm,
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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = &theme.colors;
        let is_icon_only = self.icon_name.is_some() && self.label.is_none();

        let text_color = match self.variant {
            ButtonVariant::Primary => c.btn_primary_text,
            ButtonVariant::Danger => c.btn_danger_text,
            ButtonVariant::Secondary => {
                if self.active {
                    c.accent
                } else {
                    c.text_primary
                }
            }
            ButtonVariant::Ghost => {
                if self.active {
                    c.text_primary
                } else {
                    c.text_muted
                }
            }
        };

        let mut el = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .h(px(self.size.height_px()))
            .gap(px(self.size.gap_px()))
            .rounded(px(self.size.radius_px()))
            .cursor_pointer()
            .text_size(px(self.size.font_size_px()))
            .line_height(px(self.size.font_size_px()))
            .font_weight(if self.active || self.variant == ButtonVariant::Primary {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(text_color);

        el = match self.variant {
            ButtonVariant::Primary => el
                .bg(c.btn_primary_bg)
                .border_1()
                .border_color(c.btn_primary_border)
                .hover(|s| {
                    s.bg(c.btn_primary_hover_bg)
                        .border_color(c.btn_primary_hover_border)
                        .text_color(gpui::rgb(0xffffff))
                }),
            ButtonVariant::Secondary => {
                if self.active {
                    el.bg(c.accent_bg)
                        .border_1()
                        .border_color(c.accent_border)
                        .hover(|s| s.bg(c.btn_primary_bg))
                } else {
                    el.bg(c.btn_secondary_bg)
                        .border_1()
                        .border_color(c.btn_secondary_border)
                        .hover(|s| {
                            s.bg(c.btn_secondary_hover_bg)
                                .border_color(c.btn_secondary_hover_border)
                        })
                }
            }
            ButtonVariant::Danger => el
                .bg(c.btn_danger_bg)
                .border_1()
                .border_color(c.btn_danger_border)
                .hover(|s| {
                    s.bg(c.btn_danger_hover_bg)
                        .border_color(c.btn_danger_hover_border)
                        .text_color(gpui::rgb(0xffffff))
                }),
            ButtonVariant::Ghost => {
                if self.active {
                    el.bg(c.border_subtle)
                        .hover(|s| s.bg(c.ghost_hover).text_color(c.text_primary))
                } else {
                    el.bg(gpui::rgba(0x00000000))
                        .hover(|s| s.bg(c.ghost_hover).text_color(c.text_primary))
                }
            }
        };

        el = if is_icon_only {
            el.w(px(self.size.height_px()))
        } else {
            el.px(px(self.size.padding_x_px()))
        };

        if let Some(name) = self.icon_name {
            el = el.child(icon(name, self.size.icon_size_px(), text_color));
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
