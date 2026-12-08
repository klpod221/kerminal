// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::ui::{field_label, form_field, Button, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::{CreateSSHKeyRequest, UpdateSSHKeyRequest};

/// Create / Edit SSH Key modal.
pub struct SshKeyModal {
    editing_id: Option<String>,
    name_input: Entity<TextInput>,
    key_input: Entity<TextInput>,
    passphrase_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    saving: bool,
}

impl SshKeyModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_ssh_key_id.clone();

        let name_input = cx.new(|cx| {
            TextInput::new("My Ed25519 Key", cx).with_on_event(|action, _, cx| {
                if matches!(action, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            })
        });
        let key_input = cx.new(|cx| {
            TextInput::new("Paste private key PEM or Browse file...", cx).multiline(true)
        });
        let passphrase_input =
            cx.new(|cx| TextInput::new("Optional passphrase", cx).password(true));
        let desc_input = cx.new(|cx| TextInput::new("Optional description", cx));

        if let Some(id) = editing_id.clone() {
            let (app_state, tokio_rt) = {
                let s = app_store(cx).read(cx);
                (s.app_state.clone(), s.tokio_rt.clone())
            };
            tokio_rt.spawn_to_gpui(
                cx,
                async move {
                    let ks = app_state.ssh_key_service.lock().await;
                    ks.get_ssh_key(&id).await.ok()
                },
                |this, existing, cx| {
                    if let Some(k) = existing {
                        this.name_input.update(cx, |i, cx| i.set_value(k.name, cx));
                        this.key_input
                            .update(cx, |i, cx| i.set_value(k.private_key, cx));
                        if let Some(p) = k.passphrase {
                            this.passphrase_input.update(cx, |i, cx| i.set_value(p, cx));
                        }
                        if let Some(d) = k.description {
                            this.desc_input.update(cx, |i, cx| i.set_value(d, cx));
                        }
                        cx.notify();
                    }
                },
            );
        }

        Self {
            editing_id,
            name_input,
            key_input,
            passphrase_input,
            desc_input,
            saving: false,
        }
    }

    fn browse_file(&mut self, cx: &mut Context<Self>) {
        let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                tokio::task::spawn_blocking(move || {
                    let path = rfd::FileDialog::new()
                        .set_title("Select Private Key File")
                        .pick_file()?;
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(ToOwned::to_owned);
                    let res = std::fs::read_to_string(&path).map_err(|e| e.to_string());
                    Some((fname, res))
                })
                .await
                .ok()
                .flatten()
            },
            |this, maybe, cx| {
                let Some((fname, res)) = maybe else {
                    return;
                };
                match res {
                    Ok(content) => {
                        this.key_input.update(cx, |t, cx| t.set_value(content, cx));
                        if this.name_input.read(cx).value().trim().is_empty() {
                            if let Some(fname) = fname {
                                this.name_input.update(cx, |t, cx| t.set_value(fname, cx));
                            }
                        }
                    }
                    Err(err) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Error,
                                format!("Failed to read file: {err}"),
                                cx,
                            );
                        });
                    }
                }
            },
        );
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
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

        self.saving = true;
        cx.notify();

        let editing_id = self.editing_id.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                if let Some(id) = editing_id {
                    let req = UpdateSSHKeyRequest {
                        name: Some(name),
                        description: Some((!desc.is_empty()).then_some(desc)),
                        private_key: Some(private_key),
                        public_key: None,
                        passphrase: Some((!pass.is_empty()).then_some(pass)),
                    };
                    let ks = app_state.ssh_key_service.lock().await;
                    ks.update_ssh_key(&id, req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                } else {
                    let req = CreateSSHKeyRequest {
                        name,
                        key_type: None,
                        private_key,
                        public_key: None,
                        passphrase: (!pass.is_empty()).then_some(pass),
                        description: (!desc.is_empty()).then_some(desc),
                    };
                    let ks = app_state.ssh_key_service.lock().await;
                    ks.create_ssh_key(req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            },
            |this, res, cx| {
                this.saving = false;
                match res {
                    Ok(()) => {
                        this.key_input.update(cx, |t, cx| t.set_value("", cx));
                        this.passphrase_input.update(cx, |t, cx| t.set_value("", cx));
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "SSH key saved", cx);
                            s.close_modal(cx);
                        });
                    }
                    Err(err) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Error,
                                format!("Failed to save key: {err}"),
                                cx,
                            );
                        });
                        cx.notify();
                    }
                }
            },
        );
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
            .child(form_field("Key Name *", self.name_input.clone()))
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
                            .child(field_label("Private Key *"))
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
            .child(form_field(
                "Passphrase (Optional)",
                self.passphrase_input.clone(),
            ))
            .child(form_field("Description", self.desc_input.clone()));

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
