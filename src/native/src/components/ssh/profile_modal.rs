// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{Button, ColorPicker, EnvVarEditor, Modal, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Styled,
    Window,
};
use kerminal_core::models::ssh::profile::{AuthMethod, JumpHostConfig, ProxyConfig, ProxyType};
use kerminal_core::models::ssh::{
    AuthData, CreateSSHProfileRequest, SSHGroup, SSHKey, SSHProfile, UpdateSSHProfileRequest,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProfileTab {
    Basic,
    Terminal,
    Network,
}

/// 3-tab SSH Profile Create/Edit modal matching `SSHProfileModal.vue`.
pub struct SshProfileModal {
    editing_id: Option<String>,
    active_tab: ProfileTab,
    groups: Vec<SSHGroup>,
    keys: Vec<SSHKey>,
    all_profiles: Vec<SSHProfile>,

    // Basic
    name_input: Entity<TextInput>,
    host_input: Entity<TextInput>,
    port_input: Entity<TextInput>,
    username_input: Entity<TextInput>,
    selected_group_id: Option<String>,
    auth_method: AuthMethod,
    password_input: Entity<TextInput>,
    selected_key_id: Option<String>,
    color: String,
    desc_input: Entity<TextInput>,

    // Terminal
    working_dir_input: Entity<TextInput>,
    command_input: Entity<TextInput>,
    keep_alive: bool,
    compression: bool,
    env_editor: Entity<EnvVarEditor>,

    // Network
    proxy_type: Option<ProxyType>,
    proxy_host_input: Entity<TextInput>,
    proxy_port_input: Entity<TextInput>,
    proxy_user_input: Entity<TextInput>,
    proxy_pass_input: Entity<TextInput>,
    jump_host_profile_id: Option<String>,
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

        let name_val = existing.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let host_val = existing.as_ref().map(|p| p.host.clone()).unwrap_or_default();
        let port_val = existing
            .as_ref()
            .map(|p| p.port.to_string())
            .unwrap_or_else(|| "22".to_string());
        let user_val = existing
            .as_ref()
            .map(|p| p.username.clone())
            .unwrap_or_else(|| "root".to_string());
        let selected_group_id = existing.as_ref().and_then(|p| p.group_id.clone());
        let auth_method = existing
            .as_ref()
            .map(|p| p.auth_method.clone())
            .unwrap_or(AuthMethod::Password);
        let (pw_val, key_id) = match existing.as_ref().map(|p| &p.auth_data) {
            Some(AuthData::Password { password }) => (password.clone(), None),
            Some(AuthData::KeyReference { key_id }) => (String::new(), Some(key_id.clone())),
            _ => (String::new(), keys.first().map(|k| k.base.id.clone())),
        };
        let color = existing
            .as_ref()
            .and_then(|p| p.color.clone())
            .unwrap_or_else(|| "#3b82f6".to_string());
        let desc_val = existing
            .as_ref()
            .and_then(|p| p.description.clone())
            .unwrap_or_default();

        let wd_val = existing
            .as_ref()
            .and_then(|p| p.working_dir.clone())
            .unwrap_or_default();
        let cmd_val = existing
            .as_ref()
            .and_then(|p| p.command.clone())
            .unwrap_or_default();
        let keep_alive = existing.as_ref().map(|p| p.keep_alive).unwrap_or(true);
        let compression = existing.as_ref().map(|p| p.compression).unwrap_or(false);
        let env_map = existing.as_ref().and_then(|p| p.env.clone());

        let proxy = existing.as_ref().and_then(|p| p.proxy.clone());
        let proxy_type = proxy.as_ref().map(|pr| pr.proxy_type.clone());
        let proxy_host_val = proxy.as_ref().map(|pr| pr.host.clone()).unwrap_or_default();
        let proxy_port_val = proxy
            .as_ref()
            .map(|pr| pr.port.to_string())
            .unwrap_or_else(|| "1080".to_string());
        let proxy_user_val = proxy
            .as_ref()
            .and_then(|pr| pr.username.clone())
            .unwrap_or_default();
        let proxy_pass_val = proxy
            .as_ref()
            .and_then(|pr| pr.password.clone())
            .unwrap_or_default();

        let jump_host_profile_id = existing
            .as_ref()
            .and_then(|p| p.jump_hosts.as_ref())
            .and_then(|jh| jh.first())
            .and_then(|first| first.profile_id.clone());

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

        let name_input = make_input("My Server", name_val, false, cx);
        let host_input = make_input("192.168.1.10 or example.com", host_val, false, cx);
        let port_input = make_input("22", port_val, false, cx);
        let username_input = make_input("root", user_val, false, cx);
        let password_input = make_input("SSH password", pw_val, true, cx);
        let desc_input = make_input("Optional notes", desc_val, false, cx);
        let working_dir_input = make_input("/var/www/app", wd_val, false, cx);
        let command_input = make_input("tmux attach || tmux", cmd_val, false, cx);
        let env_editor = cx.new(|cx| EnvVarEditor::new(env_map, cx));

        let proxy_host_input = make_input("127.0.0.1", proxy_host_val, false, cx);
        let proxy_port_input = make_input("1080", proxy_port_val, false, cx);
        let proxy_user_input = make_input("Optional", proxy_user_val, false, cx);
        let proxy_pass_input = make_input("Optional", proxy_pass_val, true, cx);

        Self {
            editing_id,
            active_tab: ProfileTab::Basic,
            groups,
            keys,
            all_profiles,
            name_input,
            host_input,
            port_input,
            username_input,
            selected_group_id,
            auth_method,
            password_input,
            selected_key_id: key_id,
            color,
            desc_input,
            working_dir_input,
            command_input,
            keep_alive,
            compression,
            env_editor,
            proxy_type,
            proxy_host_input,
            proxy_port_input,
            proxy_user_input,
            proxy_pass_input,
            jump_host_profile_id,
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

        let proxy = if let Some(pt) = &self.proxy_type {
            let ph = self.proxy_host_input.read(cx).value().trim().to_string();
            let pp: u16 = self
                .proxy_port_input
                .read(cx)
                .value()
                .trim()
                .parse()
                .unwrap_or(1080);
            if ph.is_empty() {
                None
            } else {
                let pu = self.proxy_user_input.read(cx).value().trim().to_string();
                let pw = self.proxy_pass_input.read(cx).value().to_string();
                Some(ProxyConfig {
                    proxy_type: pt.clone(),
                    host: ph,
                    port: pp,
                    username: (!pu.is_empty()).then_some(pu),
                    password: (!pw.is_empty()).then_some(pw),
                })
            }
        } else {
            None
        };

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

fn label(text: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_SECONDARY))
        .child(text)
}

fn chip(
    id: impl Into<SharedString>,
    text: impl Into<String>,
    selected: bool,
    on_click: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .px_2p5()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .bg(if selected {
            rgba(BLUE_500_20)
        } else {
            rgb(BG_SECONDARY)
        })
        .border_1()
        .border_color(if selected {
            rgba(BORDER_ACCENT_ACTIVE_RGBA)
        } else {
            rgba(ZINC_700_60)
        })
        .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
        .text_xs()
        .text_color(if selected {
            rgb(TEXT_PRIMARY)
        } else {
            rgb(TEXT_MUTED)
        })
        .child(text.into())
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_click(window, cx);
            cx.stop_propagation();
        })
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
            ProfileTab::Basic => {
                let ent_pw = cx.entity().clone();
                let ent_key = cx.entity().clone();
                let ent_color = cx.entity().clone();
                let ent_grp_none = cx.entity().clone();

                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label("Profile Name *"))
                            .child(self.name_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(label("Host *"))
                                    .child(self.host_input.clone()),
                            )
                            .child(
                                div()
                                    .w(px(90.0))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(label("Port *"))
                                    .child(self.port_input.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label("Username *"))
                            .child(self.username_input.clone()),
                    )
                    .when(!self.groups.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(label("Group"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap_1p5()
                                        .child(chip(
                                            "grp-none",
                                            "Ungrouped",
                                            self.selected_group_id.is_none(),
                                            move |_, cx| {
                                                ent_grp_none.update(cx, |this, cx| {
                                                    this.selected_group_id = None;
                                                    cx.notify();
                                                });
                                            },
                                        ))
                                        .children(self.groups.iter().map(|g| {
                                            let gid = g.base.id.clone();
                                            let sel =
                                                self.selected_group_id.as_deref() == Some(&gid);
                                            let ent = cx.entity().clone();
                                            chip(
                                                format!("grp-opt-{gid}"),
                                                g.name.clone(),
                                                sel,
                                                move |_, cx| {
                                                    ent.update(cx, |this, cx| {
                                                        this.selected_group_id = Some(gid.clone());
                                                        cx.notify();
                                                    });
                                                },
                                            )
                                        })),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(label("Authentication"))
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
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(label("Password"))
                                .child(self.password_input.clone()),
                        )
                    })
                    .when(self.auth_method == AuthMethod::KeyReference, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(label("Select SSH Key"))
                                .child(if self.keys.is_empty() {
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .child("No SSH keys found. Add one in SSH Key Manager.")
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap_1p5()
                                        .children(self.keys.iter().map(|k| {
                                            let kid = k.base.id.clone();
                                            let sel =
                                                self.selected_key_id.as_deref() == Some(&kid);
                                            let ent = cx.entity().clone();
                                            chip(
                                                format!("key-opt-{kid}"),
                                                k.name.clone(),
                                                sel,
                                                move |_, cx| {
                                                    ent.update(cx, |this, cx| {
                                                        this.selected_key_id = Some(kid.clone());
                                                        cx.notify();
                                                    });
                                                },
                                            )
                                        }))
                                        .into_any_element()
                                }),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(label("Color"))
                            .child(ColorPicker::new(self.color.clone(), move |hex, _, cx| {
                                ent_color.update(cx, |this, cx| {
                                    this.color = hex;
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label("Description"))
                            .child(self.desc_input.clone()),
                    )
                    .into_any_element()
            }
            ProfileTab::Terminal => {
                let ent_ka = cx.entity().clone();
                let ent_comp = cx.entity().clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label("Working Directory"))
                            .child(self.working_dir_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(label("Startup Command"))
                            .child(self.command_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(chip(
                                "ssh-keep-alive",
                                if self.keep_alive {
                                    "Keep Alive: ON"
                                } else {
                                    "Keep Alive: OFF"
                                },
                                self.keep_alive,
                                move |_, cx| {
                                    ent_ka.update(cx, |this, cx| {
                                        this.keep_alive = !this.keep_alive;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(chip(
                                "ssh-compression",
                                if self.compression {
                                    "Compression: ON"
                                } else {
                                    "Compression: OFF"
                                },
                                self.compression,
                                move |_, cx| {
                                    ent_comp.update(cx, |this, cx| {
                                        this.compression = !this.compression;
                                        cx.notify();
                                    });
                                },
                            )),
                    )
                    .child(self.env_editor.clone())
                    .into_any_element()
            }
            ProfileTab::Network => {
                let ent_pnone = cx.entity().clone();
                let ent_phttp = cx.entity().clone();
                let ent_ps5 = cx.entity().clone();
                let ent_ps4 = cx.entity().clone();
                let ent_jnone = cx.entity().clone();

                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(label("Proxy"))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1p5()
                                    .child(chip(
                                        "proxy-none",
                                        "None",
                                        self.proxy_type.is_none(),
                                        move |_, cx| {
                                            ent_pnone.update(cx, |this, cx| {
                                                this.proxy_type = None;
                                                cx.notify();
                                            });
                                        },
                                    ))
                                    .child(chip(
                                        "proxy-http",
                                        "HTTP",
                                        self.proxy_type == Some(ProxyType::Http),
                                        move |_, cx| {
                                            ent_phttp.update(cx, |this, cx| {
                                                this.proxy_type = Some(ProxyType::Http);
                                                cx.notify();
                                            });
                                        },
                                    ))
                                    .child(chip(
                                        "proxy-s5",
                                        "SOCKS5",
                                        self.proxy_type == Some(ProxyType::Socks5),
                                        move |_, cx| {
                                            ent_ps5.update(cx, |this, cx| {
                                                this.proxy_type = Some(ProxyType::Socks5);
                                                cx.notify();
                                            });
                                        },
                                    ))
                                    .child(chip(
                                        "proxy-s4",
                                        "SOCKS4",
                                        self.proxy_type == Some(ProxyType::Socks4),
                                        move |_, cx| {
                                            ent_ps4.update(cx, |this, cx| {
                                                this.proxy_type = Some(ProxyType::Socks4);
                                                cx.notify();
                                            });
                                        },
                                    )),
                            ),
                    )
                    .when(self.proxy_type.is_some(), |el| {
                        el.child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(label("Proxy Host"))
                                        .child(self.proxy_host_input.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(90.0))
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(label("Proxy Port"))
                                        .child(self.proxy_port_input.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(label("Proxy Username"))
                                        .child(self.proxy_user_input.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(label("Proxy Password"))
                                        .child(self.proxy_pass_input.clone()),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(label("Jump Host (ProxyJump)"))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1p5()
                                    .child(chip(
                                        "jump-none",
                                        "Direct (None)",
                                        self.jump_host_profile_id.is_none(),
                                        move |_, cx| {
                                            ent_jnone.update(cx, |this, cx| {
                                                this.jump_host_profile_id = None;
                                                cx.notify();
                                            });
                                        },
                                    ))
                                    .children(
                                        self.all_profiles
                                            .iter()
                                            .filter(|p| {
                                                self.editing_id.as_deref() != Some(&p.base.id)
                                            })
                                            .map(|p| {
                                                let pid = p.base.id.clone();
                                                let sel = self.jump_host_profile_id.as_deref()
                                                    == Some(&pid);
                                                let ent = cx.entity().clone();
                                                chip(
                                                    format!("jump-{pid}"),
                                                    p.display_name(),
                                                    sel,
                                                    move |_, cx| {
                                                        ent.update(cx, |this, cx| {
                                                            this.jump_host_profile_id =
                                                                Some(pid.clone());
                                                            cx.notify();
                                                        });
                                                    },
                                                )
                                            }),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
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
