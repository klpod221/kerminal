// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::SshProfileModal;
use crate::theme::Theme;
use crate::ui::{form_field, toggle_switch};
use gpui::{div, AnyElement, Context, IntoElement, ParentElement, Styled};

impl SshProfileModal {
    pub(super) fn render_terminal_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::active(cx).colors;
        let ent_ka = cx.entity().clone();
        let ent_comp = cx.entity().clone();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Working Directory", self.working_dir_input.clone()))
            .child(form_field("Startup Command", self.command_input.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_6()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child("Keep Alive"),
                            )
                            .child(toggle_switch("ssh-keep-alive", self.keep_alive, move |_, cx| {
                                ent_ka.update(cx, |this, cx| {
                                    this.keep_alive = !this.keep_alive;
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child("Compression"),
                            )
                            .child(toggle_switch(
                                "ssh-compression",
                                self.compression,
                                move |_, cx| {
                                    ent_comp.update(cx, |this, cx| {
                                        this.compression = !this.compression;
                                        cx.notify();
                                    });
                                },
                            )),
                    ),
            )
            .child(self.env_editor.clone())
            .into_any_element()
    }
}
