// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::SshProfileModal;
use crate::theme::Theme;
use crate::ui::{chip, field_label, form_field, select_field, ColorPicker, SelectOption};
use gpui::prelude::FluentBuilder;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, Styled};
use kerminal_core::models::ssh::profile::AuthMethod;

impl SshProfileModal {
    pub(super) fn render_basic_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = Theme::active(cx).colors;
        let ent_pw = cx.entity().clone();
        let ent_key = cx.entity().clone();
        let ent_color = cx.entity().clone();
        let ent_grp = cx.entity().clone();
        let ent_key_sel = cx.entity().clone();

        let mut group_options = vec![SelectOption::new("", "Ungrouped")];
        for g in &self.groups {
            group_options.push(SelectOption::new(g.base.id.clone(), g.name.clone()));
        }
        let selected_group = self
            .selected_group_id
            .clone()
            .or_else(|| Some(String::new()));

        let key_options: Vec<SelectOption> = self
            .keys
            .iter()
            .map(|k| SelectOption::new(k.base.id.clone(), k.name.clone()))
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Profile Name *", self.name_input.clone()))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(form_field("Host *", self.host_input.clone())))
                    .child(div().w(px(90.0)).child(form_field("Port *", self.port_input.clone()))),
            )
            .child(form_field("Username *", self.username_input.clone()))
            .when(!self.groups.is_empty(), |el| {
                el.child(form_field(
                    "Group",
                    select_field(
                        "ssh-group-select",
                        group_options,
                        selected_group,
                        "Ungrouped",
                        Some("folder"),
                        false,
                        move |val, _, cx| {
                            ent_grp.update(cx, |this, cx| {
                                this.selected_group_id =
                                    if val.is_empty() { None } else { Some(val) };
                                cx.notify();
                            });
                        },
                    ),
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(field_label("Authentication"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(chip(
                                "auth-pw",
                                "Password",
                                self.auth_method == AuthMethod::Password,
                                move |_, cx| {
                                    ent_pw.update(cx, |this, cx| {
                                        this.auth_method = AuthMethod::Password;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(chip(
                                "auth-key",
                                "SSH Key",
                                self.auth_method == AuthMethod::KeyReference,
                                move |_, cx| {
                                    ent_key.update(cx, |this, cx| {
                                        this.auth_method = AuthMethod::KeyReference;
                                        cx.notify();
                                    });
                                },
                            )),
                    ),
            )
            .when(self.auth_method == AuthMethod::Password, |el| {
                el.child(form_field("Password", self.password_input.clone()))
            })
            .when(self.auth_method == AuthMethod::KeyReference, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(field_label("Select SSH Key"))
                        .child(if self.keys.is_empty() {
                            div()
                                .text_xs()
                                .text_color(c.text_dim)
                                .child("No SSH keys found. Add one in SSH Key Manager.")
                                .into_any_element()
                        } else {
                            select_field(
                                "ssh-key-select",
                                key_options,
                                self.selected_key_id.clone(),
                                "Select an SSH key...",
                                Some("key"),
                                false,
                                move |val, _, cx| {
                                    ent_key_sel.update(cx, |this, cx| {
                                        this.selected_key_id = Some(val);
                                        cx.notify();
                                    });
                                },
                            )
                            .into_any_element()
                        }),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(field_label("Color"))
                    .child(ColorPicker::new(self.color.clone(), move |hex, _, cx| {
                        ent_color.update(cx, |this, cx| {
                            this.color = hex;
                            cx.notify();
                        });
                    })),
            )
            .child(form_field("Description", self.desc_input.clone()))
            .into_any_element()
    }
}
