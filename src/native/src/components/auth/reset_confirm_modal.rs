// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, AuthGateState, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Button, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Styled, Window,
};

/// Confirmation modal requiring the user to type `RESET` before wiping encrypted credentials.
pub struct ResetConfirmModal {
    confirm_input: Entity<TextInput>,
}

impl ResetConfirmModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let entity = cx.entity().clone();
        let confirm_input = cx.new(|cx| {
            TextInput::new("Type RESET to confirm", cx).with_on_event(move |action, _, cx| {
                match action {
                    TextInputAction::Changed => {
                        entity.update(cx, |_, cx| cx.notify());
                    }
                    TextInputAction::Escape => {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }
                    _ => {}
                }
            })
        });
        Self { confirm_input }
    }

    fn execute_reset(&mut self, cx: &mut Context<Self>) {
        if self.confirm_input.read(cx).value().trim() != "RESET" {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Please type RESET to confirm", cx);
            });
            return;
        }
        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt
                .block_on(s.app_state.auth_service.reset_master_password())
        };
        match res {
            Ok(()) => {
                app_store(cx).update(cx, |s, cx| {
                    s.auth_gate = AuthGateState::NeedsSetup;
                    s.close_modal(cx);
                    s.push_toast(ToastKind::Info, "Vault reset complete", cx);
                });
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Reset failed: {err}"), cx);
                });
            }
        }
    }
}

impl Focusable for ResetConfirmModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.confirm_input.read(cx).focus_handle(cx)
    }
}

impl Render for ResetConfirmModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity_reset = cx.entity().clone();
        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgba(0xef444418))
                    .border_1()
                    .border_color(rgba(0xef444455))
                    .flex()
                    .items_start()
                    .gap_2p5()
                    .child(icon("triangle-alert", 16.0, rgb(0xf87171)))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(rgb(0xfca5a5))
                            .child("Resetting your master password permanently erases encrypted SSH passwords, private keys, and sync credentials. This action cannot be undone."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Type RESET to confirm"),
                    )
                    .child(self.confirm_input.clone()),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("reset-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("reset-confirm", "Reset Vault")
                    .danger()
                    .icon("trash-2")
                    .on_click(move |_, cx| {
                        entity_reset.update(cx, |this, cx| this.execute_reset(cx));
                    }),
            );

        Modal::new("Reset Master Password", px(460.0), px(420.0), body)
            .icon("triangle-alert")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
