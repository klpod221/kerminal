// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::theme::Theme;
use crate::ui::{Button, TextInput};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::services::backup::{export_backup, import_backup};

pub struct BackupRestoreModal {
    export_pw_input: Entity<TextInput>,
    import_pw_input: Entity<TextInput>,
    pending_import_content: Option<String>,
}

impl BackupRestoreModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let export_pw_input =
            cx.new(|cx| TextInput::new("Optional encryption password...", cx).password(true));
        let import_pw_input =
            cx.new(|cx| TextInput::new("Enter backup password...", cx).password(true));

        Self {
            export_pw_input,
            import_pw_input,
            pending_import_content: None,
        }
    }

    fn trigger_export(&mut self, cx: &mut Context<Self>) {
        let raw_pw = self.export_pw_input.read(cx).value().trim().to_string();
        let password = if raw_pw.is_empty() { None } else { Some(raw_pw) };
        let is_encrypted = password.is_some();

        let store = app_store(cx);
        let (db, rt) = {
            let s = store.read(cx);
            (s.app_state.database_service.clone(), s.tokio_rt.clone())
        };

        cx.spawn(async move |_, cx| {
            let result = rt
                .spawn(async move { export_backup(&db, password).await })
                .await;

            match result {
                Ok(Ok(content)) => {
                    let ext = if is_encrypted { "kbak" } else { "json" };
                    let default_name = format!(
                        "kerminal-backup-{}.{ext}",
                        chrono::Local::now().format("%Y-%m-%d")
                    );
                    let picked = cx
                        .background_executor()
                        .spawn(async move {
                            rfd::FileDialog::new()
                                .set_file_name(&default_name)
                                .save_file()
                        })
                        .await;

                    if let Some(path) = picked {
                        let path_disp = path.display().to_string();
                        let write_res = cx
                            .background_executor()
                            .spawn(async move { std::fs::write(&path, content) })
                            .await;
                        let _ = store.update(cx, |s, cx| match write_res {
                            Ok(()) => s.push_toast(
                                ToastKind::Success,
                                format!("Backup exported to {path_disp}"),
                                cx,
                            ),
                            Err(e) => s.push_toast(
                                ToastKind::Error,
                                format!("Failed to write backup: {e}"),
                                cx,
                            ),
                        });
                    }
                }
                Ok(Err(e)) => {
                    let _ = store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Export failed: {e}"), cx);
                    });
                }
                Err(e) => {
                    let _ = store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Export task error: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    fn trigger_import(&mut self, cx: &mut Context<Self>) {
        if let Some(content) = self.pending_import_content.clone() {
            let pw = self.import_pw_input.read(cx).value().to_string();
            if pw.is_empty() {
                app_store(cx).update(cx, |s, cx| {
                    s.push_toast(ToastKind::Error, "Please enter the backup password", cx);
                });
                return;
            }
            self.run_import(content, Some(pw), cx);
            return;
        }

        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .add_filter("Kerminal Backup", &["json", "kbak"])
                        .pick_file()
                })
                .await;

            let Some(path) = picked else {
                return;
            };
            let read_res = cx
                .background_executor()
                .spawn(async move { std::fs::read_to_string(&path) })
                .await;
            match read_res {
                Ok(content) => {
                    let is_plain_json = content.trim_start().starts_with('{');
                    let _ = this.update(cx, |modal, cx| {
                        if is_plain_json {
                            modal.run_import(content, None, cx);
                        } else {
                            modal.pending_import_content = Some(content);
                            app_store(cx).update(cx, |s, cx| {
                                s.push_toast(
                                    ToastKind::Info,
                                    "Encrypted backup detected — enter password and click Decrypt & Import",
                                    cx,
                                );
                            });
                            cx.notify();
                        }
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |_, cx| {
                        app_store(cx).update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, format!("Failed to read file: {e}"), cx);
                        });
                    });
                }
            }
        })
        .detach();
    }

    fn run_import(&mut self, content: String, password: Option<String>, cx: &mut Context<Self>) {
        let store = app_store(cx);
        let (db, rt) = {
            let s = store.read(cx);
            (s.app_state.database_service.clone(), s.tokio_rt.clone())
        };

        cx.spawn(async move |this, cx| {
            let result = rt
                .spawn(async move { import_backup(&db, content, password).await })
                .await;

            let _ = this.update(cx, |modal, cx| match result {
                Ok(Ok(msg)) => {
                    modal.pending_import_content = None;
                    modal.import_pw_input.update(cx, |i, cx| i.set_value("", cx));
                    store.update(cx, |s, cx| s.push_toast(ToastKind::Success, msg, cx));
                    cx.notify();
                }
                Ok(Err(e)) => {
                    modal.import_pw_input.update(cx, |i, cx| i.set_value("", cx));
                    store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Import failed: {e}"), cx);
                    });
                }
                Err(e) => {
                    store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, format!("Import task error: {e}"), cx);
                    });
                }
            });
        })
        .detach();
    }
}

impl Render for BackupRestoreModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let needs_import_pw = self.pending_import_content.is_some();
        let this_export = cx.entity().clone();
        let this_import = cx.entity().clone();

        div()
            .id("backup-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_strong)
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_primary)
                            .child("Export Backup (AES-256-GCM Optional)"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("Leave password blank for plain JSON (.json), or enter a password for encrypted (.kbak)."),
                    )
                    .child(self.export_pw_input.clone())
                    .when(self.export_pw_input.read(cx).value().is_empty(), |el| {
                        el.child(crate::ui::alert_box(
                            crate::ui::AlertKind::Warning,
                            "No password set — exported .json will be unencrypted plaintext.",
                        ))
                    })
                    .child(
                        div().flex().justify_end().child(
                            Button::new("export-backup-btn", "Export Backup...")
                                .primary()
                                .on_click(move |_, cx| {
                                    this_export.update(cx, |this, cx| this.trigger_export(cx));
                                }),
                        ),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_strong)
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_primary)
                            .child("Import Backup"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("Supports plain .json and password-encrypted .kbak backups."),
                    )
                    .when(needs_import_pw, |el| el.child(self.import_pw_input.clone()))
                    .child(
                        div().flex().justify_end().child(
                            Button::new(
                                "import-backup-btn",
                                if needs_import_pw {
                                    "Decrypt & Import"
                                } else {
                                    "Choose Backup File..."
                                },
                            )
                            .on_click(move |_, cx| {
                                this_import.update(cx, |this, cx| this.trigger_import(cx));
                            }),
                        ),
                    ),
            )
    }
}
