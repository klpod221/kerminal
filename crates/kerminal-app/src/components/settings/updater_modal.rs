// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{alert_box, empty_state, icon, render_markdown, AlertKind, Badge, Button};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, relative, rgb, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};
use kerminal_core::services::updater::{
    check_for_updates, download_and_install_update, UpdateAsset, UpdateInfo, UpdateProgress,
};
use std::sync::Arc;

enum UpdateEvent {
    Progress(UpdateProgress),
    Done(Result<(), String>),
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx + 1 < UNITS.len() {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.1} {}", UNITS[idx])
    }
}

pub struct UpdaterModal {
    checking: bool,
    updating: bool,
    progress: Option<UpdateProgress>,
    info: Option<UpdateInfo>,
    error: Option<String>,
}

impl UpdaterModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cached = app_store(cx).read(cx).latest_update.clone();
        let mut modal = Self {
            checking: false,
            updating: false,
            progress: None,
            info: cached.clone(),
            error: None,
        };
        if cached.is_none() {
            modal.run_check(cx);
        }
        modal
    }

    fn run_check(&mut self, cx: &mut Context<Self>) {
        if self.checking || self.updating {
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

    fn run_update(&mut self, asset: UpdateAsset, cx: &mut Context<Self>) {
        if self.updating {
            return;
        }
        self.updating = true;
        self.error = None;
        self.progress = Some(UpdateProgress::Downloading {
            downloaded: 0,
            total: None,
        });
        cx.notify();

        let tokio_rt = app_store(cx).read(cx).tokio_rt.clone();
        let (tx, rx) = async_channel::unbounded::<UpdateEvent>();
        let tx_prog = tx.clone();

        tokio_rt.spawn(async move {
            let res = download_and_install_update(&asset, move |p| {
                let _ = tx_prog.try_send(UpdateEvent::Progress(p));
            })
            .await;
            let _ = tx.send(UpdateEvent::Done(res)).await;
        });

        cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    UpdateEvent::Progress(p) => {
                        let _ = this.update(cx, |this, cx| {
                            this.progress = Some(p);
                            cx.notify();
                        });
                    }
                    UpdateEvent::Done(Ok(())) => {
                        let _ = cx.update(|cx| cx.quit());
                        break;
                    }
                    UpdateEvent::Done(Err(err)) => {
                        let _ = this.update(cx, |this, cx| {
                            this.updating = false;
                            this.progress = None;
                            this.error = Some(err);
                            cx.notify();
                        });
                        break;
                    }
                }
            }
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
                        .child({
                            let date_suffix = info
                                .pub_date
                                .as_deref()
                                .and_then(|d| d.get(..10))
                                .map(|d| format!("  •  {d}"))
                                .unwrap_or_default();
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child(format!(
                                    "Current: v{}  •  Latest: v{}{}",
                                    info.current_version, info.latest_version, date_suffix
                                ))
                        }),
                );

            let notes_text = info
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("No release notes provided.")
                .to_string();
            let release_url_header = info.release_url.clone();

            let progress_card = self.progress.as_ref().filter(|_| self.updating).map(|p| {
                let (label, pct) = match p {
                    UpdateProgress::Downloading { downloaded, total } => {
                        let label = match total {
                            Some(t) if *t > 0 => format!(
                                "Downloading update... {} / {} ({:.0}%)",
                                format_bytes(*downloaded),
                                format_bytes(*t),
                                (*downloaded as f32 / *t as f32) * 100.0
                            ),
                            _ => format!("Downloading update... {}", format_bytes(*downloaded)),
                        };
                        let pct = match total {
                            Some(t) if *t > 0 => (*downloaded as f32 / *t as f32).clamp(0.0, 1.0),
                            _ => 0.15,
                        };
                        (label, pct)
                    }
                    UpdateProgress::Verifying => ("Verifying SHA-256 checksum...".to_string(), 1.0),
                    UpdateProgress::Installing => ("Installing & restarting...".to_string(), 1.0),
                };

                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(BG_SECONDARY))
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_xs().text_color(rgb(TEXT_PRIMARY)).child(label))
                    .child(
                        div()
                            .w_full()
                            .h_1p5()
                            .rounded_full()
                            .bg(rgb(BG_PRIMARY))
                            .overflow_hidden()
                            .child(div().h_full().w(relative(pct)).bg(rgb(ACCENT_BLUE))),
                    )
            });

            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(status_card)
                .when_some(progress_card, |el, card| el.child(card))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Release Notes"),
                        )
                        .child(
                            div()
                                .id("upd-view-github")
                                .flex()
                                .items_center()
                                .gap_1()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .hover(|s| s.text_color(rgb(ACCENT_BLUE)))
                                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                                    let _ = open::that(&release_url_header);
                                })
                                .child("View on GitHub")
                                .child(icon("external-link", 11.0, rgb(TEXT_DIM))),
                        ),
                )
                .child(
                    div()
                        .id("updater-notes-scroll")
                        .flex_1()
                        .min_h(px(140.0))
                        .p_3p5()
                        .rounded_lg()
                        .bg(rgb(BG_PRIMARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(render_markdown(
                            &notes_text,
                            "upd-note-link",
                            Arc::new(|url| {
                                let _ = open::that(url);
                            }),
                        )),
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

        let available_info = self
            .info
            .as_ref()
            .filter(|i| i.available)
            .map(|i| (i.release_url.clone(), i.asset.clone()));
        let ent_update = entity.clone();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(body)
            .child(
                div()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .items_center()
                    .justify_between()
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
                    .when_some(available_info, |el, (url, asset)| {
                        let url_btn = url.clone();
                        if let Some(asset) = asset {
                            let updating = self.updating;
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("upd-release-page", "GitHub Release")
                                            .icon("external-link")
                                            .on_click(move |_, _| {
                                                let _ = open::that(&url_btn);
                                            }),
                                    )
                                    .child(
                                        Button::new(
                                            "upd-install",
                                            if updating {
                                                "Updating..."
                                            } else {
                                                "Update & Restart"
                                            },
                                        )
                                        .primary()
                                        .icon("download")
                                        .on_click(move |_, cx| {
                                            let asset = asset.clone();
                                            ent_update.update(cx, |this, cx| {
                                                this.run_update(asset, cx);
                                            });
                                        }),
                                    ),
                            )
                        } else {
                            el.child(
                                Button::new("upd-download", "Download Release")
                                    .primary()
                                    .icon("external-link")
                                    .on_click(move |_, _| {
                                        let _ = open::that(&url);
                                    }),
                            )
                        }
                    }),
            )
    }
}
