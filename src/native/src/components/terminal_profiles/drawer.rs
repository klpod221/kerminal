// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{
    icon, parse_hex_color, Badge, Button, Drawer, DrawerPosition, TextInput, TextInputAction,
};
use crate::workspace::workspace_store;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Styled,
    Window,
};
use kerminal_core::models::terminal::profile::TerminalProfile;

/// Left slide-over drawer for Terminal Profiles matching `TerminalProfileDrawer.vue`.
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
        let profiles = self.filtered_profiles(cx);
        let all_empty = workspace_store(cx).read(cx).profiles.is_empty();
        let query = self.search_input.read(cx).value().trim().to_string();
        let pending_del = self.pending_delete_id.clone();

        let body = if all_empty {
            div()
                .p_6()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .p_3()
                        .rounded_full()
                        .bg(rgb(BG_TERTIARY))
                        .child(icon("terminal", 24.0, rgb(TEXT_MUTED))),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("No Terminal Profiles"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("Create your first terminal profile to get started."),
                )
                .child(
                    Button::new("empty-new-prof", "Create Profile")
                        .primary()
                        .icon("plus")
                        .on_click(|_, cx| {
                            app_store(cx).update(cx, |s, cx| {
                                s.open_terminal_profile_editor(None, cx);
                            });
                        }),
                )
                .into_any_element()
        } else if profiles.is_empty() {
            div()
                .p_4()
                .m_4()
                .rounded_md()
                .border_1()
                .border_color(rgb(BORDER_GRAY_700))
                .text_xs()
                .text_color(rgb(TEXT_MUTED))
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
                        .unwrap_or(BLUE_400);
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
                        .bg(rgb(BG_TERTIARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .hover(|s| s.border_color(rgba(BORDER_ACCENT_HOVER_RGBA)))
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
                                .child(
                                    div()
                                        .w(px(10.0))
                                        .h(px(10.0))
                                        .rounded_full()
                                        .bg(rgb(dot_color)),
                                )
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
                                                        .text_color(rgb(TEXT_PRIMARY))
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
                                                .text_color(rgb(TEXT_DIM))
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
                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                        .child(icon(
                                            if is_def { "star" } else { "star-off" },
                                            13.0,
                                            if is_def {
                                                rgb(AMBER_TEXT)
                                            } else {
                                                rgb(TEXT_DIM)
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
                                        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
                                        .child(icon("pencil", 13.0, rgb(TEXT_MUTED)))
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
                                .child(
                                    div()
                                        .id(SharedString::from(format!("prof-del-{}", prof.id)))
                                        .px_1p5()
                                        .py_1()
                                        .rounded_sm()
                                        .when(is_confirming_del, |el| el.bg(rgba(0xef444433)))
                                        .hover(|s| s.bg(rgba(0xef444422)))
                                        .child(if is_confirming_del {
                                            div()
                                                .text_xs()
                                                .text_color(rgb(ROSE_TEXT))
                                                .child("Confirm?")
                                                .into_any_element()
                                        } else {
                                            icon("trash-2", 13.0, rgb(ROSE_TEXT)).into_any_element()
                                        })
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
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
                                            cx.stop_propagation();
                                        }),
                                ),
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
