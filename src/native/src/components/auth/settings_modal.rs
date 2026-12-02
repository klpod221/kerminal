// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Button, Modal, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Window,
};

const TIMEOUT_OPTIONS: &[(Option<u32>, &str)] = &[
    (None, "Never"),
    (Some(5), "5 min"),
    (Some(15), "15 min"),
    (Some(30), "30 min"),
    (Some(60), "60 min"),
];

/// Security & Master Password settings modal matching `MasterPasswordSettings.vue`.
pub struct MasterPasswordSettingsModal {
    initial_auto_unlock: bool,
    auto_unlock: bool,
    auto_lock_timeout: Option<u32>,
    keychain_available: bool,
    confirm_password_input: Entity<TextInput>,
}

impl MasterPasswordSettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (auto_unlock, auto_lock_timeout, keychain_available) = {
            let store = app_store(cx).read(cx);
            let cfg = store
                .tokio_rt
                .block_on(store.app_state.auth_service.get_master_password_config())
                .ok();
            let status = store
                .tokio_rt
                .block_on(store.app_state.auth_service.get_master_password_status())
                .ok();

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
            (auto_unlock, auto_lock_timeout, keychain_available)
        };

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

        Self {
            initial_auto_unlock: auto_unlock,
            auto_unlock,
            auto_lock_timeout,
            keychain_available,
            confirm_password_input,
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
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

        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt.block_on(
                s.app_state
                    .auth_service
                    .update_master_password_config_with_keychain(
                        self.auto_unlock,
                        self.auto_lock_timeout,
                        password,
                    ),
            )
        };
        match res {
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
        }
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
                            .child(
                                div()
                                    .id("mp-auto-unlock-toggle")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if self.auto_unlock {
                                        rgba(BLUE_500_20)
                                    } else {
                                        rgb(BG_TERTIARY)
                                    })
                                    .border_1()
                                    .border_color(if self.auto_unlock {
                                        rgba(BORDER_ACCENT_ACTIVE_RGBA)
                                    } else {
                                        rgba(ZINC_700_60)
                                    })
                                    .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                                    .text_xs()
                                    .text_color(if self.auto_unlock {
                                        rgb(BLUE_400)
                                    } else {
                                        rgb(TEXT_MUTED)
                                    })
                                    .child(if self.auto_unlock { "Enabled" } else { "Disabled" })
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        entity_toggle.update(cx, |this, cx| {
                                            this.auto_unlock = !this.auto_unlock;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .when(needs_pw_confirm, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_SECONDARY))
                                        .child("Confirm Master Password to store in Keychain"),
                                )
                                .child(self.confirm_password_input.clone()),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Auto-Lock Session Timeout"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(TIMEOUT_OPTIONS.iter().enumerate().map(|(i, &(val, label))| {
                                let selected = self.auto_lock_timeout == val;
                                let ent = cx.entity().clone();
                                div()
                                    .id(SharedString::from(format!("mp-timeout-{i}")))
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if selected {
                                        rgba(BLUE_500_20)
                                    } else {
                                        rgb(BG_SECONDARY)
                                    })
                                    .border_1()
                                    .border_color(if selected {
                                        rgba(BORDER_ACCENT_ACTIVE_RGBA)
                                    } else {
                                        rgba(ZINC_700_60)
                                    })
                                    .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
                                    .text_xs()
                                    .text_color(if selected {
                                        rgb(TEXT_PRIMARY)
                                    } else {
                                        rgb(TEXT_MUTED)
                                    })
                                    .child(label)
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        ent.update(cx, |this, cx| {
                                            this.auto_lock_timeout = val;
                                            cx.notify();
                                        });
                                    })
                            })),
                    ),
            )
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
                            .child(icon("shield-check", 15.0, rgb(0x34d399)))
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
                    .bg(rgba(0xef444412))
                    .border_1()
                    .border_color(rgba(0xef444440))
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
                                    .text_color(rgb(0xfca5a5))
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

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("mp-cancel", "Close").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("mp-save", "Save Settings")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        entity_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new("Master Password Settings", px(540.0), px(620.0), body)
            .icon("shield")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
