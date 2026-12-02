// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{icon, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Window,
};
use kerminal_core::models::ssh::SSHKey;

/// SSH Key Manager modal matching `SSHKeyManager.vue`.
pub struct SshKeyManagerModal {
    keys: Vec<SSHKey>,
    usage_counts: Vec<(String, u32)>,
    pending_delete_id: Option<String>,
}

impl SshKeyManagerModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |this, _, cx| {
            this.reload(cx);
            cx.notify();
        })
        .detach();

        let mut modal = Self {
            keys: Vec::new(),
            usage_counts: Vec::new(),
            pending_delete_id: None,
        };
        modal.reload(cx);
        modal
    }

    fn reload(&mut self, cx: &gpui::App) {
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (keys, counts) = rt.block_on(async {
            let ks = app_state.ssh_key_service.lock().await;
            let keys = ks.get_ssh_keys().await.unwrap_or_default();
            let mut counts = Vec::new();
            for k in &keys {
                let c = ks.count_profiles_using_key(&k.base.id).await.unwrap_or(0);
                counts.push((k.base.id.clone(), c));
            }
            (keys, counts)
        });
        self.keys = keys;
        self.usage_counts = counts;
    }

    fn import_from_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import SSH Private Key")
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Imported Key")
            .to_string();
        let path_str = path.to_string_lossy().to_string();

        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt.block_on(async {
                let ks = s.app_state.ssh_key_service.lock().await;
                ks.import_ssh_key_from_file(name, &path_str, None, None)
                    .await
            })
        };

        match res {
            Ok(_) => {
                self.reload(cx);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Success, "SSH key imported", cx);
                });
                cx.notify();
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Import failed: {err}"), cx);
                });
            }
        }
    }

    fn delete_key(&mut self, id: &str, cx: &mut Context<Self>) {
        let res = {
            let s = app_store(cx).read(cx);
            s.tokio_rt.block_on(async {
                let ks = s.app_state.ssh_key_service.lock().await;
                ks.delete_ssh_key(id, true).await
            })
        };
        match res {
            Ok(()) => {
                self.pending_delete_id = None;
                self.reload(cx);
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Info, "SSH key deleted", cx);
                });
                cx.notify();
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                });
            }
        }
    }
}

impl Render for SshKeyManagerModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity_import = cx.entity().clone();
        let pending_del = self.pending_delete_id.clone();

        let body = if self.keys.is_empty() {
            div()
                .p_8()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(icon("key", 28.0, rgb(TEXT_MUTED)))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("No SSH Keys Stored"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("Import an existing key file or add one manually."),
                )
                .into_any_element()
        } else {
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.keys.iter().map(|key| {
                    let kid_edit = key.base.id.clone();
                    let kid_del = key.base.id.clone();
                    let count = self
                        .usage_counts
                        .iter()
                        .find(|(id, _)| id == &key.base.id)
                        .map(|(_, c)| *c)
                        .unwrap_or(0);
                    let is_confirming = pending_del.as_deref() == Some(&key.base.id);
                    let entity_del = cx.entity().clone();

                    div()
                        .id(SharedString::from(format!("ssh-key-row-{}", key.base.id)))
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(BG_SECONDARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icon("key", 14.0, rgb(BLUE_400)))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .truncate()
                                                .child(key.name.clone()),
                                        )
                                        .child(Badge::new(key.key_type.to_string()).accent())
                                        .when(count > 0, |el| {
                                            el.child(Badge::new(format!("{count} in use")))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .truncate()
                                        .child(format!("SHA256: {}", key.fingerprint)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("key-edit-{}", key.base.id)))
                                        .p_1p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                        .child(icon("pencil", 13.0, rgb(TEXT_MUTED)))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_ssh_key_editor(Some(kid_edit.clone()), cx);
                                            });
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("key-del-{}", key.base.id)))
                                        .px_1p5()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .when(is_confirming, |el| el.bg(rgba(0xef444433)))
                                        .hover(|s| s.bg(rgba(0xef444422)))
                                        .child(if is_confirming {
                                            div()
                                                .text_xs()
                                                .text_color(rgb(ROSE_TEXT))
                                                .child("Confirm?")
                                                .into_any_element()
                                        } else {
                                            icon("trash-2", 13.0, rgb(ROSE_TEXT)).into_any_element()
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            if is_confirming {
                                                entity_del.update(cx, |this, cx| {
                                                    this.delete_key(&kid_del, cx);
                                                });
                                            } else {
                                                let id_c = kid_del.clone();
                                                entity_del.update(cx, |this, cx| {
                                                    this.pending_delete_id = Some(id_c);
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                ),
                        )
                }))
                .into_any_element()
        };

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                Button::new("ssh-key-import", "Import Key File")
                    .icon("upload")
                    .on_click(move |_, cx| {
                        entity_import.update(cx, |this, cx| this.import_from_file(cx));
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Button::new("ssh-key-close", "Close").on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }))
                    .child(
                        Button::new("ssh-key-add", "Add Key")
                            .primary()
                            .icon("plus")
                            .on_click(|_, cx| {
                                app_store(cx).update(cx, |s, cx| {
                                    s.open_ssh_key_editor(None, cx);
                                });
                            }),
                    ),
            );

        Modal::new("SSH Key Manager", px(640.0), px(580.0), body)
            .icon("key")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
