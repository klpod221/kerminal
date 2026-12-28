// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::security::Severity;
use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{icon, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, Context, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window,
};

/// Confirmation modal shown when Dangerous Command Guard intercepts a destructive command.
/// Cancel (Ctrl+C) is auto-focused so pressing Enter or Space safely aborts execution.
pub struct DangerousCommandModal {
    cancel_focus: FocusHandle,
}

impl DangerousCommandModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            cancel_focus: cx.focus_handle(),
        }
    }
}

impl Focusable for DangerousCommandModal {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.cancel_focus.clone()
    }
}

impl Render for DangerousCommandModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let store = app_store(cx);
        let pending = store.read(cx).pending_dangerous_command.clone();

        let Some(pending) = pending else {
            return div().into_any_element();
        };

        let (sev_bg, sev_border, sev_text) = match pending.pattern.severity {
            Severity::Critical => (0xef444424, 0xef444466, 0xf87171),
            Severity::High => (0xf9731624, 0xf9731666, 0xfb923c),
            Severity::Medium => (0xf59e0b24, 0xf59e0b66, 0xfbbf24),
        };

        let affected_count = pending.affected_terminals.len();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .rounded_lg()
                    .border_1()
                    .border_color(gpui::rgba(sev_border))
                    .bg(gpui::rgba(sev_bg))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon("shield-alert", 16.0, gpui::rgb(sev_text)))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c.text_primary)
                                            .child(pending.pattern.name),
                                    ),
                            )
                            .child(Badge::new(pending.pattern.severity.label())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_secondary)
                            .child(pending.pattern.description),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.text_muted)
                            .child("Command to execute"),
                    )
                    .child(
                        div()
                            .rounded_lg()
                            .border_1()
                            .border_color(c.border_subtle)
                            .bg(c.bg_primary)
                            .p_3()
                            .text_xs()
                            .text_color(gpui::rgb(sev_text))
                            .child(pending.command.clone()),
                    ),
            )
            .when(affected_count > 1, |el| {
                el.child(
                    div()
                        .rounded_lg()
                        .border_1()
                        .border_color(gpui::rgba(0xf59e0b44))
                        .bg(gpui::rgba(0xf59e0b14))
                        .p_2p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(gpui::rgb(0xfbbf24))
                        .child(icon("radio", 14.0, gpui::rgb(0xfbbf24)))
                        .child(format!(
                            "Broadcast active: this command affects {affected_count} terminals."
                        )),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_dim)
                    .child("Press Enter or Esc to safely cancel"),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(
                div()
                    .track_focus(&self.cancel_focus)
                    .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space" | "escape") {
                            app_store(cx).update(cx, |s, cx| s.cancel_dangerous_command(cx));
                            cx.stop_propagation();
                        }
                    }))
                    .child(Button::new("danger-cancel-btn", "Cancel (Ctrl+C)").on_click(
                        |_, cx| {
                            app_store(cx).update(cx, |s, cx| s.cancel_dangerous_command(cx));
                        },
                    )),
            )
            .child(
                Button::new("danger-exec-btn", "Execute Anyway")
                    .danger()
                    .on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.confirm_dangerous_command(cx));
                    }),
            );

        Modal::new("Dangerous Command Detected", px(540.0), px(620.0), body)
            .icon("triangle-alert")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.cancel_dangerous_command(cx));
            })
            .into_any_element()
    }
}
