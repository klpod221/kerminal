// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::ui::{field_label, form_field, Button, ColorPicker, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::{CreateSSHGroupRequest, UpdateSSHGroupRequest};

/// Create / Edit SSH Group modal.
pub struct SshGroupModal {
    editing_id: Option<String>,
    name_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    color: String,
}

impl SshGroupModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_ssh_group_id.clone();

        let name_input = cx.new(|cx| {
            TextInput::new("Production Servers", cx).with_on_event(|action, _, cx| {
                if matches!(action, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            })
        });
        let desc_input = cx.new(|cx| TextInput::new("Optional description", cx));

        if let Some(id) = editing_id.clone() {
            let (app_state, tokio_rt) = {
                let s = app_store(cx).read(cx);
                (s.app_state.clone(), s.tokio_rt.clone())
            };
            tokio_rt.spawn_to_gpui(
                cx,
                async move { app_state.ssh_service.get_ssh_group(&id).await.ok() },
                |this, existing, cx| {
                    if let Some(g) = existing {
                        this.name_input.update(cx, |i, cx| i.set_value(g.name, cx));
                        if let Some(desc) = g.description {
                            this.desc_input.update(cx, |i, cx| i.set_value(desc, cx));
                        }
                        if let Some(c) = g.color {
                            this.color = c;
                        }
                        cx.notify();
                    }
                },
            );
        }

        Self {
            editing_id,
            name_input,
            desc_input,
            color: "#3b82f6".to_string(),
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let desc = self.desc_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Group name is required", cx);
            });
            return;
        }

        let editing_id = self.editing_id.clone();
        let color = self.color.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                if let Some(id) = editing_id {
                    let req = UpdateSSHGroupRequest {
                        name: Some(name),
                        description: Some((!desc.is_empty()).then_some(desc)),
                        color: Some(Some(color)),
                        icon: None,
                    };
                    app_state
                        .ssh_service
                        .update_ssh_group(&id, req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                } else {
                    let req = CreateSSHGroupRequest {
                        name,
                        description: (!desc.is_empty()).then_some(desc),
                        color: Some(color),
                        icon: None,
                    };
                    app_state
                        .ssh_service
                        .create_ssh_group(req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            },
            |_this, res, cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "SSH group saved", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Failed to save group: {err}"), cx);
                    });
                }
            },
        );
    }
}

impl Focusable for SshGroupModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshGroupModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity_color = cx.entity().clone();
        let entity_save = cx.entity().clone();
        let title = if self.editing_id.is_some() {
            "Edit SSH Group"
        } else {
            "Create SSH Group"
        };

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Group Name *", self.name_input.clone()))
            .child(form_field("Description", self.desc_input.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(field_label("Color"))
                    .child(ColorPicker::new(self.color.clone(), move |hex, _, cx| {
                        entity_color.update(cx, |this, cx| {
                            this.color = hex;
                            cx.notify();
                        });
                    })),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("ssh-grp-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("ssh-grp-save", "Save Group")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        entity_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new(title, px(440.0), px(460.0), body)
            .icon("folder-plus")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
