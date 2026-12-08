// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::ui::{alert_box, form_field, AlertKind, Button, Modal, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};

/// Change Master Password modal.
pub struct MasterPasswordChangeModal {
    old_pw: Entity<TextInput>,
    new_pw: Entity<TextInput>,
    confirm_pw: Entity<TextInput>,
    error_message: Option<String>,
}

impl MasterPasswordChangeModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let old_pw = cx.new(|cx| {
            TextInput::new("Current password", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
                .with_on_event(|action, _, cx| {
                    if matches!(action, TextInputAction::Escape) {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }
                })
        });
        let new_pw = cx.new(|cx| {
            TextInput::new("New password (min 8 chars)", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
        });
        let confirm_pw = cx.new(|cx| {
            TextInput::new("Confirm new password", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
        });

        Self {
            old_pw,
            new_pw,
            confirm_pw,
            error_message: None,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let old = self.old_pw.read(cx).value().to_string();
        let new = self.new_pw.read(cx).value().to_string();
        let confirm = self.confirm_pw.read(cx).value().to_string();

        if new != confirm {
            self.error_message = Some("New passwords do not match".to_string());
            cx.notify();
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
                    .change_master_password(old, new)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Master password updated", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    this.error_message = Some(err);
                    cx.notify();
                }
            },
        );
    }
}

impl Focusable for MasterPasswordChangeModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.old_pw.read(cx).focus_handle(cx)
    }
}

impl Render for MasterPasswordChangeModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity_save = cx.entity().clone();
        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Current Password", self.old_pw.clone()))
            .child(form_field("New Password", self.new_pw.clone()))
            .child(form_field("Confirm New Password", self.confirm_pw.clone()))
            .when_some(self.error_message.clone(), |el, err| {
                el.child(alert_box(AlertKind::Error, err))
            });

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("mpc-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("mpc-save", "Update Password")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        entity_save.update(cx, |this, cx| this.submit(cx));
                    }),
            );

        Modal::new("Change Master Password", px(460.0), px(480.0), body)
            .icon("lock-keyhole")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
