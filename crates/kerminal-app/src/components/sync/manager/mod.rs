// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveModal, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    alert_box, checkbox, confirm_delete_button, empty_state, form_field, icon, select_field,
    AlertKind, Badge, Button, SelectOption, TextInput,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::models::auth::{Device, DeviceType};
use kerminal_core::models::sync::conflict::ConflictResolution;
use kerminal_core::models::sync::external_db::ExternalDatabaseConfig;
use kerminal_core::models::sync::log::{SyncDirection as LogSyncDirection, SyncLog, SyncStatus};
use kerminal_core::models::sync::settings::UpdateSyncSettingsRequest;
use std::collections::HashMap;

mod databases;
mod devices;
mod logs;
mod settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SyncTab {
    Databases,
    Settings,
    Devices,
    Logs,
}

pub struct SyncManagerModal {
    active_tab: SyncTab,
    loading: bool,
    syncing_db_id: Option<String>,
    error: Option<String>,

    // Databases tab
    databases: Vec<ExternalDatabaseConfig>,
    connected_map: HashMap<String, bool>,
    pending_delete_id: Option<String>,

    // Settings tab
    sync_active: bool,
    auto_sync_enabled: bool,
    interval_input: Entity<TextInput>,
    sync_direction: String,
    conflict_strategy: String,
    saving_settings: bool,

    // Devices tab
    current_device: Option<Device>,
    devices: Vec<Device>,
    device_name_input: Entity<TextInput>,
    saving_device: bool,

    // Logs & Conflicts tab
    selected_log_db_id: Option<String>,
    logs: Vec<SyncLog>,
    conflicts: Vec<ConflictResolution>,
}

impl SyncManagerModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let interval_input = cx.new(|cx| {
            let mut inp = TextInput::new("15", cx);
            inp.set_value("15", cx);
            inp
        });
        let device_name_input = cx.new(|cx| TextInput::new("My Workstation", cx));

        let mut modal = Self {
            active_tab: SyncTab::Databases,
            loading: true,
            syncing_db_id: None,
            error: None,
            databases: Vec::new(),
            connected_map: HashMap::new(),
            pending_delete_id: None,
            sync_active: false,
            auto_sync_enabled: false,
            interval_input,
            sync_direction: "Both".to_string(),
            conflict_strategy: "Manual".to_string(),
            saving_settings: false,
            current_device: None,
            devices: Vec::new(),
            device_name_input,
            saving_device: false,
            selected_log_db_id: None,
            logs: Vec::new(),
            conflicts: Vec::new(),
        };
        modal.refresh_all(cx);
        modal
    }

    fn refresh_all(&mut self, cx: &mut Context<Self>) {
        self.refresh_all_with_error_clear(true, cx);
    }

    fn refresh_all_with_error_clear(&mut self, clear_error: bool, cx: &mut Context<Self>) {
        self.loading = true;
        if clear_error {
            self.error = None;
        }
        cx.notify();

        let selected_log_db = self.selected_log_db_id.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);

        tokio_rt.spawn(async move {
            let databases = app_state
                .external_db_service
                .get_external_databases()
                .await
                .unwrap_or_default();

            let mut connected_map = HashMap::new();
            for db in &databases {
                let st = app_state.sync_service.get_status(&db.base.id).await;
                let conn = st.map(|s| s.is_connected).unwrap_or(false);
                connected_map.insert(db.base.id.clone(), conn);
            }

            let log_db_id = selected_log_db.or_else(|| databases.first().map(|d| d.base.id.clone()));

            let db_service = app_state.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let guard = local_db.read().await;

            let settings = guard.get_global_sync_settings().await.ok().flatten();
            let current_device = guard.get_current_device().await.ok().flatten();
            let conflicts = guard
                .get_unresolved_conflict_resolutions()
                .await
                .unwrap_or_default();
            let logs = if let Some(ref did) = log_db_id {
                guard.get_sync_logs(did, Some(30)).await.unwrap_or_default()
            } else {
                Vec::new()
            };
            drop(guard);
            let devices = db_service.get_all_devices().await.unwrap_or_default();

            let _ = tx
                .send((
                    databases,
                    connected_map,
                    settings,
                    current_device,
                    devices,
                    log_db_id,
                    logs,
                    conflicts,
                ))
                .await;
        });

        cx.spawn(async move |this, cx| {
            let Ok((
                databases,
                connected_map,
                settings,
                current_device,
                devices,
                log_db_id,
                logs,
                conflicts,
            )) = rx.recv().await
            else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                this.databases = databases;
                this.connected_map = connected_map;
                this.selected_log_db_id = log_db_id;
                this.logs = logs;
                this.conflicts = conflicts;
                this.devices = devices;
                if let Some(dev) = &current_device {
                    this.device_name_input
                        .update(cx, |i, cx| i.set_value(dev.device_name.clone(), cx));
                }
                this.current_device = current_device;

                if let Some(s) = settings {
                    this.sync_active = s.is_active;
                    this.auto_sync_enabled = s.auto_sync_enabled;
                    this.interval_input
                        .update(cx, |i, cx| i.set_value(s.sync_interval_minutes.to_string(), cx));
                    this.sync_direction = s.sync_direction.to_string();
                    this.conflict_strategy = s.conflict_strategy.to_string();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_connect(&mut self, db_id: String, is_connected: bool, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = if is_connected {
                app_state.sync_service.disconnect(&db_id).await
            } else {
                app_state.sync_service.connect(&db_id).await
            };
            let _ = tx.send(res.map_err(|e| e.to_string())).await;
        });
        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(()) => {
                        let msg = if is_connected {
                            "Disconnected"
                        } else {
                            "Connected to sync database"
                        };
                        app_store(cx).update(cx, |s, cx| s.push_toast(ToastKind::Success, msg, cx));
                    }
                    Err(err) => {
                        this.error = Some(err.clone());
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Connection error: {err}"), cx);
                        });
                    }
                }
                this.refresh_all_with_error_clear(false, cx);
            });
        })
        .detach();
    }

    fn run_sync(&mut self, db_id: String, dir: LogSyncDirection, cx: &mut Context<Self>) {
        if self.syncing_db_id.is_some() {
            return;
        }
        self.error = None;
        self.syncing_db_id = Some(db_id.clone());
        cx.notify();

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .sync_service
                .sync(&db_id, dir)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.syncing_db_id = None;
                match res {
                    Ok(log) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!("Sync completed ({} records)", log.records_synced),
                                cx,
                            );
                        });
                    }
                    Err(err) => {
                        this.error = Some(err.clone());
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Sync failed: {err}"), cx);
                        });
                    }
                }
                this.refresh_all_with_error_clear(false, cx);
            });
        })
        .detach();
    }

    fn delete_db(&mut self, db_id: String, cx: &mut Context<Self>) {
        self.pending_delete_id = None;
        let (app_state, tokio_rt, emitter) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone(), s.emitter.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .external_db_service
                .delete_external_database(&db_id, Some(emitter))
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(()) => app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Info, "Database removed", cx);
                    }),
                    Err(err) => {
                        this.error = Some(err.clone());
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Delete failed: {err}"), cx);
                        });
                    }
                }
                this.refresh_all_with_error_clear(false, cx);
            });
        })
        .detach();
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        if self.saving_settings {
            return;
        }
        let interval: u32 = self
            .interval_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(15)
            .max(1);
        self.error = None;
        self.saving_settings = true;
        cx.notify();

        let req = UpdateSyncSettingsRequest {
            is_active: Some(self.sync_active),
            auto_sync_enabled: Some(self.auto_sync_enabled),
            sync_interval_minutes: Some(interval),
            conflict_strategy: Some(self.conflict_strategy.clone()),
            sync_direction: Some(self.sync_direction.clone()),
            selected_database_id: self.selected_log_db_id.clone(),
        };

        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let db_service = app_state.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let guard = local_db.write().await;
            let res = guard
                .update_sync_settings(&req)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.saving_settings = false;
                match res {
                    Ok(()) => app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Sync settings saved", cx);
                    }),
                    Err(err) => {
                        this.error = Some(err.clone());
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Save failed: {err}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn register_device(&mut self, cx: &mut Context<Self>) {
        if self.saving_device {
            return;
        }
        let name = self.device_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Warning, "Device name cannot be empty", cx);
            });
            return;
        }
        self.error = None;
        self.saving_device = true;
        cx.notify();

        let existing_device = self.current_device.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let mut device = if let Some(mut existing) = existing_device {
                existing.device_name = name;
                existing.last_seen = chrono::Utc::now();
                existing
            } else {
                let mut d = Device::new_current(name);
                d.device_type = DeviceType::Desktop;
                d
            };
            device.device_type = DeviceType::Desktop;
            let db_service = app_state.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let guard = local_db.write().await;
            let res = guard.save_device(&device).await.map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.saving_device = false;
                match res {
                    Ok(()) => app_store(cx).update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, "Device saved", cx);
                    }),
                    Err(err) => {
                        this.error = Some(err.clone());
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Save failed: {err}"), cx);
                        });
                    }
                }
                this.refresh_all_with_error_clear(false, cx);
            });
        })
        .detach();
    }

    fn cleanup_conflicts(&mut self, cx: &mut Context<Self>) {
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let db_service = app_state.database_service.lock().await;
            let local_db = db_service.get_local_database();
            let guard = local_db.read().await;
            let res = guard
                .cleanup_resolved_conflicts(30)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let Ok(count) = res {
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Info,
                            format!("Cleaned up {count} old resolved conflicts"),
                            cx,
                        );
                    });
                }
                this.refresh_all(cx);
            });
        })
        .detach();
    }

}

impl Render for SyncManagerModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let ent_ref = entity.clone();

        let tab_btn = |id: &'static str, label: &'static str, icon_name: &'static str, tab: SyncTab| {
            let active = self.active_tab == tab;
            let ent = entity.clone();
            div()
                .id(id)
                .px_3()
                .py_1p5()
                .rounded_lg()
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_1p5()
                .text_xs()
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .bg(if active { rgb(BG_SECONDARY) } else { rgb(BG_PRIMARY) })
                .text_color(if active { rgb(TEXT_PRIMARY) } else { rgb(TEXT_MUTED) })
                .border_1()
                .border_color(if active { rgb(BORDER_GRAY_700) } else { rgb(BG_PRIMARY) })
                .hover(|s| s.text_color(rgb(TEXT_PRIMARY)))
                .child(icon(icon_name, 13.0, rgb(if active { BLUE_400 } else { TEXT_MUTED })))
                .child(label)
                .on_click(move |_, _, cx| {
                    ent.update(cx, |this, cx| {
                        this.active_tab = tab;
                        cx.notify();
                    });
                })
        };

        let tabs_bar = div()
            .px_4()
            .py_2p5()
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(tab_btn("sync-tab-dbs", "Databases", "database", SyncTab::Databases))
                    .child(tab_btn("sync-tab-set", "Settings", "settings", SyncTab::Settings))
                    .child(tab_btn("sync-tab-dev", "Devices", "laptop", SyncTab::Devices))
                    .child(tab_btn("sync-tab-logs", "Logs & Conflicts", "history", SyncTab::Logs)),
            )
            .child(
                Button::new("sync-refresh", if self.loading { "Loading..." } else { "Refresh" })
                    .icon("refresh-cw")
                    .on_click(move |_, cx| {
                        ent_ref.update(cx, |this, cx| this.refresh_all(cx));
                    }),
            );

        let tab_content = match self.active_tab {
            SyncTab::Databases => self.render_databases_tab(cx),
            SyncTab::Settings => self.render_settings_tab(cx),
            SyncTab::Devices => self.render_devices_tab(cx),
            SyncTab::Logs => self.render_logs_tab(cx),
        };

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(tabs_bar)
            .children(
                self.error
                    .as_ref()
                    .map(|e| div().px_5().pt_3().child(alert_box(AlertKind::Error, e.clone()))),
            )
            .child(
                div()
                    .id("sync-modal-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(tab_content),
            )
    }
}
