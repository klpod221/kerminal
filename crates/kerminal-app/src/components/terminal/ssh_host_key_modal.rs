// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::Theme;
use crate::ui::{icon, Badge, Button, Modal};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, Context, FontWeight, IntoElement, ParentElement, Render, Styled, Window,
};
use kerminal_core::core::ssh_host_key::{trust_host_key, SshHostKeyStatus};

/// Modal displaying an untrusted or changed SSH host key fingerprint for user verification.
pub struct SshHostKeyModal {
    trusting: bool,
}

impl SshHostKeyModal {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { trusting: false }
    }

    fn handle_trust(&mut self, cx: &mut Context<Self>) {
        if self.trusting {
            return;
        }
        let store = app_store(cx);
        let Some(pending) = store.read(cx).pending_ssh_host_key.clone() else {
            return;
        };
        let tokio_rt = store.read(cx).tokio_rt.clone();
        self.trusting = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let host = pending.host.clone();
            let port = pending.port;
            let fp = pending.inspection.fingerprint.clone();
            let res = tokio_rt
                .spawn(async move { trust_host_key(&host, port, &fp, None).await })
                .await;

            let _ = this.update(cx, |modal, cx| {
                modal.trusting = false;
                let store = app_store(cx);
                match res {
                    Ok(Ok(_)) => {
                        let retry_prof = pending.retry_profile.clone();
                        let retry_cfg = pending.retry_config_host.clone();
                        let retry_sftp = pending.retry_sftp_connect.clone();
                        store.update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!("Trusted host key for {}:{}", pending.host, pending.port),
                                cx,
                            );
                            if retry_sftp.is_some() {
                                s.pending_sftp_pane_connect = retry_sftp;
                            }
                            s.close_modal(cx);
                        });
                        if let Some(prof) = retry_prof {
                            workspace_store(cx).update(cx, |w, cx| w.add_ssh_tab(prof, cx));
                        } else if let Some((host_cfg, pw)) = retry_cfg {
                            workspace_store(cx)
                                .update(cx, |w, cx| w.add_ssh_config_tab(host_cfg, pw, cx));
                        }
                    }
                    Ok(Err(e)) => {
                        store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Failed to trust key: {e}"), cx);
                        });
                    }
                    Err(e) => {
                        store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Task error: {e}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for SshHostKeyModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let store = app_store(cx);
        let Some(pending) = store.read(cx).pending_ssh_host_key.clone() else {
            return div().into_any_element();
        };

        let status = pending.inspection.status;
        let is_revoked = status == SshHostKeyStatus::Revoked;
        let is_changed = status == SshHostKeyStatus::Changed;
        let is_danger = is_revoked || is_changed;
        let (status_label, warn_color) = if is_revoked {
            ("REVOKED HOST KEY", 0xf87171)
        } else if is_changed {
            ("HOST KEY CHANGED", 0xf87171)
        } else {
            ("UNKNOWN HOST KEY", 0xfbbf24)
        };

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .rounded_lg()
                    .border_1()
                    .border_color(gpui::rgba(if is_danger { 0xef444466 } else { 0xf59e0b66 }))
                    .bg(gpui::rgba(if is_danger { 0xef444420 } else { 0xf59e0b18 }))
                    .p_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("shield-alert", 16.0, gpui::rgb(warn_color)))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_primary)
                                    .child(format!("{}:{}", pending.host, pending.port)),
                            ),
                    )
                    .child(Badge::new(status_label)),
            )
            .child(
                div()
                    .rounded_lg()
                    .border_1()
                    .border_color(c.border_subtle)
                    .bg(c.bg_primary)
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(div().text_color(c.text_muted).child("Algorithm"))
                            .child(
                                div()
                                    .text_color(c.text_primary)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(pending.inspection.algorithm.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_color(c.text_muted).child("Fingerprint"))
                            .child(
                                div()
                                    .text_color(c.accent)
                                    .child(pending.inspection.fingerprint.clone()),
                            ),
                    ),
            )
            .when(is_revoked, |el| {
                el.child(
                    div()
                        .rounded_md()
                        .border_1()
                        .border_color(gpui::rgba(0xef444466))
                        .bg(gpui::rgba(0xef444418))
                        .p_2p5()
                        .text_xs()
                        .text_color(gpui::rgb(0xfca5a5))
                        .child("This host key is explicitly marked @revoked in known_hosts and cannot be trusted."),
                )
            });

        let entity = cx.entity().clone();
        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(
                Button::new(
                    "ssh-key-reject",
                    if is_revoked { "Close" } else { "Reject" },
                )
                .on_click(|_, cx| {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }),
            )
            .when(!is_revoked, |el| {
                el.child(
                    Button::new(
                        "ssh-key-trust",
                        if self.trusting {
                            "Trusting..."
                        } else {
                            "Trust Host Key"
                        },
                    )
                    .primary()
                    .on_click(move |_, cx| {
                        entity.update(cx, |this, cx| this.handle_trust(cx));
                    }),
                )
            });

        Modal::new("SSH Host Key Verification", px(500.0), px(500.0), body)
            .icon("key")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
            .into_any_element()
    }
}
