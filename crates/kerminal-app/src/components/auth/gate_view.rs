// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal, AuthGateState, ToastKind};
use crate::theme::Theme;
use crate::ui::{alert_box, checkbox, form_field, AlertKind, Button, TextInput, TextInputAction};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    IntoElement, ParentElement, Render, Styled, Window,
};
use kerminal_core::database::encryption::master_password::SetupMasterPasswordRequest;

/// Non-dismissible startup authentication gate handling both first-time Master Password setup
/// and vault unlock.
pub struct MasterPasswordGate {
    device_name_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    confirm_input: Entity<TextInput>,
    auto_unlock: bool,
    submitting: bool,
    error_message: Option<String>,
}

impl MasterPasswordGate {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();

        let default_host = std::env::var("HOSTNAME")
            .or_else(|_| std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()))
            .unwrap_or_else(|_| "kerminal-desktop".to_string());

        let entity_pw = cx.entity().clone();
        let entity_confirm = cx.entity().clone();

        let device_name_input = cx.new(|cx| {
            let mut t = TextInput::new("Device Name", cx).with_left_icon("laptop");
            t.set_value(default_host, cx);
            t
        });
        let password_input = cx.new(|cx| {
            TextInput::new("Enter master password", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Submit(_)) {
                        entity_pw.update(cx, |this, cx| this.submit(cx));
                    }
                })
        });
        let confirm_input = cx.new(|cx| {
            TextInput::new("Confirm master password", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Submit(_)) {
                        entity_confirm.update(cx, |this, cx| this.submit(cx));
                    }
                })
        });

        Self {
            device_name_input,
            password_input,
            confirm_input,
            auto_unlock: true,
            submitting: false,
            error_message: None,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        let gate = app_store(cx).read(cx).auth_gate;
        let pw = self.password_input.read(cx).value().to_string();

        match gate {
            AuthGateState::NeedsSetup => {
                let device_name = self.device_name_input.read(cx).value().trim().to_string();
                let confirm = self.confirm_input.read(cx).value().to_string();
                if device_name.is_empty() {
                    self.error_message = Some("Device name is required".to_string());
                    cx.notify();
                    return;
                }
                if pw.len() < 8 {
                    self.error_message =
                        Some("Master password must be at least 8 characters".to_string());
                    cx.notify();
                    return;
                }
                if pw != confirm {
                    self.error_message = Some("Passwords do not match".to_string());
                    cx.notify();
                    return;
                }

                let req = SetupMasterPasswordRequest {
                    device_name,
                    password: pw,
                    confirm_password: confirm,
                    auto_unlock: self.auto_unlock,
                    use_keychain: self.auto_unlock,
                    auto_lock_timeout: Some(30),
                };

                self.submitting = true;
                self.error_message = None;
                cx.notify();

                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                tokio_rt.spawn_to_gpui(
                    cx,
                    async move {
                        app_state
                            .auth_service
                            .setup_master_password(req)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    |this, res, cx| {
                        this.submitting = false;
                        match res {
                            Ok(()) => {
                                this.error_message = None;
                                app_store(cx).update(cx, |s, cx| {
                                    s.set_auth_unlocked(cx);
                                    s.push_toast(
                                        ToastKind::Success,
                                        "Master password configured",
                                        cx,
                                    );
                                });
                                workspace_store(cx).update(cx, |w, cx| w.ensure_initial_tab(cx));
                            }
                            Err(err) => {
                                this.error_message = Some(err);
                                cx.notify();
                            }
                        }
                    },
                );
            }
            AuthGateState::Locked => {
                if pw.is_empty() {
                    self.error_message = Some("Password is required".to_string());
                    cx.notify();
                    return;
                }
                self.submitting = true;
                self.error_message = None;
                cx.notify();

                let (app_state, tokio_rt) = {
                    let s = app_store(cx).read(cx);
                    (s.app_state.clone(), s.tokio_rt.clone())
                };
                tokio_rt.spawn_to_gpui(
                    cx,
                    async move {
                        app_state
                            .auth_service
                            .verify_master_password(pw)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    |this, res, cx| {
                        this.submitting = false;
                        match res {
                            Ok(()) => {
                                this.error_message = None;
                                app_store(cx).update(cx, |s, cx| s.set_auth_unlocked(cx));
                                workspace_store(cx).update(cx, |w, cx| w.ensure_initial_tab(cx));
                            }
                            Err(err) => {
                                this.error_message = Some(format!("Invalid password: {err}"));
                                cx.notify();
                            }
                        }
                    },
                );
            }
            AuthGateState::Unlocked => {}
        }
    }
}

impl Focusable for MasterPasswordGate {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.password_input.read(cx).focus_handle(cx)
    }
}

impl Render for MasterPasswordGate {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let gate = app_store(cx).read(cx).auth_gate;
        let is_setup = gate == AuthGateState::NeedsSetup;
        let entity_submit = cx.entity().clone();
        let entity_toggle = cx.entity().clone();

        div()
            .size_full()
            .bg(c.bg_primary)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(460.0))
                    .p_6()
                    .rounded_xl()
                    .bg(c.bg_tertiary)
                    .border_1()
                    .border_color(c.border_strong)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .p_2()
                                    .rounded_lg()
                                    .bg(c.accent_bg)
                                    .child(img("images/logo_250.png").size(px(28.0))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(c.text_primary)
                                            .child(if is_setup {
                                                "Set Up Master Password"
                                            } else {
                                                "Unlock Kerminal Vault"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_muted)
                                            .child(if is_setup {
                                                "Encrypt your SSH profiles, keys & sync credentials"
                                            } else {
                                                "Enter your master password to unlock your vault"
                                            }),
                                    ),
                            ),
                    )
                    .when(is_setup, |el| {
                        el.child(form_field("Device Name", self.device_name_input.clone()))
                    })
                    .child(form_field("Master Password", self.password_input.clone()))
                    .when(is_setup, |el| {
                        el.child(form_field("Confirm Password", self.confirm_input.clone()))
                            .child(checkbox(
                                "gate-auto-unlock",
                                "Enable Auto-Unlock via system keychain",
                                self.auto_unlock,
                                move |_, cx| {
                                    entity_toggle.update(cx, |this, cx| {
                                        this.auto_unlock = !this.auto_unlock;
                                        cx.notify();
                                    });
                                },
                            ))
                    })
                    .when_some(self.error_message.clone(), |el, err| {
                        el.child(alert_box(AlertKind::Error, err))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt_1()
                            .when(!is_setup, |el| {
                                el.child(
                                    Button::new("gate-reset-btn", "Reset Vault")
                                        .ghost()
                                        .on_click(|_, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_modal(ActiveModal::ResetMasterPassword, cx);
                                            });
                                        }),
                                )
                            })
                            .when(is_setup, |el| el.child(div()))
                            .child(
                                Button::new(
                                    "gate-submit-btn",
                                    if is_setup {
                                        "Create Vault"
                                    } else {
                                        "Unlock"
                                    },
                                )
                                .primary()
                                .icon(if is_setup { "shield-check" } else { "lock-keyhole" })
                                .on_click(move |_, cx| {
                                    entity_submit.update(cx, |this, cx| this.submit(cx));
                                }),
                            ),
                    ),
            )
    }
}
