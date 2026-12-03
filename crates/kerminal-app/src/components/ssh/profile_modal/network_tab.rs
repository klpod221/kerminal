// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::SshProfileModal;
use crate::ui::{form_field, select_field, SelectOption};
use gpui::prelude::FluentBuilder;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, Styled};
use kerminal_core::models::ssh::profile::ProxyType;

impl SshProfileModal {
    pub(super) fn render_network_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let ent_proxy = cx.entity().clone();
        let ent_jump = cx.entity().clone();

        let proxy_options = vec![
            SelectOption::new("none", "None"),
            SelectOption::new("http", "HTTP"),
            SelectOption::new("socks5", "SOCKS5"),
            SelectOption::new("socks4", "SOCKS4"),
        ];
        let selected_proxy = match self.proxy_type {
            None => "none",
            Some(ProxyType::Http) => "http",
            Some(ProxyType::Socks5) => "socks5",
            Some(ProxyType::Socks4) => "socks4",
        };

        let mut jump_options = vec![SelectOption::new("", "Direct (None)")];
        for p in self
            .all_profiles
            .iter()
            .filter(|p| self.editing_id.as_deref() != Some(&p.base.id))
        {
            jump_options.push(SelectOption::new(p.base.id.clone(), p.display_name()));
        }
        let selected_jump = self
            .jump_host_profile_id
            .clone()
            .or_else(|| Some(String::new()));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field(
                "Proxy",
                select_field(
                    "ssh-proxy-select",
                    proxy_options,
                    Some(selected_proxy.to_string()),
                    "None",
                    Some("globe"),
                    false,
                    move |val, _, cx| {
                        ent_proxy.update(cx, |this, cx| {
                            this.proxy_type = match val.as_str() {
                                "http" => Some(ProxyType::Http),
                                "socks5" => Some(ProxyType::Socks5),
                                "socks4" => Some(ProxyType::Socks4),
                                _ => None,
                            };
                            cx.notify();
                        });
                    },
                ),
            ))
            .when(self.proxy_type.is_some(), |el| {
                el.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .child(form_field("Proxy Host", self.proxy_host_input.clone())),
                        )
                        .child(
                            div()
                                .w(px(90.0))
                                .child(form_field("Proxy Port", self.proxy_port_input.clone())),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .child(form_field("Proxy Username", self.proxy_user_input.clone())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(form_field("Proxy Password", self.proxy_pass_input.clone())),
                        ),
                )
            })
            .child(form_field(
                "Jump Host (ProxyJump)",
                select_field(
                    "ssh-jump-select",
                    jump_options,
                    selected_jump,
                    "Direct (None)",
                    Some("server"),
                    false,
                    move |val, _, cx| {
                        ent_jump.update(cx, |this, cx| {
                            this.jump_host_profile_id =
                                if val.is_empty() { None } else { Some(val) };
                            cx.notify();
                        });
                    },
                ),
            ))
            .into_any_element()
    }
}
