// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{Button, ColorPicker, EnvVarEditor, Modal, TextInput, TextInputAction};
use crate::workspace::workspace_store;
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    IntoElement, ParentElement, Render, Styled, Window,
};
use kerminal_core::models::terminal::profile::{
    CreateTerminalProfileRequest, UpdateTerminalProfileRequest,
};

/// Create / Edit Terminal Profile modal matching `TerminalProfileModal.vue`.
pub struct TerminalProfileModal {
    editing_id: Option<String>,
    name_input: Entity<TextInput>,
    shell_input: Entity<TextInput>,
    working_dir_input: Entity<TextInput>,
    command_input: Entity<TextInput>,
    color: String,
    env_editor: Entity<EnvVarEditor>,
}

impl TerminalProfileModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_terminal_profile_id.clone();
        let existing = editing_id.as_ref().and_then(|id| {
            workspace_store(cx)
                .read(cx)
                .profiles
                .iter()
                .find(|p| &p.id == id)
                .cloned()
        });

        let default_shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let entity = cx.entity().clone();

        let name_val = existing
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let shell_val = existing
            .as_ref()
            .map(|p| p.shell.clone())
            .unwrap_or(default_shell);
        let wd_val = existing
            .as_ref()
            .and_then(|p| p.working_dir.clone())
            .unwrap_or_default();
        let cmd_val = existing
            .as_ref()
            .and_then(|p| p.command.clone())
            .unwrap_or_default();
        let color = existing
            .as_ref()
            .and_then(|p| p.color.clone())
            .unwrap_or_else(|| "#3b82f6".to_string());
        let env_map = existing.and_then(|p| p.env);

        let name_input = cx.new(|cx| {
            let mut t = TextInput::new("My Terminal", cx).with_on_event(move |action, _, cx| {
                if matches!(action, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            });
            t.set_value(name_val, cx);
            t
        });
        let shell_input = cx.new(|cx| {
            let mut t = TextInput::new("/bin/bash or /bin/zsh", cx);
            t.set_value(shell_val, cx);
            t
        });
        let working_dir_input = cx.new(|cx| {
            let mut t = TextInput::new("/home/user/projects", cx);
            t.set_value(wd_val, cx);
            t
        });
        let command_input = cx.new(|cx| {
            let mut t = TextInput::new("e.g. fastfetch or ./start.sh", cx);
            t.set_value(cmd_val, cx);
            t
        });
        let env_editor = cx.new(|cx| EnvVarEditor::new(env_map, cx));
        let _ = entity;

        Self {
            editing_id,
            name_input,
            shell_input,
            working_dir_input,
            command_input,
            color,
            env_editor,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let shell = self.shell_input.read(cx).value().trim().to_string();
        let working_dir = self.working_dir_input.read(cx).value().trim().to_string();
        let command = self.command_input.read(cx).value().trim().to_string();
        let env = self.env_editor.read(cx).collect(cx);

        if name.len() < 3 || name.len() > 50 {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Error,
                    "Profile name must be between 3 and 50 characters",
                    cx,
                );
            });
            return;
        }
        if shell.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Shell path is required", cx);
            });
            return;
        }

        let res = if let Some(id) = &self.editing_id {
            let req = UpdateTerminalProfileRequest {
                name: Some(name),
                shell: Some(shell),
                working_dir: Some(working_dir),
                env,
                icon: None,
                color: Some(self.color.clone()),
                command: Some(command),
            };
            workspace_store(cx).update(cx, |w, cx| w.update_profile(id, req, cx))
        } else {
            let req = CreateTerminalProfileRequest {
                name,
                shell,
                working_dir: (!working_dir.is_empty()).then_some(working_dir),
                env,
                icon: None,
                color: Some(self.color.clone()),
                command: (!command.is_empty()).then_some(command),
            };
            workspace_store(cx).update(cx, |w, cx| w.create_profile(req, cx))
        };

        if let Err(err) = res {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, format!("Failed to save profile: {err}"), cx);
            });
            return;
        }

        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
    }
}

impl Focusable for TerminalProfileModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

fn field_label(text: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_SECONDARY))
        .child(text)
}

impl Render for TerminalProfileModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.editing_id.is_some() {
            "Edit Terminal Profile"
        } else {
            "Create Terminal Profile"
        };
        let entity_color = cx.entity().clone();
        let entity_save = cx.entity().clone();

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label("Profile Name *"))
                    .child(self.name_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label("Shell *"))
                    .child(self.shell_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label("Working Directory (Optional)"))
                    .child(self.working_dir_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label("Startup Command (Optional)"))
                    .child(self.command_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(field_label("Profile Color"))
                    .child(ColorPicker::new(self.color.clone(), move |hex, _, cx| {
                        entity_color.update(cx, |this, cx| {
                            this.color = hex;
                            cx.notify();
                        });
                    })),
            )
            .child(self.env_editor.clone());

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(
                Button::new("prof-modal-cancel", "Cancel")
                    .on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    }),
            )
            .child(
                Button::new(
                    "prof-modal-save",
                    if self.editing_id.is_some() {
                        "Update Profile"
                    } else {
                        "Create Profile"
                    },
                )
                .primary()
                .icon("save")
                .on_click(move |_, cx| {
                    entity_save.update(cx, |this, cx| this.save(cx));
                }),
            );

        Modal::new(title, px(520.0), px(620.0), body)
            .icon("terminal")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
