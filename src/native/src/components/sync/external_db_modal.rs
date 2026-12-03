// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal, ToastKind};
use crate::ui::{
    alert_box, checkbox, form_field, select_field, AlertKind, Button, Modal, SelectOption,
    TextInput,
};
use gpui::{
    div, px, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::models::sync::external_db::{
    AddExternalDatabaseRequest, ConnectionDetails, DatabaseType, TestConnectionRequest,
    UpdateExternalDatabaseRequest,
};

pub struct ExternalDatabaseModal {
    editing_id: Option<String>,
    db_type: DatabaseType,
    ssl_enabled: bool,
    name_input: Entity<TextInput>,
    host_input: Entity<TextInput>,
    port_input: Entity<TextInput>,
    db_name_input: Entity<TextInput>,
    username_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    protocol_input: Entity<TextInput>,
    options_input: Entity<TextInput>,
    loading: bool,
    testing: bool,
    saving: bool,
    test_result: Option<Result<(), String>>,
    error: Option<String>,
}

impl ExternalDatabaseModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editing_id = app_store(cx).read(cx).editing_external_db_id.clone();
        let name_input = cx.new(|cx| TextInput::new("Production Sync DB", cx));
        let host_input = cx.new(|cx| TextInput::new("127.0.0.1", cx));
        let port_input = cx.new(|cx| {
            let mut inp = TextInput::new("3306", cx);
            inp.set_value("3306", cx);
            inp
        });
        let db_name_input = cx.new(|cx| TextInput::new("kerminal_sync", cx));
        let username_input = cx.new(|cx| TextInput::new("root", cx));
        let password_input = cx.new(|cx| TextInput::new("Password", cx).password(true));
        let protocol_input = cx.new(|cx| TextInput::new("Optional (e.g. mongodb+srv)", cx));
        let options_input = cx.new(|cx| TextInput::new("Optional (e.g. sslmode=require)", cx));

        let mut modal = Self {
            editing_id: editing_id.clone(),
            db_type: DatabaseType::MySQL,
            ssl_enabled: false,
            name_input,
            host_input,
            port_input,
            db_name_input,
            username_input,
            password_input,
            protocol_input,
            options_input,
            loading: editing_id.is_some(),
            testing: false,
            saving: false,
            test_result: None,
            error: None,
        };

        if let Some(id) = editing_id {
            modal.load_existing(id, cx);
        }
        modal
    }

    fn load_existing(&mut self, id: String, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .external_db_service
                .get_external_database_with_details(&id)
                .await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(details) => {
                        this.db_type = details.config.db_type;
                        this.ssl_enabled = details.connection_details.ssl_enabled;
                        this.name_input.update(cx, |i, cx| i.set_value(details.config.name, cx));
                        this.host_input
                            .update(cx, |i, cx| i.set_value(details.connection_details.host, cx));
                        this.port_input.update(cx, |i, cx| {
                            i.set_value(details.connection_details.port.to_string(), cx);
                        });
                        this.db_name_input.update(cx, |i, cx| {
                            i.set_value(details.connection_details.database_name, cx);
                        });
                        this.username_input.update(cx, |i, cx| {
                            i.set_value(details.connection_details.username, cx);
                        });
                        this.password_input.update(cx, |i, cx| {
                            i.set_value(details.connection_details.password, cx);
                        });
                        if let Some(proto) = details.connection_details.protocol {
                            this.protocol_input.update(cx, |i, cx| i.set_value(proto, cx));
                        }
                        if let Some(opts) = details.connection_details.options {
                            this.options_input.update(cx, |i, cx| i.set_value(opts, cx));
                        }
                    }
                    Err(err) => {
                        this.error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn default_port(db_type: &DatabaseType) -> &'static str {
        match db_type {
            DatabaseType::MySQL => "3306",
            DatabaseType::PostgreSQL => "5432",
            DatabaseType::MongoDB => "27017",
        }
    }

    fn collect_details(&self, cx: &gpui::App) -> Result<(String, ConnectionDetails), String> {
        let name = self.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return Err("Database name label is required.".into());
        }
        let host = self.host_input.read(cx).value().trim().to_string();
        if host.is_empty() {
            return Err("Host is required.".into());
        }
        let port_str = self.port_input.read(cx).value().trim().to_string();
        let port: u16 = if port_str.is_empty() {
            0
        } else {
            port_str
                .parse()
                .map_err(|_| "Port must be a valid number (0-65535).".to_string())?
        };
        let database_name = self.db_name_input.read(cx).value().trim().to_string();
        if database_name.is_empty() {
            return Err("Database name is required.".into());
        }
        let username = self.username_input.read(cx).value().trim().to_string();
        let password = self.password_input.read(cx).value().to_string();
        let protocol = {
            let v = self.protocol_input.read(cx).value().trim().to_string();
            (!v.is_empty()).then_some(v)
        };
        let options = {
            let v = self.options_input.read(cx).value().trim().to_string();
            (!v.is_empty()).then_some(v)
        };

        Ok((
            name,
            ConnectionDetails {
                host,
                port,
                username,
                password,
                database_name,
                ssl_enabled: self.ssl_enabled,
                ssl_cert: None,
                protocol,
                options,
            },
        ))
    }

    fn test_connection(&mut self, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let details = match self.collect_details(cx) {
            Ok((_, d)) => d,
            Err(err) => {
                self.error = Some(err);
                cx.notify();
                return;
            }
        };

        self.testing = true;
        self.error = None;
        self.test_result = None;
        cx.notify();

        let db_type = self.db_type.clone();
        let database_id = self.editing_id.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let req = TestConnectionRequest {
                db_type,
                connection_details: details,
                database_id,
            };
            let res = app_state
                .external_db_service
                .test_external_database_connection(req)
                .await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.testing = false;
                this.test_result = Some(res.map(|_| ()));
                cx.notify();
            });
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let (name, details) = match self.collect_details(cx) {
            Ok(v) => v,
            Err(err) => {
                self.error = Some(err);
                cx.notify();
                return;
            }
        };

        self.saving = true;
        self.error = None;
        cx.notify();

        let editing_id = self.editing_id.clone();
        let db_type = self.db_type.clone();
        let (app_state, tokio_rt, emitter) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone(), s.emitter.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = if let Some(id) = editing_id {
                app_state
                    .external_db_service
                    .update_external_database(
                        UpdateExternalDatabaseRequest {
                            id,
                            name: Some(name),
                            connection_details: Some(details),
                            auto_sync: None,
                            sync_interval_minutes: None,
                            conflict_resolution_strategy: None,
                        },
                        Some(emitter),
                    )
                    .await
                    .map(|_| ())
            } else {
                app_state
                    .external_db_service
                    .add_external_database(
                        AddExternalDatabaseRequest {
                            name,
                            db_type,
                            connection_details: details,
                            auto_sync: false,
                            sync_interval_minutes: 15,
                            conflict_resolution_strategy: "Manual".to_string(),
                        },
                        Some(emitter),
                    )
                    .await
                    .map(|_| ())
            };
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.saving = false;
                match res {
                    Ok(()) => {
                        let msg = if this.editing_id.is_some() {
                            "External database updated"
                        } else {
                            "External database added"
                        };
                        app_store(cx).update(cx, |s, cx| {
                            s.editing_external_db_id = None;
                            s.push_toast(ToastKind::Success, msg, cx);
                            s.open_modal(ActiveModal::SyncManager, cx);
                        });
                    }
                    Err(err) => {
                        this.error = Some(err);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        app_store(cx).update(cx, |s, cx| {
            s.editing_external_db_id = None;
            s.open_modal(ActiveModal::SyncManager, cx);
        });
    }
}

impl Focusable for ExternalDatabaseModal {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.name_input.focus_handle(cx)
    }
}

impl Render for ExternalDatabaseModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let is_edit = self.editing_id.is_some();

        let type_options = vec![
            SelectOption::new("mysql", "MySQL"),
            SelectOption::new("postgresql", "PostgreSQL"),
            SelectOption::new("mongodb", "MongoDB"),
        ];
        let selected_type = match self.db_type {
            DatabaseType::MySQL => "mysql",
            DatabaseType::PostgreSQL => "postgresql",
            DatabaseType::MongoDB => "mongodb",
        };

        let ent_type = entity.clone();
        let ent_ssl = entity.clone();
        let ent_test = entity.clone();
        let ent_save = entity.clone();
        let ent_cancel = entity.clone();
        let ent_close = entity;

        let body = div()
            .id("ext-db-form-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .children(
                self.error
                    .as_ref()
                    .map(|e| alert_box(AlertKind::Error, e.clone())),
            )
            .children(self.test_result.as_ref().map(|r| match r {
                Ok(()) => alert_box(AlertKind::Info, "Connection succeeded!".to_string()),
                Err(e) => alert_box(AlertKind::Error, format!("Connection failed: {e}")),
            }))
            .child(form_field("Display Name", self.name_input.clone()))
            .child(form_field(
                "Database Type",
                select_field(
                    "ext-db-type-sel",
                    type_options,
                    Some(selected_type.to_string()),
                    "Select type",
                    Some("database"),
                    !is_edit,
                    move |val, _, cx| {
                        ent_type.update(cx, |this, cx| {
                            this.db_type = match val.as_str() {
                                "postgresql" => DatabaseType::PostgreSQL,
                                "mongodb" => DatabaseType::MongoDB,
                                _ => DatabaseType::MySQL,
                            };
                            let def_port = Self::default_port(&this.db_type);
                            this.port_input.update(cx, |i, cx| i.set_value(def_port, cx));
                            cx.notify();
                        });
                    },
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_1().child(form_field("Host", self.host_input.clone())))
                    .child(div().w(px(120.0)).child(form_field("Port", self.port_input.clone()))),
            )
            .child(form_field("Database Name", self.db_name_input.clone()))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .child(form_field("Username", self.username_input.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(form_field("Password", self.password_input.clone())),
                    ),
            )
            .child(checkbox(
                "ext-db-ssl",
                "Enable SSL / TLS",
                self.ssl_enabled,
                move |_, cx| {
                    ent_ssl.update(cx, |this, cx| {
                        this.ssl_enabled = !this.ssl_enabled;
                        cx.notify();
                    });
                },
            ))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .child(form_field("Protocol (optional)", self.protocol_input.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(form_field("Options (optional)", self.options_input.clone())),
                    ),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                Button::new(
                    "ext-db-test",
                    if self.testing {
                        "Testing..."
                    } else {
                        "Test Connection"
                    },
                )
                .icon("plug")
                .on_click(move |_, cx| {
                    ent_test.update(cx, |this, cx| this.test_connection(cx));
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Button::new("ext-db-cancel", "Cancel").on_click(move |_, cx| {
                        ent_cancel.update(cx, |this, cx| this.cancel(cx));
                    }))
                    .child(
                        Button::new(
                            "ext-db-save",
                            if self.saving {
                                "Saving..."
                            } else if is_edit {
                                "Save Changes"
                            } else {
                                "Add Database"
                            },
                        )
                        .primary()
                        .on_click(move |_, cx| {
                            ent_save.update(cx, |this, cx| this.save(cx));
                        }),
                    ),
            );

        Modal::new(
            if is_edit {
                "Edit Sync Database"
            } else {
                "Add Sync Database"
            },
            px(560.0),
            px(560.0),
            body,
        )
        .icon("database")
        .fixed_height()
        .footer(footer)
        .on_close(move |_, cx| {
            ent_close.update(cx, |this, cx| this.cancel(cx));
        })
    }
}
