// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{Button, ColorPicker, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::{CreateSSHGroupRequest, UpdateSSHGroupRequest};

/// Create / Edit SSH Group modal matching `SSHGroupModal.vue`.
pub struct SshGroupModal {
    editing_id: Option<String>,
    name_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    color: String,
}

impl SshGroupModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_ssh_group_id.clone();
        let existing = editing_id.as_ref().and_then(|id| {
            let s = app_store(cx).read(cx);
            s.tokio_rt
                .block_on(s.app_state.ssh_service.get_ssh_group(id))
                .ok()
        });

        let name_val = existing
            .as_ref()
            .map(|g| g.name.clone())
            .unwrap_or_default();
        let desc_val = existing
            .as_ref()
            .and_then(|g| g.description.clone())
            .unwrap_or_default();
        let color = existing
            .and_then(|g| g.color)
            .unwrap_or_else(|| "#3b82f6".to_string());

        let name_input = cx.new(|cx| {
            let mut t = TextInput::new("Production Servers", cx).with_on_event(|action, _, cx| {
                if matches!(action, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            });
            t.set_value(name_val, cx);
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
            desc_input,
            color,
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let desc = self.desc_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Group name is required", cx);
            });
            return;
        }

        let res = {
            let s = app_store(cx).read(cx);
            if let Some(id) = &self.editing_id {
                let req = UpdateSSHGroupRequest {
                    name: Some(name),
                    description: Some((!desc.is_empty()).then_some(desc)),
                    color: Some(Some(self.color.clone())),
                    icon: None,
                };
                s.tokio_rt
                    .block_on(s.app_state.ssh_service.update_ssh_group(id, req))
                    .map(|_| ())
            } else {
                let req = CreateSSHGroupRequest {
                    name,
                    description: (!desc.is_empty()).then_some(desc),
                    color: Some(self.color.clone()),
                    icon: None,
                };
                s.tokio_rt
                    .block_on(s.app_state.ssh_service.create_ssh_group(req))
                    .map(|_| ())
            }
        };

        match res {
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
        }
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(rgb(TEXT_SECONDARY)).child("Group Name *"))
                    .child(self.name_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(rgb(TEXT_SECONDARY)).child("Description"))
                    .child(self.desc_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(div().text_xs().text_color(rgb(TEXT_SECONDARY)).child("Color"))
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
