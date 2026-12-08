// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, AuthGateState, ToastKind};
use crate::ui::{alert_box, form_field, AlertKind, Button, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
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
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                app_state
                    .auth_service
                    .reset_master_password()
                    .await
                    .map_err(|e| e.to_string())
            },
            |_this, res, cx| match res {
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
            },
        );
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
            .child(alert_box(
                AlertKind::Error,
                "Resetting your master password permanently erases encrypted SSH passwords, private keys, and sync credentials. This action cannot be undone.",
            ))
            .child(form_field("Type RESET to confirm", self.confirm_input.clone()));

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
