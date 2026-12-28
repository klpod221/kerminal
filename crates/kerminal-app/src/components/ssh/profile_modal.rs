// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod basic_tab;
mod network_tab;
mod terminal_tab;

use crate::state::{app_store, ToastKind};
use crate::theme::Theme;
use crate::ui::{Button, EnvVarEditor, Modal, TabItem, Tabs, TextInput, TextInputAction};
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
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

/// 3-tab SSH Profile Create/Edit modal.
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

        let make_input = |placeholder: &str, val: &str, masked: bool, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut t = TextInput::new(placeholder, cx)
                    .password(masked)
                    .with_on_event(|action, _, cx| {
                        if matches!(action, TextInputAction::Escape) {
                            app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                        }
                    });
                if !val.is_empty() {
                    t.set_value(val, cx);
                }
                t
            })
        };

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let eid = editing_id.clone();
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                let existing = match eid {
                    Some(ref id) => app_state.ssh_service.get_ssh_profile(id).await.ok(),
                    None => None,
                };
                let groups = app_state
                    .ssh_service
                    .get_ssh_groups()
                    .await
                    .unwrap_or_default();
                let keys = {
                    let ks = app_state.ssh_key_service.lock().await;
                    ks.get_ssh_keys().await.unwrap_or_default()
                };
                let all_profiles = app_state
                    .ssh_service
                    .get_ssh_profiles()
                    .await
                    .unwrap_or_default();
                (existing, groups, keys, all_profiles)
            },
            |this, (existing, groups, keys, all_profiles), cx| {
                let (pw_val, key_id) = match existing.as_ref().map(|p| &p.auth_data) {
                    Some(AuthData::Password { password }) => (password.clone(), None),
                    Some(AuthData::KeyReference { key_id }) => (String::new(), Some(key_id.clone())),
                    _ => (String::new(), keys.first().map(|k| k.base.id.clone())),
                };
                this.groups = groups;
                this.keys = keys;
                this.all_profiles = all_profiles;
                this.selected_key_id = key_id;

                if let Some(p) = existing {
                    this.name_input.update(cx, |i, cx| i.set_value(p.name, cx));
                    this.host_input.update(cx, |i, cx| i.set_value(p.host, cx));
                    this.port_input
                        .update(cx, |i, cx| i.set_value(p.port.to_string(), cx));
                    this.username_input
                        .update(cx, |i, cx| i.set_value(p.username, cx));
                    this.selected_group_id = p.group_id;
                    this.auth_method = p.auth_method;
                    this.password_input.update(cx, |i, cx| i.set_value(pw_val, cx));
                    if let Some(c) = p.color {
                        this.color = c;
                    }
                    if let Some(d) = p.description {
                        this.desc_input.update(cx, |i, cx| i.set_value(d, cx));
                    }
                    if let Some(wd) = p.working_dir {
                        this.working_dir_input
                            .update(cx, |i, cx| i.set_value(wd, cx));
                    }
                    if let Some(cmd) = p.command {
                        this.command_input.update(cx, |i, cx| i.set_value(cmd, cx));
                    }
                    this.keep_alive = p.keep_alive;
                    this.compression = p.compression;
                    if p.env.is_some() {
                        this.env_editor = cx.new(|cx| EnvVarEditor::new(p.env, cx));
                    }
                    if let Some(pr) = p.proxy {
                        this.proxy_type = Some(pr.proxy_type);
                        this.proxy_host_input
                            .update(cx, |i, cx| i.set_value(pr.host, cx));
                        this.proxy_port_input
                            .update(cx, |i, cx| i.set_value(pr.port.to_string(), cx));
                        if let Some(u) = pr.username {
                            this.proxy_user_input
                                .update(cx, |i, cx| i.set_value(u, cx));
                        }
                        if let Some(pw) = pr.password {
                            this.proxy_pass_input
                                .update(cx, |i, cx| i.set_value(pw, cx));
                        }
                    }
                    this.jump_host_profile_id = p
                        .jump_hosts
                        .as_ref()
                        .and_then(|jh| jh.first())
                        .and_then(|first| first.profile_id.clone());
                }
                cx.notify();
            },
        );

        Self {
            editing_id,
            active_tab: ProfileTab::Basic,
            groups: Vec::new(),
            keys: Vec::new(),
            all_profiles: Vec::new(),
            name_input: make_input("My Server", "", false, cx),
            host_input: make_input("192.168.1.10 or example.com", "", false, cx),
            port_input: make_input("22", "22", false, cx),
            username_input: make_input("root", "root", false, cx),
            selected_group_id: None,
            auth_method: AuthMethod::Password,
            password_input: make_input("SSH password", "", true, cx),
            selected_key_id: None,
            color: "#3b82f6".to_string(),
            desc_input: make_input("Optional notes", "", false, cx),
            working_dir_input: make_input("/var/www/app", "", false, cx),
            command_input: make_input("tmux attach || tmux", "", false, cx),
            keep_alive: true,
            compression: false,
            env_editor: cx.new(|cx| EnvVarEditor::new(None, cx)),
            proxy_type: None,
            proxy_host_input: make_input("127.0.0.1", "", false, cx),
            proxy_port_input: make_input("1080", "1080", false, cx),
            proxy_user_input: make_input("Optional", "", false, cx),
            proxy_pass_input: make_input("Optional", "", true, cx),
            jump_host_profile_id: None,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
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

        let editing_id = self.editing_id.clone();
        let selected_group_id = self.selected_group_id.clone();
        let auth_method = self.auth_method.clone();
        let keep_alive = self.keep_alive;
        let compression = self.compression;
        let color = self.color.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        tokio_rt.spawn_to_gpui(
            cx,
            async move {
                if let Some(id) = editing_id {
                    let req = UpdateSSHProfileRequest {
                        name: Some(name),
                        host: Some(host),
                        port: Some(port),
                        username: Some(username),
                        group_id: Some(selected_group_id),
                        auth_method: Some(auth_method),
                        auth_data: Some(auth_data),
                        timeout: None,
                        keep_alive: Some(keep_alive),
                        compression: Some(compression),
                        proxy: Some(proxy),
                        jump_hosts: Some(jump_hosts),
                        color: Some(Some(color)),
                        description: Some((!desc.is_empty()).then_some(desc)),
                        command: Some((!cmd.is_empty()).then_some(cmd)),
                        working_dir: Some((!wd.is_empty()).then_some(wd)),
                        env: Some(env),
                    };
                    app_state
                        .ssh_service
                        .update_ssh_profile(&id, req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                } else {
                    let req = CreateSSHProfileRequest {
                        name,
                        host,
                        port: Some(port),
                        username,
                        group_id: selected_group_id,
                        auth_method,
                        auth_data,
                        timeout: Some(30),
                        keep_alive: Some(keep_alive),
                        compression: Some(compression),
                        proxy,
                        jump_hosts,
                        color: Some(color),
                        description: (!desc.is_empty()).then_some(desc),
                        command: (!cmd.is_empty()).then_some(cmd),
                        working_dir: (!wd.is_empty()).then_some(wd),
                        env,
                    };
                    app_state
                        .ssh_service
                        .create_ssh_profile(req)
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            },
            |_this, res, cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.bump_ssh_rev(cx);
                        s.push_toast(ToastKind::Success, "SSH profile saved", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Error,
                            format!("Failed to save profile: {err}"),
                            cx,
                        );
                    });
                }
            },
        );
    }
}

impl Focusable for SshProfileModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for SshProfileModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let title = if self.editing_id.is_some() {
            "Edit SSH Profile"
        } else {
            "Create SSH Profile"
        };

        let tabs_bar = div()
            .pb_2()
            .border_b_1()
            .border_color(c.border_subtle)
            .child(
                Tabs::pill().items(
                    [
                        (ProfileTab::Basic, "Basic"),
                        (ProfileTab::Terminal, "Terminal"),
                        (ProfileTab::Network, "Network & Proxy"),
                    ]
                    .into_iter()
                    .map(|(tab, text)| {
                        let ent = cx.entity().clone();
                        TabItem::new(format!("ssh-tab-{text}"), text)
                            .active(self.active_tab == tab)
                            .on_click(move |_, cx| {
                                ent.update(cx, |this, cx| {
                                    this.active_tab = tab;
                                    cx.notify();
                                });
                            })
                    }),
                ),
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
