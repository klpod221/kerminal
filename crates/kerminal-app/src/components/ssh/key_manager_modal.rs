// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::Theme;
use crate::ui::{confirm_delete_button, empty_state, icon, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Window,
};
use kerminal_core::models::ssh::SSHKey;

/// SSH Key Manager modal.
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

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                let ks = app_state.ssh_key_service.lock().await;
                let keys = ks.get_ssh_keys().await.unwrap_or_default();
                let mut counts = Vec::new();
                for k in &keys {
                    let c = ks.count_profiles_using_key(&k.base.id).await.unwrap_or(0);
                    counts.push((k.base.id.clone(), c));
                }
                (keys, counts)
            },
            |this, (keys, counts), cx| {
                this.keys = keys;
                this.usage_counts = counts;
                cx.notify();
            },
        );
    }

    fn import_from_file(&mut self, cx: &mut Context<Self>) {
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                let picked = tokio::task::spawn_blocking(move || {
                    let path = rfd::FileDialog::new()
                        .set_title("Import SSH Private Key")
                        .pick_file()?;
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Imported Key")
                        .to_string();
                    let path_str = path.to_string_lossy().to_string();
                    Some((name, path_str))
                })
                .await
                .ok()
                .flatten();

                let Some((name, path_str)) = picked else {
                    return None;
                };
                let ks = app_state.ssh_key_service.lock().await;
                Some(
                    ks.import_ssh_key_from_file(name, &path_str, None, None)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string()),
                )
            },
            |this, maybe_res, cx| {
                let Some(res) = maybe_res else {
                    return;
                };
                match res {
                    Ok(()) => {
                        this.reload(cx);
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Success, "SSH key imported", cx);
                        });
                    }
                    Err(err) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Import failed: {err}"), cx);
                        });
                    }
                }
            },
        );
    }

    fn delete_key(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_string();
        let (app_state, rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        rt.spawn_to_gpui(
            cx,
            async move {
                let ks = app_state.ssh_key_service.lock().await;
                ks.delete_ssh_key(&id, true)
                    .await
                    .map_err(|e| e.to_string())
            },
            |this, res, cx| match res {
                Ok(()) => {
                    this.pending_delete_id = None;
                    this.reload(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Info, "SSH key deleted", cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                    });
                }
            },
        );
    }
}

impl Render for SshKeyManagerModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let entity_import = cx.entity().clone();
        let pending_del = self.pending_delete_id.clone();

        let body = if self.keys.is_empty() {
            empty_state(
                "key",
                "No SSH Keys Stored",
                "Import an existing key file or add one manually.",
                None,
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
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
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
                                        .child(icon("key", 14.0, c.accent))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c.text_primary)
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
                                        .text_color(c.text_dim)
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
                                        .hover(|s| s.bg(c.surface_hover))
                                        .child(icon("pencil", 13.0, c.text_muted))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_ssh_key_editor(Some(kid_edit.clone()), cx);
                                            });
                                        }),
                                )
                                .child(confirm_delete_button(
                                    SharedString::from(format!("key-del-{}", key.base.id)),
                                    is_confirming,
                                    move |_, cx| {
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
                                    },
                                )),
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
