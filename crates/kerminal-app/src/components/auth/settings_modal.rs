// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    chip, form_field, icon, select_field, Badge, Button, SelectOption, TextInput, TextInputAction,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, rgb, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window,
};

const TIMEOUT_OPTIONS: &[(Option<u32>, &str)] = &[
    (None, "Never"),
    (Some(5), "5 min"),
    (Some(15), "15 min"),
    (Some(30), "30 min"),
    (Some(60), "60 min"),
];

/// Security & Master Password settings modal.
pub struct MasterPasswordSettingsModal {
    initial_auto_unlock: bool,
    auto_unlock: bool,
    auto_lock_timeout: Option<u32>,
    keychain_available: bool,
    confirm_password_input: Entity<TextInput>,
}

impl MasterPasswordSettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let entity_pw = cx.entity().clone();
        let confirm_password_input = cx.new(|cx| {
            TextInput::new("Enter master password to save in keychain", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Submit(_)) {
                        entity_pw.update(cx, |this, cx| this.save(cx));
                    }
                })
        });

        let (app_state, tokio_rt) = {
            let store = app_store(cx).read(cx);
            (store.app_state.clone(), store.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let cfg = app_state.auth_service.get_master_password_config().await.ok();
                let status = app_state.auth_service.get_master_password_status().await.ok();
                (cfg, status)
            },
            |this, (cfg, status), cx| {
                let auto_unlock = cfg
                    .as_ref()
                    .and_then(|v| v.get("autoUnlock").and_then(|x| x.as_bool()))
                    .unwrap_or(false);
                let auto_lock_timeout = cfg
                    .as_ref()
                    .and_then(|v| v.get("sessionTimeoutMinutes").and_then(|x| x.as_u64()))
                    .map(|n| n as u32);
                let keychain_available = status
                    .as_ref()
                    .and_then(|v| v.get("keychainAvailable").and_then(|x| x.as_bool()))
                    .unwrap_or(false);
                this.initial_auto_unlock = auto_unlock;
                this.auto_unlock = auto_unlock;
                this.auto_lock_timeout = auto_lock_timeout;
                this.keychain_available = keychain_available;
                cx.notify();
            },
        );

        Self {
            initial_auto_unlock: false,
            auto_unlock: false,
            auto_lock_timeout: None,
            keychain_available: false,
            confirm_password_input,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let password = if !self.initial_auto_unlock && self.auto_unlock {
            let pw = self.confirm_password_input.read(cx).value().to_string();
            if pw.is_empty() {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(
                        ToastKind::Error,
                        "Enter your master password to enable Auto-Unlock",
                        cx,
                    );
                });
                return;
            }
            Some(pw)
        } else {
            None
        };

        let auto_unlock = self.auto_unlock;
        let auto_lock_timeout = self.auto_lock_timeout;
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                app_state
                    .auth_service
                    .update_master_password_config_with_keychain(
                        auto_unlock,
                        auto_lock_timeout,
                        password,
                    )
                    .await
                    .map_err(|e| e.to_string())
            },
            |_this, res, cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Security settings saved", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Failed to save: {err}"), cx);
                    });
                }
            },
        );
    }
}

impl Render for MasterPasswordSettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity_toggle = cx.entity().clone();
        let entity_save = cx.entity().clone();
        let needs_pw_confirm = !self.initial_auto_unlock && self.auto_unlock;

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(BG_SECONDARY))
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Auto-Unlock via Keychain"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child(if self.keychain_available {
                                                "Automatically unlock vault on app startup"
                                            } else {
                                                "System keychain not detected (requires org.freedesktop.secrets)"
                                            }),
                                    ),
                            )
                            .child(chip(
                                "mp-auto-unlock-toggle",
                                if self.auto_unlock {
                                    "Enabled"
                                } else {
                                    "Disabled"
                                },
                                self.auto_unlock,
                                move |_, cx| {
                                    entity_toggle.update(cx, |this, cx| {
                                        this.auto_unlock = !this.auto_unlock;
                                        cx.notify();
                                    });
                                },
                            )),
                    )
                    .when(needs_pw_confirm, |el| {
                        el.child(form_field(
                            "Confirm Master Password to store in Keychain",
                            self.confirm_password_input.clone(),
                        ))
                    }),
            )
            .child({
                let timeout_options: Vec<SelectOption> = TIMEOUT_OPTIONS
                    .iter()
                    .map(|&(val, label)| {
                        let key = val.map(|v| v.to_string()).unwrap_or_else(|| "never".to_string());
                        SelectOption::new(key, label)
                    })
                    .collect();
                let selected_timeout = self
                    .auto_lock_timeout
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "never".to_string());
                let ent = cx.entity().clone();
                form_field(
                    "Auto-Lock Session Timeout",
                    select_field(
                        "mp-timeout-select",
                        timeout_options,
                        Some(selected_timeout),
                        "30 min",
                        Some("clock"),
                        false,
                        move |val, _, cx| {
                            let parsed = if val == "never" {
                                None
                            } else {
                                val.parse::<u32>().ok()
                            };
                            ent.update(cx, |this, cx| {
                                this.auto_lock_timeout = parsed;
                                cx.notify();
                            });
                        },
                    ),
                )
            })
            .child(
                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(BG_SECONDARY))
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("shield-check", 15.0, rgb(SUCCESS_TEXT)))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Vault Status"),
                            )
                            .child(Badge::new("Unlocked").success()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("mp-lock-now", "Lock Now")
                                    .icon("lock")
                                    .on_click(|_, cx| {
                                        app_store(cx).update(cx, |s, cx| s.lock_session(cx));
                                    }),
                            )
                            .child(
                                Button::new("mp-change-pw", "Change Password")
                                    .on_click(|_, cx| {
                                        app_store(cx).update(cx, |s, cx| {
                                            s.open_modal(ActiveModal::MasterPasswordChange, cx);
                                        });
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgba(DANGER_BG))
                    .border_1()
                    .border_color(rgba(DANGER_BORDER))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(DANGER_TEXT))
                                    .child("Danger Zone"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child("Resetting clears encrypted credentials permanently"),
                            ),
                    )
                    .child(
                        Button::new("mp-reset-btn", "Reset Vault")
                            .danger()
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_modal(ActiveModal::ResetMasterPassword, cx);
                                });
                            }),
                    ),
            );

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("mp-settings-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(
                div()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(
                        Button::new("mp-save", "Save Settings")
                            .primary()
                            .icon("save")
                            .on_click(move |_, cx| {
                                entity_save.update(cx, |this, cx| this.save(cx));
                            }),
                    ),
            )
    }
}
