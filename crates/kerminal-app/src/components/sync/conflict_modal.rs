// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, SettingsTab, ToastKind};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{alert_box, AlertKind, Badge, Button, Modal};
use gpui::{
    div, px, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::models::sync::conflict::{ConflictResolution, ConflictResolutionStrategy};

pub struct ConflictResolutionModal {
    conflict: Option<ConflictResolution>,
    local_json: String,
    remote_json: String,
    submitting: bool,
    error: Option<String>,
}

impl ConflictResolutionModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let conflict = app_store(cx).read(cx).resolving_conflict.clone();
        let (local_json, remote_json) = match &conflict {
            Some(c) => (
                serde_json::to_string_pretty(&c.local_data).unwrap_or_else(|_| "{}".to_string()),
                serde_json::to_string_pretty(&c.remote_data).unwrap_or_else(|_| "{}".to_string()),
            ),
            None => (String::new(), String::new()),
        };
        Self {
            conflict,
            local_json,
            remote_json,
            submitting: false,
            error: None,
        }
    }

    fn resolve(&mut self, strategy: ConflictResolutionStrategy, cx: &mut Context<Self>) {
        let Some(conflict) = &self.conflict else {
            return;
        };
        if self.submitting {
            return;
        }
        self.submitting = true;
        self.error = None;
        cx.notify();

        let id = conflict.id.clone();
        let (app_state, tokio_rt) = {
            let s = app_store(cx).read(cx);
            (s.app_state.clone(), s.tokio_rt.clone())
        };
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = app_state
                .sync_service
                .resolve_conflict(&id, strategy)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.submitting = false;
                match res {
                    Ok(()) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.resolving_conflict = None;
                            s.push_toast(ToastKind::Success, "Conflict resolved", cx);
                            s.open_settings(SettingsTab::Sync, cx);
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
            s.resolving_conflict = None;
            s.open_settings(SettingsTab::Sync, cx);
        });
    }
}

impl Render for ConflictResolutionModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let tc = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let entity = cx.entity().clone();
        let body = if let Some(c) = &self.conflict {
            let local_json = self.local_json.clone();
            let remote_json = self.remote_json.clone();

            div()
                .flex_1()
                .min_h_0()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Badge::new(c.entity_type.clone()).accent())
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(tc.text_secondary)
                                        .child(format!("ID: {}", c.entity_id)),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(tc.text_dim)
                                .child(c.created_at.format("%Y-%m-%d %H:%M:%S UTC").to_string()),
                        ),
                )
                .children(
                    self.error
                        .as_ref()
                        .map(|e| alert_box(AlertKind::Error, e.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(tc.accent)
                                        .child("Local Data"),
                                )
                                .child(
                                    div()
                                        .id("conflict-local-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .p_3()
                                        .rounded_lg()
                                        .bg(tc.bg_primary)
                                        .border_1()
                                        .border_color(tc.border_subtle)
                                        .overflow_y_scroll()
                                        .font_family("FiraCode Nerd Font")
                                        .text_xs()
                                        .text_color(tc.text_secondary)
                                        .child(local_json),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.amber_text)
                                        .child("Remote Data"),
                                )
                                .child(
                                    div()
                                        .id("conflict-remote-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .p_3()
                                        .rounded_lg()
                                        .bg(tc.bg_primary)
                                        .border_1()
                                        .border_color(tc.border_subtle)
                                        .overflow_y_scroll()
                                        .font_family("FiraCode Nerd Font")
                                        .text_xs()
                                        .text_color(tc.text_secondary)
                                        .child(remote_json),
                                ),
                        ),
                )
        } else {
            div()
                .flex_1()
                .p_5()
                .child(alert_box(AlertKind::Warning, "No conflict selected."))
        };

        let ent_l = entity.clone();
        let ent_r = entity.clone();
        let ent_lw = entity.clone();
        let ent_c = entity.clone();
        let ent_close = entity;

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("conf-local", "Keep Local")
                            .primary()
                            .on_click(move |_, cx| {
                                ent_l.update(cx, |this, cx| {
                                    this.resolve(ConflictResolutionStrategy::LocalWins, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("conf-remote", "Keep Remote")
                            .primary()
                            .on_click(move |_, cx| {
                                ent_r.update(cx, |this, cx| {
                                    this.resolve(ConflictResolutionStrategy::RemoteWins, cx);
                                });
                            }),
                    )
                    .child(Button::new("conf-lww", "Last Write Wins").on_click(move |_, cx| {
                        ent_lw.update(cx, |this, cx| {
                            this.resolve(ConflictResolutionStrategy::LastWriteWins, cx);
                        });
                    })),
            )
            .child(Button::new("conf-cancel", "Cancel").on_click(move |_, cx| {
                ent_c.update(cx, |this, cx| this.cancel(cx));
            }));

        Modal::new("Resolve Sync Conflict", px(780.0), px(540.0), body)
            .icon("git-merge")
            .fixed_height()
            .footer(footer)
            .on_close(move |_, cx| {
                ent_close.update(cx, |this, cx| this.cancel(cx));
            })
    }
}
