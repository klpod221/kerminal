// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{Button, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::{CreateSSHKeyRequest, UpdateSSHKeyRequest};

/// Create / Edit SSH Key modal matching `SSHKeyModal.vue`.
pub struct SshKeyModal {
    editing_id: Option<String>,
    name_input: Entity<TextInput>,
    key_input: Entity<TextInput>,
    passphrase_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
}

impl SshKeyModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_ssh_key_id.clone();
        let existing = editing_id.as_ref().and_then(|id| {
            let s = app_store(cx).read(cx);
            s.tokio_rt.block_on(async {
                let ks = s.app_state.ssh_key_service.lock().await;
                ks.get_ssh_key(id).await.ok()
            })
        });

        let name_val = existing.as_ref().map(|k| k.name.clone()).unwrap_or_default();
        let key_val = existing
            .as_ref()
            .map(|k| k.private_key.clone())
            .unwrap_or_default();
        let pass_val = existing
            .as_ref()
            .and_then(|k| k.passphrase.clone())
            .unwrap_or_default();
        let desc_val = existing
            .as_ref()
            .and_then(|k| k.description.clone())
            .unwrap_or_default();

        let name_input = cx.new(|cx| {
            let mut t = TextInput::new("My Ed25519 Key", cx).with_on_event(|action, _, cx| {
                if matches!(action, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            });
            t.set_value(name_val, cx);
            t
        });
        let key_input = cx.new(|cx| {
            let mut t = TextInput::new("Paste private key PEM or Browse file...", cx);
            t.set_value(key_val, cx);
            t
        });
        let passphrase_input = cx.new(|cx| {
            let mut t = TextInput::new("Optional passphrase", cx).password(true);
            t.set_value(pass_val, cx);
            t
        });
        let desc_input = cx.new(|cx| {
            let mut t = TextInput::new("Optional description", cx);
            t.set_value(desc_val, cx);
            t
        });

        Self {
            editing_id,
            name_input,
            key_input,
            passphrase_input,
            desc_input,
        }
    }

    fn browse_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Select Private Key File")
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(content) => {
                self.key_input.update(cx, |t, cx| t.set_value(content, cx));
                if self.name_input.read(cx).value().trim().is_empty() {
                    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                        self.name_input
                            .update(cx, |t, cx| t.set_value(fname.to_string(), cx));
                    }
                }
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Failed to read file: {err}"), cx);
                });
            }
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let private_key = self.key_input.read(cx).value().trim().to_string();
        let pass = self.passphrase_input.read(cx).value().to_string();
        let desc = self.desc_input.read(cx).value().trim().to_string();

        if name.is_empty() || private_key.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Name and Private Key are required", cx);
            });
            return;
        }

        let res = {
            let s = app_store(cx).read(cx);
            if let Some(id) = &self.editing_id {
                let req = UpdateSSHKeyRequest {
                    name: Some(name),
                    description: Some((!desc.is_empty()).then_some(desc)),
                    private_key: Some(private_key),
                    public_key: None,
                    passphrase: Some((!pass.is_empty()).then_some(pass)),
                };
                s.tokio_rt
                    .block_on(async {
                        let ks = s.app_state.ssh_key_service.lock().await;
                        ks.update_ssh_key(id, req).await
                    })
                    .map(|_| ())
            } else {
                let req = CreateSSHKeyRequest {
                    name,
                    key_type: None,
                    private_key,
                    public_key: None,
                    passphrase: (!pass.is_empty()).then_some(pass),
                    description: (!desc.is_empty()).then_some(desc),
                };
                s.tokio_rt
                    .block_on(async {
                        let ks = s.app_state.ssh_key_service.lock().await;
                        ks.create_ssh_key(req).await
                    })
                    .map(|_| ())
            }
        };

        match res {
            Ok(()) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Success, "SSH key saved", cx);
                    s.close_modal(cx);
                });
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Failed to save key: {err}"), cx);
                });
            }
        }
    }
}

impl Focusable for SshKeyModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshKeyModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.editing_id.is_some() {
            "Edit SSH Key"
        } else {
            "Add SSH Key"
        };
        let entity_browse = cx.entity().clone();
        let entity_save = cx.entity().clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(rgb(TEXT_SECONDARY)).child("Key Name *"))
                    .child(self.name_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Private Key *"),
                            )
                            .child(
                                Button::new("ssh-key-browse", "Browse File")
                                    .ghost()
                                    .icon("folder-open")
                                    .on_click(move |_, cx| {
                                        entity_browse.update(cx, |this, cx| this.browse_file(cx));
                                    }),
                            ),
                    )
                    .child(self.key_input.clone()),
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
                            .child("Passphrase (Optional)"),
                    )
                    .child(self.passphrase_input.clone()),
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
                            .child("Description"),
                    )
                    .child(self.desc_input.clone()),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("ssh-k-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("ssh-k-save", "Save Key")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        entity_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new(title, px(520.0), px(520.0), body)
            .icon("key")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
