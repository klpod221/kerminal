// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{
    confirm_delete_button, empty_state, icon, parse_hex_color, Badge, Button, Drawer,
    DrawerPosition, TextInput, TextInputAction,
};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Styled,
    Window,
};
use kerminal_core::models::terminal::profile::TerminalProfile;

/// Left slide-over drawer for Terminal Profiles.
pub struct TerminalProfileDrawer {
    search_input: Entity<TextInput>,
    pending_delete_id: Option<String>,
}

impl TerminalProfileDrawer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let ws = workspace_store(cx);
        cx.observe(&ws, |_, _, cx| cx.notify()).detach();

        let entity = cx.entity().clone();
        let search_input = cx.new(|cx| {
            TextInput::new("Search profiles...", cx)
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

        Self {
            search_input,
            pending_delete_id: None,
        }
    }

    fn filtered_profiles(&self, cx: &gpui::App) -> Vec<TerminalProfile> {
        let query = self.search_input.read(cx).value().trim().to_lowercase();
        let mut list = workspace_store(cx).read(cx).profiles.clone();
        if !query.is_empty() {
            list.retain(|p| {
                p.name.to_lowercase().contains(&query) || p.shell.to_lowercase().contains(&query)
            });
        }
        list.sort_by(|a, b| match (a.is_default, b.is_default) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
        list
    }
}

impl Focusable for TerminalProfileDrawer {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search_input.read(cx).focus_handle(cx)
    }
}

impl Render for TerminalProfileDrawer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let profiles = self.filtered_profiles(cx);
        let all_empty = workspace_store(cx).read(cx).profiles.is_empty();
        let query = self.search_input.read(cx).value().trim().to_string();
        let pending_del = self.pending_delete_id.clone();

        let body = if all_empty {
            empty_state(
                "terminal",
                "No Terminal Profiles",
                "Create your first terminal profile to get started.",
                Some(
                    Button::new("empty-new-prof", "Create Profile")
                        .primary()
                        .icon("plus")
                        .on_click(|_, cx| {
                            app_store(cx).update(cx, |s, cx| {
                                s.open_terminal_profile_editor(None, cx);
                            });
                        })
                        .into_any_element(),
                ),
            )
            .into_any_element()
        } else if profiles.is_empty() {
            div()
                .p_4()
                .m_4()
                .rounded_md()
                .border_1()
                .border_color(c.border_strong)
                .text_xs()
                .text_color(c.text_muted)
                .child(format!("No profiles found matching \"{query}\""))
                .into_any_element()
        } else {
            div()
                .p_3()
                .flex()
                .flex_col()
                .gap_2()
                .children(profiles.into_iter().map(|prof| {
                    let dot_color = prof
                        .color
                        .as_deref()
                        .and_then(parse_hex_color)
                        .map(gpui::rgb)
                        .unwrap_or(c.accent);
                    let prof_launch = prof.clone();
                    let prof_id_star = prof.id.clone();
                    let is_def = prof.is_default;
                    let prof_id_edit = prof.id.clone();
                    let prof_id_del = prof.id.clone();
                    let is_confirming_del = pending_del.as_deref() == Some(&prof.id);
                    let entity_del = cx.entity().clone();

                    div()
                        .id(SharedString::from(format!("prof-item-{}", prof.id)))
                        .p_2p5()
                        .rounded_md()
                        .bg(c.bg_tertiary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .hover(|s| s.border_color(c.accent_border))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            workspace_store(cx).update(cx, |w, cx| {
                                w.add_tab(None, Some(prof_launch.clone()), cx);
                            });
                            app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .min_w_0()
                                .child(icon("terminal", 14.0, dot_color))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(c.text_primary)
                                                        .truncate()
                                                        .child(prof.name.clone()),
                                                )
                                                .when(is_def, |el| {
                                                    el.child(Badge::new("Default").accent())
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(c.text_dim)
                                                .truncate()
                                                .child(prof.shell.clone()),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("prof-star-{}", prof.id)))
                                        .p_1()
                                        .rounded_sm()
                                        .hover(|s| s.bg(c.surface_hover))
                                        .child(icon(
                                            if is_def { "star" } else { "star-off" },
                                            13.0,
                                            if is_def {
                                                p.amber_text
                                            } else {
                                                c.text_dim
                                            },
                                        ))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            workspace_store(cx).update(cx, |w, cx| {
                                                w.toggle_default_profile(&prof_id_star, is_def, cx);
                                            });
                                            cx.stop_propagation();
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("prof-edit-{}", prof.id)))
                                        .p_1()
                                        .rounded_sm()
                                        .hover(|s| s.bg(c.surface_hover))
                                        .child(icon("pencil", 13.0, c.text_muted))
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.open_terminal_profile_editor(
                                                    Some(prof_id_edit.clone()),
                                                    cx,
                                                );
                                            });
                                            cx.stop_propagation();
                                        }),
                                )
                                .child(confirm_delete_button(
                                    SharedString::from(format!("prof-del-{}", prof.id)),
                                    is_confirming_del,
                                    move |_, cx| {
                                        if is_confirming_del {
                                            workspace_store(cx).update(cx, |w, cx| {
                                                w.delete_profile(&prof_id_del, cx);
                                            });
                                            entity_del.update(cx, |this, cx| {
                                                this.pending_delete_id = None;
                                                cx.notify();
                                            });
                                        } else {
                                            let id_copy = prof_id_del.clone();
                                            entity_del.update(cx, |this, cx| {
                                                this.pending_delete_id = Some(id_copy);
                                                cx.notify();
                                            });
                                        }
                                    },
                                )),
                        )
                }))
                .into_any_element()
        };

        Drawer::new("Terminal Profiles", body)
            .position(DrawerPosition::Left)
            .icon("terminal")
            .header_action(self.search_input.clone())
            .footer(
                div().flex().justify_end().w_full().child(
                    Button::new("new-term-profile-btn", "New Profile")
                        .primary()
                        .icon("plus")
                        .on_click(|_, cx| {
                            app_store(cx).update(cx, |s, cx| {
                                s.open_terminal_profile_editor(None, cx);
                            });
                        }),
                ),
            )
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_drawer(cx));
            })
    }
}
