// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{
    confirm_delete_button, empty_state, icon, parse_hex_color, select_field, Badge, Button,
    Drawer, DrawerPosition, SelectOption, TextInput, TextInputAction,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Styled,
    Window,
};
use kerminal_core::models::saved_command::{SavedCommand, SavedCommandGroup};
use kerminal_core::models::terminal::WriteTerminalRequest;

/// Right slide-over drawer for Saved Commands.
pub struct SavedCommandDrawer {
    search_input: Entity<TextInput>,
    commands: Vec<SavedCommand>,
    groups: Vec<SavedCommandGroup>,
    selected_group_id: Option<String>,
    favorites_only: bool,
    pending_delete_id: Option<String>,
}

impl SavedCommandDrawer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |this, _, cx| {
            this.reload(cx);
        })
        .detach();

        let entity = cx.entity().clone();
        let search_input = cx.new(|cx| {
            TextInput::new("Search commands...", cx)
                .compact()
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Changed => {
                        entity.update(cx, |_, cx| cx.notify());
                    }
                    TextInputAction::Escape => {
                        app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
                    }
                    _ => {}
                })
        });

        let mut drawer = Self {
            search_input,
            commands: Vec::new(),
            groups: Vec::new(),
            selected_group_id: None,
            favorites_only: false,
            pending_delete_id: None,
        };
        drawer.reload(cx);
        drawer
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let cmds = app_state
                .saved_command_service
                .get_commands()
                .await
                .unwrap_or_default();
            let grps = app_state
                .saved_command_service
                .get_groups()
                .await
                .unwrap_or_default();
            let _ = tx.send((cmds, grps)).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok((cmds, grps)) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.commands = cmds;
                this.groups = grps;
                cx.notify();
            });
        })
        .detach();
    }

    fn send_to_terminal(&mut self, cmd: &SavedCommand, execute: bool, cx: &mut Context<Self>) {
        let (tid_opt, app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (
                s.active_terminal_id.clone(),
                s.app_state.clone(),
                s.tokio_rt.clone(),
            )
        };
        let Some(tid) = tid_opt else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Warning,
                    "Open or select a terminal first",
                    cx,
                );
            });
            return;
        };

        let guard_enabled = app_store(cx).read(cx).settings.security_protection_enabled;
        let dangerous = guard_enabled
            && crate::security::split_lines_inclusive(&cmd.command)
                .any(|l| crate::security::detect_dangerous_command(l).is_some());
        // Dangerous commands are only inserted at the prompt, never auto-executed.
        let execute = execute && !dangerous;
        if dangerous {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Warning,
                    "Dangerous command inserted but not executed. Review and press Enter.",
                    cx,
                );
            });
        }
        let payload = if execute {
            format!("{}\n", cmd.command.trim_end_matches('\n'))
        } else if dangerous {
            cmd.command.replace(['\r', '\n'], " ")
        } else {
            cmd.command.clone()
        };
        let cmd_id = cmd.base.id.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .terminal_manager
                .write_to_terminal(WriteTerminalRequest {
                    terminal_id: tid,
                    data: payload,
                })
                .await
                .map_err(|e| e.to_string());
            if res.is_ok() {
                let _ = app_state.saved_command_service.increment_usage(&cmd_id).await;
            }
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| match res {
                Ok(()) => {
                    this.reload(cx);
                    if execute {
                        app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
                    }
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Send failed: {err}"), cx);
                    });
                }
            });
        })
        .detach();
    }

    fn toggle_favorite(&mut self, id: String, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state.saved_command_service.toggle_favorite(&id).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if rx.recv().await.is_ok() {
                let _ = this.update(cx, |this, cx| this.reload(cx));
            }
        })
        .detach();
    }

    fn delete_command(&mut self, id: String, cx: &mut Context<Self>) {
        self.pending_delete_id = None;
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .saved_command_service
                .delete_command(&id)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| match res {
                Ok(()) => {
                    this.reload(cx);
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Info, "Command deleted", cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                    });
                }
            });
        })
        .detach();
    }

    fn filtered_commands(&self, cx: &gpui::App) -> Vec<SavedCommand> {
        let q = self.search_input.read(cx).value().trim().to_lowercase();
        let mut list: Vec<SavedCommand> = self
            .commands
            .iter()
            .filter(|c| {
                if self.favorites_only && !c.is_favorite {
                    return false;
                }
                if let Some(gid) = &self.selected_group_id {
                    if c.group_id.as_deref() != Some(gid.as_str()) {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let in_name = c.name.to_lowercase().contains(&q);
                    let in_cmd = c.command.to_lowercase().contains(&q);
                    let in_desc = c
                        .description
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q);
                    return in_name || in_cmd || in_desc;
                }
                true
            })
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            b.is_favorite
                .cmp(&a.is_favorite)
                .then_with(|| b.usage_count.cmp(&a.usage_count))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        list
    }
}

impl Focusable for SavedCommandDrawer {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search_input.read(cx).focus_handle(cx)
    }
}

impl Render for SavedCommandDrawer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let entity = cx.entity().clone();
        let ent_fav = entity.clone();
        let ent_grp = entity.clone();
        let filtered = self.filtered_commands(cx);
        let pending_del = self.pending_delete_id.clone();

        let mut group_options = vec![SelectOption::new("", "All Groups")];
        for g in &self.groups {
            group_options.push(SelectOption::new(g.base.id.clone(), g.name.clone()));
        }
        let selected_group = self
            .selected_group_id
            .clone()
            .or_else(|| Some(String::new()));

        let filter_bar = div()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(c.border_subtle)
            .flex()
            .items_center()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(select_field(
                    "sc-group-filter",
                    group_options,
                    selected_group,
                    "All Groups",
                    Some("folder"),
                    true,
                    move |val, _, cx| {
                        ent_grp.update(cx, |this, cx| {
                            this.selected_group_id = if val.is_empty() { None } else { Some(val) };
                            cx.notify();
                        });
                    },
                )),
            )
            .child(
                Button::icon_only("sc-fav-filter", "star")
                    .active(self.favorites_only)
                    .on_click(move |_, cx| {
                        ent_fav.update(cx, |this, cx| {
                            this.favorites_only = !this.favorites_only;
                            cx.notify();
                        });
                    }),
            );

        let list = if self.commands.is_empty() {
            empty_state(
                "file-code",
                "No Saved Commands",
                "Save frequently used commands or scripts to run them in one click.",
                Some(
                    Button::new("sc-empty-add", "New Command")
                        .primary()
                        .icon("plus")
                        .on_click(|_, cx| {
                            app_store(cx).update(cx, |s, cx| {
                                s.open_saved_command_editor(None, cx);
                            });
                        })
                        .into_any_element(),
                ),
            )
            .into_any_element()
        } else if filtered.is_empty() {
            empty_state(
                "search",
                "No Matching Commands",
                "Try adjusting your search query or group filter.",
                None,
            )
            .into_any_element()
        } else {
            div()
                .p_3()
                .flex()
                .flex_col()
                .gap_2()
                .children(filtered.into_iter().map(|cmd| {
                    let cid_run = cmd.clone();
                    let cid_ins = cmd.clone();
                    let cid_fav = cmd.base.id.clone();
                    let cid_edit = cmd.base.id.clone();
                    let cid_del = cmd.base.id.clone();
                    let is_confirming = pending_del.as_deref() == Some(&cmd.base.id);
                    let group_dot = cmd
                        .group_id
                        .as_deref()
                        .and_then(|gid| self.groups.iter().find(|g| g.base.id == gid))
                        .and_then(|g| g.color.as_deref())
                        .and_then(parse_hex_color);

                    let ent_run = entity.clone();
                    let ent_ins = entity.clone();
                    let ent_fav_c = entity.clone();
                    let ent_del = entity.clone();

                    div()
                        .id(SharedString::from(format!("sc-item-{}", cmd.base.id)))
                        .p_2p5()
                        .rounded_lg()
                        .bg(c.bg_tertiary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .hover(|s| s.border_color(c.accent_border))
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .when_some(group_dot, |el, col| {
                                            el.child(
                                                div()
                                                    .w(px(8.0))
                                                    .h(px(8.0))
                                                    .rounded_full()
                                                    .bg(gpui::rgb(col)),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c.text_primary)
                                                .truncate()
                                                .child(cmd.name.clone()),
                                        )
                                        .when(cmd.usage_count > 0, |el| {
                                            el.child(Badge::new(format!("{}×", cmd.usage_count)))
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "sc-star-{}",
                                                    cmd.base.id
                                                )))
                                                .p_1()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(c.surface_hover))
                                                .child(icon(
                                                    if cmd.is_favorite { "star" } else { "star-off" },
                                                    13.0,
                                                    if cmd.is_favorite {
                                                        p.amber_text
                                                    } else {
                                                        c.text_dim
                                                    },
                                                ))
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    let id = cid_fav.clone();
                                                    ent_fav_c.update(cx, |this, cx| {
                                                        this.toggle_favorite(id, cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "sc-edit-{}",
                                                    cmd.base.id
                                                )))
                                                .p_1()
                                                .rounded_sm()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(c.surface_hover))
                                                .child(icon("pencil", 13.0, c.text_muted))
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    app_store(cx).update(cx, |s, cx| {
                                                        s.open_saved_command_editor(
                                                            Some(cid_edit.clone()),
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .child(confirm_delete_button(
                                            SharedString::from(format!("sc-del-{}", cmd.base.id)),
                                            is_confirming,
                                            move |_, cx| {
                                                let id = cid_del.clone();
                                                ent_del.update(cx, |this, cx| {
                                                    if is_confirming {
                                                        this.delete_command(id, cx);
                                                    } else {
                                                        this.pending_delete_id = Some(id);
                                                        cx.notify();
                                                    }
                                                });
                                            },
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1p5()
                                .rounded_md()
                                .bg(c.bg_primary)
                                .border_1()
                                .border_color(c.border_subtle)
                                .font_family("FiraCode Nerd Font")
                                .text_xs()
                                .text_color(c.accent)
                                .truncate()
                                .child(cmd.command.clone()),
                        )
                        .when_some(cmd.description.clone(), |el, d| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_dim)
                                    .truncate()
                                    .child(d),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_1p5()
                                .child(
                                    Button::new(
                                        SharedString::from(format!("sc-ins-{}", cmd.base.id)),
                                        "Insert",
                                    )
                                    .ghost()
                                    .icon("arrow-right")
                                    .on_click(move |_, cx| {
                                        let c = cid_ins.clone();
                                        ent_ins.update(cx, |this, cx| {
                                            this.send_to_terminal(&c, false, cx);
                                        });
                                    }),
                                )
                                .child(
                                    Button::new(
                                        SharedString::from(format!("sc-run-{}", cmd.base.id)),
                                        "Run",
                                    )
                                    .primary()
                                    .icon("play")
                                    .on_click(move |_, cx| {
                                        let c = cid_run.clone();
                                        ent_run.update(cx, |this, cx| {
                                            this.send_to_terminal(&c, true, cx);
                                        });
                                    }),
                                ),
                        )
                }))
                .into_any_element()
        };

        let body = div().flex().flex_col().child(filter_bar).child(list);

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                Button::new("sc-new-grp-btn", "New Group")
                    .icon("folder-plus")
                    .on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| {
                            s.open_saved_command_group_editor(None, cx);
                        });
                    }),
            )
            .child(
                Button::new("sc-new-cmd-btn", "New Command")
                    .primary()
                    .icon("plus")
                    .on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| {
                            s.open_saved_command_editor(None, cx);
                        });
                    }),
            );

        Drawer::new("Saved Commands", body)
            .position(DrawerPosition::Right)
            .icon("file-code")
            .header_action(self.search_input.clone())
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
            })
    }
}
