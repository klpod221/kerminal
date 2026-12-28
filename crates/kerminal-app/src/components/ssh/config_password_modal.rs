// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::Theme;
use crate::ui::{Button, Modal, TextInput, TextInputAction};
use crate::workspace::workspace_store;
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};

/// Prompt password when connecting to a `~/.ssh/config` host without an identity file.
pub struct SshConfigPasswordModal {
    password_input: Entity<TextInput>,
}

impl SshConfigPasswordModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let entity = cx.entity().clone();
        let password_input = cx.new(|cx| {
            TextInput::new("Enter SSH password", cx)
                .password(true)
                .with_left_icon("lock-keyhole")
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Submit(_) => {
                        entity.update(cx, |this, cx| this.connect(cx));
                    }
                    TextInputAction::Escape => {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }
                    _ => {}
                })
        });
        Self { password_input }
    }

    fn connect(&self, cx: &mut Context<Self>) {
        let pw = self.password_input.read(cx).value().to_string();
        if pw.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Password is required", cx);
            });
            return;
        }
        let host = app_store(cx).read(cx).pending_ssh_config_host.clone();
        if let Some(h) = host {
            workspace_store(cx).update(cx, |w, cx| {
                w.add_ssh_config_tab(h, Some(pw), cx);
            });
            app_store(cx).update(cx, |s, cx| {
                s.close_modal(cx);
                s.close_drawer(cx);
            });
        }
    }
}

impl Focusable for SshConfigPasswordModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.password_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshConfigPasswordModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let host_label = app_store(cx)
            .read(cx)
            .pending_ssh_config_host
            .as_ref()
            .map(|h| format!("{} ({})", h.name, h.hostname))
            .unwrap_or_else(|| "SSH Host".to_string());
        let entity_conn = cx.entity().clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_muted)
                    .child(format!("Enter password for {host_label}")),
            )
            .child(self.password_input.clone());

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("cfg-pw-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("cfg-pw-connect", "Connect")
                    .primary()
                    .icon("plug")
                    .on_click(move |_, cx| {
                        entity_conn.update(cx, |this, cx| this.connect(cx));
                    }),
            );

        Modal::new("SSH Password", px(420.0), px(300.0), body)
            .icon("lock-keyhole")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
