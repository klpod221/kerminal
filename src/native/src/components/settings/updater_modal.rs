// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{alert_box, empty_state, AlertKind, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::services::updater::{check_for_updates, UpdateInfo};

pub struct UpdaterModal {
    checking: bool,
    info: Option<UpdateInfo>,
    error: Option<String>,
}

impl UpdaterModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cached = app_store(cx).read(cx).latest_update.clone();
        let mut modal = Self {
            checking: false,
            info: cached.clone(),
            error: None,
        };
        if cached.is_none() {
            modal.run_check(cx);
        }
        modal
    }

    fn run_check(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.error = None;
        cx.notify();

        let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
        let (tx, rx) = async_channel::bounded(1);
        tokio_rt.spawn(async move {
            let res = check_for_updates(env!("CARGO_PKG_VERSION")).await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.checking = false;
                match res {
                    Ok(info) => {
                        app_store(cx).update(cx, |s, cx| {
                            s.latest_update = Some(info.clone());
                            cx.notify();
                        });
                        this.info = Some(info);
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
}

impl Render for UpdaterModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let ent_check = entity.clone();

        let content = if self.checking && self.info.is_none() {
            empty_state(
                "download",
                "Checking for Updates...",
                "Querying GitHub Releases for the latest version of Kerminal.",
                None,
            )
            .into_any_element()
        } else if let Some(err) = &self.error {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(alert_box(AlertKind::Error, err.clone()))
                .into_any_element()
        } else if let Some(info) = &self.info {
            let status_card = div()
                .p_3p5()
                .rounded_xl()
                .bg(rgb(BG_SECONDARY))
                .border_1()
                .border_color(rgb(BORDER_GRAY_800))
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child(if info.available {
                                            format!("Update Available: v{}", info.latest_version)
                                        } else {
                                            "You're up to date!".to_string()
                                        }),
                                )
                                .child(if info.available {
                                    Badge::new("New Release").success()
                                } else {
                                    Badge::new(format!("v{}", info.current_version)).accent()
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child(format!(
                                    "Current: v{}  •  Latest: v{}",
                                    info.current_version, info.latest_version
                                )),
                        ),
                );

            let notes_text = info
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("No release notes provided.")
                .to_string();

            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(status_card)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_SECONDARY))
                        .child("Release Notes"),
                )
                .child(
                    div()
                        .id("updater-notes-scroll")
                        .flex_1()
                        .min_h_0()
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(BG_PRIMARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .overflow_y_scroll()
                        .text_xs()
                        .text_color(rgb(TEXT_SECONDARY))
                        .child(notes_text),
                )
                .into_any_element()
        } else {
            empty_state(
                "download",
                "Check for Updates",
                "Click Check Again to check for new Kerminal releases.",
                None,
            )
            .into_any_element()
        };

        let body = div()
            .flex_1()
            .min_h_0()
            .p_5()
            .flex()
            .flex_col()
            .child(content);

        let release_url = self
            .info
            .as_ref()
            .filter(|i| i.available)
            .map(|i| i.release_url.clone());

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(
                Button::new(
                    "upd-check",
                    if self.checking {
                        "Checking..."
                    } else {
                        "Check Again"
                    },
                )
                .icon("refresh-cw")
                .on_click(move |_, cx| {
                    ent_check.update(cx, |this, cx| this.run_check(cx));
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when_some(release_url, |el, url| {
                        el.child(
                            Button::new("upd-download", "Download Release")
                                .primary()
                                .icon("external-link")
                                .on_click(move |_, _| {
                                    let _ = open::that(&url);
                                }),
                        )
                    })
                    .child(Button::new("upd-close", "Close").on_click(|_, cx| {
                        app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    })),
            );

        Modal::new("Software Update", px(500.0), px(420.0), body)
            .icon("download")
            .fixed_height()
            .footer(footer)
            .on_close(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            })
    }
}
