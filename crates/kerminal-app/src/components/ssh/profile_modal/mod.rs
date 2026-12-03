// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod basic_tab;
mod network_tab;
mod terminal_tab;

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{chip, Button, EnvVarEditor, Modal, TextInput, TextInputAction};
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::ssh::profile::{AuthMethod, JumpHostConfig, ProxyConfig, ProxyType};
use kerminal_core::models::ssh::{
    AuthData, CreateSSHProfileRequest, SSHGroup, SSHKey, SSHProfile, UpdateSSHProfileRequest,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ProfileTab {
    Basic,
    Terminal,
    Network,
}

/// 3-tab SSH Profile Create/Edit modal matching `SSHProfileModal.vue`.
pub struct SshProfileModal {
    pub(super) editing_id: Option<String>,
    pub(super) active_tab: ProfileTab,
    pub(super) groups: Vec<SSHGroup>,
    pub(super) keys: Vec<SSHKey>,
    pub(super) all_profiles: Vec<SSHProfile>,

    // Basic
    pub(super) name_input: Entity<TextInput>,
    pub(super) host_input: Entity<TextInput>,
    pub(super) port_input: Entity<TextInput>,
    pub(super) username_input: Entity<TextInput>,
    pub(super) selected_group_id: Option<String>,
    pub(super) auth_method: AuthMethod,
    pub(super) password_input: Entity<TextInput>,
    pub(super) selected_key_id: Option<String>,
    pub(super) color: String,
    pub(super) desc_input: Entity<TextInput>,

    // Terminal
    pub(super) working_dir_input: Entity<TextInput>,
    pub(super) command_input: Entity<TextInput>,
    pub(super) keep_alive: bool,
    pub(super) compression: bool,
    pub(super) env_editor: Entity<EnvVarEditor>,

    // Network
    pub(super) proxy_type: Option<ProxyType>,
    pub(super) proxy_host_input: Entity<TextInput>,
    pub(super) proxy_port_input: Entity<TextInput>,
    pub(super) proxy_user_input: Entity<TextInput>,
    pub(super) proxy_pass_input: Entity<TextInput>,
    pub(super) jump_host_profile_id: Option<String>,
}

impl SshProfileModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_ssh_profile_id.clone();
        let (existing, groups, keys, all_profiles) = {
            let s = app_store(cx).read(cx);
            let existing = editing_id.as_ref().and_then(|id| {
                s.tokio_rt
                    .block_on(s.app_state.ssh_service.get_ssh_profile(id))
                    .ok()
            });
            let groups = s
                .tokio_rt
                .block_on(s.app_state.ssh_service.get_ssh_groups())
                .unwrap_or_default();
            let keys = s
                .tokio_rt
                .block_on(async {
                    let ks = s.app_state.ssh_key_service.lock().await;
                    ks.get_ssh_keys().await
                })
                .unwrap_or_default();
            let all_profiles = s
                .tokio_rt
                .block_on(s.app_state.ssh_service.get_ssh_profiles())
                .unwrap_or_default();
            (existing, groups, keys, all_profiles)
        };

        let (pw_val, key_id) = match existing.as_ref().map(|p| &p.auth_data) {
            Some(AuthData::Password { password }) => (password.clone(), None),
            Some(AuthData::KeyReference { key_id }) => (String::new(), Some(key_id.clone())),
            _ => (String::new(), keys.first().map(|k| k.base.id.clone())),
        };
        let proxy = existing.as_ref().and_then(|p| p.proxy.clone());

        let make_input = |placeholder: &str, val: String, masked: bool, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut t = TextInput::new(placeholder, cx)
                    .password(masked)
                    .with_on_event(|action, _, cx| {
                        if matches!(action, TextInputAction::Escape) {
                            app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                        }
                    });
                t.set_value(val, cx);
                t
            })
        };

        Self {
            editing_id,
            active_tab: ProfileTab::Basic,
            groups,
            keys,
            all_profiles,
            name_input: make_input(
                "My Server",
                existing.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
                false,
                cx,
            ),
            host_input: make_input(
                "192.168.1.10 or example.com",
                existing.as_ref().map(|p| p.host.clone()).unwrap_or_default(),
                false,
                cx,
            ),
            port_input: make_input(
                "22",
                existing
                    .as_ref()
                    .map(|p| p.port.to_string())
                    .unwrap_or_else(|| "22".to_string()),
                false,
                cx,
            ),
            username_input: make_input(
                "root",
                existing
                    .as_ref()
                    .map(|p| p.username.clone())
                    .unwrap_or_else(|| "root".to_string()),
                false,
                cx,
            ),
            selected_group_id: existing.as_ref().and_then(|p| p.group_id.clone()),
            auth_method: existing
                .as_ref()
                .map(|p| p.auth_method.clone())
                .unwrap_or(AuthMethod::Password),
            password_input: make_input("SSH password", pw_val, true, cx),
            selected_key_id: key_id,
            color: existing
                .as_ref()
                .and_then(|p| p.color.clone())
                .unwrap_or_else(|| "#3b82f6".to_string()),
            desc_input: make_input(
                "Optional notes",
                existing
                    .as_ref()
                    .and_then(|p| p.description.clone())
                    .unwrap_or_default(),
                false,
                cx,
            ),
            working_dir_input: make_input(
                "/var/www/app",
                existing
                    .as_ref()
                    .and_then(|p| p.working_dir.clone())
                    .unwrap_or_default(),
                false,
                cx,
            ),
            command_input: make_input(
                "tmux attach || tmux",
                existing
                    .as_ref()
                    .and_then(|p| p.command.clone())
                    .unwrap_or_default(),
                false,
                cx,
            ),
            keep_alive: existing.as_ref().map(|p| p.keep_alive).unwrap_or(true),
            compression: existing.as_ref().map(|p| p.compression).unwrap_or(false),
            env_editor: cx.new(|cx| {
                EnvVarEditor::new(existing.as_ref().and_then(|p| p.env.clone()), cx)
            }),
            proxy_type: proxy.as_ref().map(|pr| pr.proxy_type.clone()),
            proxy_host_input: make_input(
                "127.0.0.1",
                proxy.as_ref().map(|pr| pr.host.clone()).unwrap_or_default(),
                false,
                cx,
            ),
            proxy_port_input: make_input(
                "1080",
                proxy
                    .as_ref()
                    .map(|pr| pr.port.to_string())
                    .unwrap_or_else(|| "1080".to_string()),
                false,
                cx,
            ),
            proxy_user_input: make_input(
                "Optional",
                proxy.as_ref().and_then(|pr| pr.username.clone()).unwrap_or_default(),
                false,
                cx,
            ),
            proxy_pass_input: make_input(
                "Optional",
                proxy.as_ref().and_then(|pr| pr.password.clone()).unwrap_or_default(),
                true,
                cx,
            ),
            jump_host_profile_id: existing
                .as_ref()
                .and_then(|p| p.jump_hosts.as_ref())
                .and_then(|jh| jh.first())
                .and_then(|first| first.profile_id.clone()),
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let host = self.host_input.read(cx).value().trim().to_string();
        let port_str = self.port_input.read(cx).value().trim().to_string();
        let username = self.username_input.read(cx).value().trim().to_string();

        if name.is_empty() || host.is_empty() || username.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Error,
                    "Name, Host, and Username are required",
                    cx,
                );
            });
            return;
        }
        let port: u16 = match port_str.parse() {
            Ok(p) if p > 0 => p,
            _ => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, "Port must be between 1 and 65535", cx);
                });
                return;
            }
        };

        let auth_data = match self.auth_method {
            AuthMethod::Password => AuthData::Password {
                password: self.password_input.read(cx).value().to_string(),
            },
            AuthMethod::KeyReference => {
                let Some(kid) = self.selected_key_id.clone() else {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, "Please select an SSH key", cx);
                    });
                    return;
                };
                AuthData::KeyReference { key_id: kid }
            }
            AuthMethod::Certificate => AuthData::default(),
        };

        let desc = self.desc_input.read(cx).value().trim().to_string();
        let wd = self.working_dir_input.read(cx).value().trim().to_string();
        let cmd = self.command_input.read(cx).value().trim().to_string();
        let env = self.env_editor.read(cx).collect(cx);

        let proxy = self.proxy_type.as_ref().and_then(|pt| {
            let ph = self.proxy_host_input.read(cx).value().trim().to_string();
            if ph.is_empty() {
                return None;
            }
            let pp: u16 = self
                .proxy_port_input
                .read(cx)
                .value()
                .trim()
                .parse()
                .unwrap_or(1080);
            let pu = self.proxy_user_input.read(cx).value().trim().to_string();
            let pw = self.proxy_pass_input.read(cx).value().to_string();
            Some(ProxyConfig {
                proxy_type: pt.clone(),
                host: ph,
                port: pp,
                username: (!pu.is_empty()).then_some(pu),
                password: (!pw.is_empty()).then_some(pw),
            })
        });

        let jump_hosts = self.jump_host_profile_id.clone().map(|pid| {
            vec![JumpHostConfig {
                profile_id: Some(pid),
                host: None,
                port: None,
                username: None,
                auth_method: None,
                auth_data: None,
            }]
        });

        let res = {
            let s = app_store(cx).read(cx);
            if let Some(id) = &self.editing_id {
                let req = UpdateSSHProfileRequest {
                    name: Some(name),
                    host: Some(host),
                    port: Some(port),
                    username: Some(username),
                    group_id: Some(self.selected_group_id.clone()),
                    auth_method: Some(self.auth_method.clone()),
                    auth_data: Some(auth_data),
                    timeout: None,
                    keep_alive: Some(self.keep_alive),
                    compression: Some(self.compression),
                    proxy: Some(proxy),
                    jump_hosts: Some(jump_hosts),
                    color: Some(Some(self.color.clone())),
                    description: Some((!desc.is_empty()).then_some(desc)),
                    command: Some((!cmd.is_empty()).then_some(cmd)),
                    working_dir: Some((!wd.is_empty()).then_some(wd)),
                    env: Some(env),
                };
                s.tokio_rt
                    .block_on(s.app_state.ssh_service.update_ssh_profile(id, req))
                    .map(|_| ())
            } else {
                let req = CreateSSHProfileRequest {
                    name,
                    host,
                    port: Some(port),
                    username,
                    group_id: self.selected_group_id.clone(),
                    auth_method: self.auth_method.clone(),
                    auth_data,
                    timeout: Some(30),
                    keep_alive: Some(self.keep_alive),
                    compression: Some(self.compression),
                    proxy,
                    jump_hosts,
                    color: Some(self.color.clone()),
                    description: (!desc.is_empty()).then_some(desc),
                    command: (!cmd.is_empty()).then_some(cmd),
                    working_dir: (!wd.is_empty()).then_some(wd),
                    env,
                };
                s.tokio_rt
                    .block_on(s.app_state.ssh_service.create_ssh_profile(req))
                    .map(|_| ())
            }
        };

        match res {
            Ok(()) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Success, "SSH profile saved", cx);
                    s.close_modal(cx);
                });
            }
            Err(err) => {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, format!("Failed to save profile: {err}"), cx);
                });
            }
        }
    }
}

impl Focusable for SshProfileModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshProfileModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.editing_id.is_some() {
            "Edit SSH Profile"
        } else {
            "Create SSH Profile"
        };

        let tabs_bar = div()
            .flex()
            .items_center()
            .gap_1()
            .pb_2()
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .children(
                [
                    (ProfileTab::Basic, "Basic"),
                    (ProfileTab::Terminal, "Terminal"),
                    (ProfileTab::Network, "Network & Proxy"),
                ]
                .into_iter()
                .map(|(tab, text)| {
                    let active = self.active_tab == tab;
                    let ent = cx.entity().clone();
                    chip(format!("ssh-tab-{text}"), text, active, move |_, cx| {
                        ent.update(cx, |this, cx| {
                            this.active_tab = tab;
                            cx.notify();
                        });
                    })
                }),
            );

        let tab_content = match self.active_tab {
            ProfileTab::Basic => self.render_basic_tab(cx),
            ProfileTab::Terminal => self.render_terminal_tab(cx),
            ProfileTab::Network => self.render_network_tab(cx),
        };

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(tabs_bar)
            .child(tab_content);
        let entity_save = cx.entity().clone();

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("ssh-prof-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("ssh-prof-save", "Save Profile")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        entity_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new(title, px(560.0), px(640.0), body)
            .icon("server")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
