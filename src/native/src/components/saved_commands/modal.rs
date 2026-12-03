// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::ui::{
    field_label, form_field, select_field, Button, CodeEditor, ColorPicker, Modal, SelectOption,
    TextInput, TextInputAction,
};
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, Styled, Window,
};
use kerminal_core::models::saved_command::{
    CreateSavedCommandGroupRequest, CreateSavedCommandRequest, SavedCommandGroup,
    UpdateSavedCommandGroupRequest, UpdateSavedCommandRequest,
};

pub struct SavedCommandModal {
    editing_id: Option<String>,
    groups: Vec<SavedCommandGroup>,
    selected_group_id: Option<String>,
    name_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    tags_input: Entity<TextInput>,
    command_editor: Entity<CodeEditor>,
}

impl SavedCommandModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_saved_command_id.clone();
        let (existing, groups) = {
            let s = app_store(cx).read(cx);
            let existing = editing_id.as_ref().and_then(|id| {
                s.tokio_rt
                    .block_on(s.app_state.saved_command_service.get_command(id))
                    .ok()
            });
            let groups = s
                .tokio_rt
                .block_on(s.app_state.saved_command_service.get_groups())
                .unwrap_or_default();
            (existing, groups)
        };

        let name_val = existing.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        let desc_val = existing
            .as_ref()
            .and_then(|c| c.description.clone())
            .unwrap_or_default();
        let tags_val = existing
            .as_ref()
            .and_then(|c| c.tags.clone())
            .unwrap_or_default();
        let cmd_val = existing
            .as_ref()
            .map(|c| c.command.clone())
            .unwrap_or_default();
        let selected_group_id = existing.and_then(|c| c.group_id);

        let name_input = cx.new(|cx| {
            let mut t = TextInput::new("e.g. Tail Nginx Logs", cx).with_on_event(|a, _, cx| {
                if matches!(a, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            });
            t.set_value(name_val, cx);
            t
        });
        let desc_input = cx.new(|cx| {
            let mut t = TextInput::new("Optional description", cx);
            t.set_value(desc_val, cx);
            t
        });
        let tags_input = cx.new(|cx| {
            let mut t = TextInput::new("e.g. nginx, logs", cx);
            t.set_value(tags_val, cx);
            t
        });
        let ent_save = cx.entity().clone();
        let command_editor = cx.new(|cx| {
            CodeEditor::new(&cmd_val, "command.sh", cx).with_on_save(move |_, cx| {
                ent_save.update(cx, |this, cx| this.save(cx));
            })
        });

        Self {
            editing_id,
            groups,
            selected_group_id,
            name_input,
            desc_input,
            tags_input,
            command_editor,
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let command = self.command_editor.read(cx).content();
        if name.is_empty() || command.trim().is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Name and command are required", cx);
            });
            return;
        }
        let desc = self.desc_input.read(cx).value().trim().to_string();
        let tags = self.tags_input.read(cx).value().trim().to_string();
        let desc_opt = (!desc.is_empty()).then_some(desc);
        let tags_opt = (!tags.is_empty()).then_some(tags);
        let grp_opt = self.selected_group_id.clone();

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let editing_id = self.editing_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = if let Some(id) = editing_id {
                app_state
                    .saved_command_service
                    .update_command(
                        &id,
                        UpdateSavedCommandRequest {
                            name: Some(name),
                            description: desc_opt,
                            command: Some(command),
                            group_id: grp_opt,
                            tags: tags_opt,
                            is_favorite: None,
                        },
                    )
                    .await
                    .map(|_| ())
            } else {
                app_state
                    .saved_command_service
                    .create_command(CreateSavedCommandRequest {
                        name,
                        description: desc_opt,
                        command,
                        group_id: grp_opt,
                        tags: tags_opt,
                        is_favorite: Some(false),
                    })
                    .await
                    .map(|_| ())
            };
            let _ = tx.send(res.map_err(|e| e.to_string())).await;
        });

        cx.spawn(async move |_, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = cx.update(|cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Saved command updated", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Save failed: {err}"), cx);
                    });
                }
            });
        })
        .detach();
    }
}

impl Focusable for SavedCommandModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for SavedCommandModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.editing_id.is_some() {
            "Edit Saved Command"
        } else {
            "Create Saved Command"
        };
        let ent_grp = cx.entity().clone();
        let ent_save = cx.entity().clone();

        let mut group_options = vec![SelectOption::new("", "Ungrouped")];
        for g in &self.groups {
            group_options.push(SelectOption::new(g.base.id.clone(), g.name.clone()));
        }
        let selected_group = self
            .selected_group_id
            .clone()
            .or_else(|| Some(String::new()));

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Command Name *", self.name_input.clone()))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(form_field(
                        "Group",
                        select_field(
                            "sc-modal-group-sel",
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
                    )))
                    .child(div().flex_1().child(form_field("Tags", self.tags_input.clone()))),
            )
            .child(form_field("Description", self.desc_input.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label("Command / Script *"))
                    .child(
                        div()
                            .h(px(160.0))
                            .flex()
                            .flex_col()
                            .child(self.command_editor.clone()),
                    ),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("sc-m-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("sc-m-save", "Save Command")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        ent_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new(title, px(640.0), px(620.0), body)
            .icon("file-code")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}

pub struct SavedCommandGroupModal {
    editing_id: Option<String>,
    name_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    color: String,
}

impl SavedCommandGroupModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_saved_command_group_id.clone();
        let existing = editing_id.as_ref().and_then(|id| {
            let s = app_store(cx).read(cx);
            s.tokio_rt
                .block_on(s.app_state.saved_command_service.get_group(id))
                .ok()
        });

        let name_val = existing.as_ref().map(|g| g.name.clone()).unwrap_or_default();
        let desc_val = existing
            .as_ref()
            .and_then(|g| g.description.clone())
            .unwrap_or_default();
        let color = existing
            .and_then(|g| g.color)
            .unwrap_or_else(|| "#3b82f6".to_string());

        let name_input = cx.new(|cx| {
            let mut t = TextInput::new("Deployment", cx).with_on_event(|a, _, cx| {
                if matches!(a, TextInputAction::Escape) {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                }
            });
            t.set_value(name_val, cx);
            t
        });
        let desc_input = cx.new(|cx| {
            let mut t = TextInput::new("Optional description", cx);
            t.set_value(desc_val, cx);
            t
        });

        Self {
            editing_id,
            name_input,
            desc_input,
            color,
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Group name is required", cx);
            });
            return;
        }
        let desc = self.desc_input.read(cx).value().trim().to_string();
        let desc_opt = (!desc.is_empty()).then_some(desc);
        let color = self.color.clone();
        let editing_id = self.editing_id.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = if let Some(id) = editing_id {
                app_state
                    .saved_command_service
                    .update_group(
                        &id,
                        UpdateSavedCommandGroupRequest {
                            name: Some(name),
                            description: desc_opt,
                            color: Some(color),
                            icon: None,
                        },
                    )
                    .await
                    .map(|_| ())
            } else {
                app_state
                    .saved_command_service
                    .create_group(CreateSavedCommandGroupRequest {
                        name,
                        description: desc_opt,
                        color: Some(color),
                        icon: None,
                    })
                    .await
                    .map(|_| ())
            };
            let _ = tx.send(res.map_err(|e| e.to_string())).await;
        });

        cx.spawn(async move |_, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = cx.update(|cx| match res {
                Ok(()) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Command group saved", cx);
                        s.close_modal(cx);
                    });
                }
                Err(err) => {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Save failed: {err}"), cx);
                    });
                }
            });
        })
        .detach();
    }
}

impl Focusable for SavedCommandGroupModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.read(cx).focus_handle(cx)
    }
}

impl Render for SavedCommandGroupModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ent_color = cx.entity().clone();
        let ent_save = cx.entity().clone();
        let title = if self.editing_id.is_some() {
            "Edit Command Group"
        } else {
            "Create Command Group"
        };

        let body = div()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field("Group Name *", self.name_input.clone()))
            .child(form_field("Description", self.desc_input.clone()))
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
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .w_full()
            .child(Button::new("scg-cancel", "Cancel").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(
                Button::new("scg-save", "Save Group")
                    .primary()
                    .icon("save")
                    .on_click(move |_, cx| {
                        ent_save.update(cx, |this, cx| this.save(cx));
                    }),
            );

        Modal::new(title, px(440.0), px(460.0), body)
            .icon("folder-plus")
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
