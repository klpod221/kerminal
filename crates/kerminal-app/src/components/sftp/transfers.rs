// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::actions::TransferAction;
use super::types::{format_eta, format_file_size, format_speed};
use super::SftpBrowserView;
use crate::theme::ui_tokens::*;
use crate::ui::{empty_state, icon, Badge, Button};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use kerminal_core::models::sftp::transfer::{TransferDirection, TransferStatus};
use std::path::Path;

impl SftpBrowserView {
    pub(super) fn render_transfers_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let active_count = self.transfers.iter().filter(|t| t.is_active()).count();
        let total_count = self.transfers.len();
        let has_completed = self.transfers.iter().any(|t| {
            matches!(
                t.status,
                TransferStatus::Completed | TransferStatus::Cancelled
            )
        });

        let header = div()
            .h(px(36.0))
            .px_3()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon("arrow-up-down", 14.0, rgb(BLUE_400)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Transfer Queue"),
                    )
                    .when(active_count > 0, |el| {
                        el.child(Badge::new(format!("{active_count} active")).accent())
                    })
                    .when(total_count > 0 && active_count == 0, |el| {
                        el.child(Badge::new(format!("{total_count}")))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when(has_completed, |el| {
                        let ent = entity.clone();
                        el.child(
                            Button::new("sftp-clear-completed", "Clear Completed")
                                .ghost()
                                .on_click(move |_, cx| {
                                    ent.update(cx, |this, cx| {
                                        this.transfer_action(
                                            String::new(),
                                            TransferAction::ClearCompleted,
                                            cx,
                                        );
                                    });
                                }),
                        )
                    })
                    .child({
                        let ent = entity.clone();
                        Button::icon_only("sftp-close-transfers", "x").on_click(move |_, cx| {
                            ent.update(cx, |this, cx| {
                                this.show_transfers = false;
                                cx.notify();
                            });
                        })
                    }),
            );

        let list = if self.transfers.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(empty_state(
                    "arrow-up-down",
                    "No Transfers",
                    "Drag & drop files between panes or select items to upload/download.",
                    None,
                ))
                .into_any_element()
        } else {
            div()
                .id("sftp-transfers-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_2p5()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.transfers.iter().map(|t| {
                    let file_name = Path::new(&t.local_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&t.remote_path)
                        .to_string();
                    let (dir_icon, dir_bg, dir_col, target_label) = match t.direction {
                        TransferDirection::Upload => (
                            "upload",
                            BLUE_500_20,
                            BLUE_400,
                            format!("→ {}", t.remote_path),
                        ),
                        TransferDirection::Download => (
                            "download",
                            SUCCESS_BG,
                            SUCCESS_BRIGHT,
                            format!("→ {}", t.local_path),
                        ),
                    };
                    let pct = if t.total_bytes > 0 {
                        ((t.transferred_bytes as f32 / t.total_bytes as f32) * 100.0).min(100.0)
                    } else if t.status == TransferStatus::Completed {
                        100.0
                    } else {
                        0.0
                    };
                    let status_badge = match t.status {
                        TransferStatus::Queued => Badge::new("Queued"),
                        TransferStatus::InProgress => Badge::new(format!("{pct:.0}%")).accent(),
                        TransferStatus::Paused => Badge::new("Paused"),
                        TransferStatus::Completed => Badge::new("Done").success(),
                        TransferStatus::Failed => Badge::new("Failed").danger(),
                        TransferStatus::Cancelled => Badge::new("Cancelled"),
                    };

                    let stats_text = if t.status == TransferStatus::Completed {
                        let mut parts = vec![format_file_size(Some(t.total_bytes))];
                        if t.speed_bytes_per_sec.is_some() {
                            parts.push(format_speed(t.speed_bytes_per_sec));
                        }
                        parts.join("  •  ")
                    } else {
                        let mut parts = vec![format!(
                            "{} / {}",
                            format_file_size(Some(t.transferred_bytes)),
                            format_file_size(Some(t.total_bytes))
                        )];
                        if t.speed_bytes_per_sec.is_some() {
                            parts.push(format_speed(t.speed_bytes_per_sec));
                        }
                        if t.eta_seconds.is_some() {
                            parts.push(format!("ETA {}", format_eta(t.eta_seconds)));
                        }
                        parts.join("  •  ")
                    };

                    let bar_color = match t.status {
                        TransferStatus::Failed => DANGER_SOLID,
                        TransferStatus::Completed => SUCCESS_TEXT,
                        _ => ACCENT_BLUE,
                    };

                    let tid = t.transfer_id.clone();
                    let ent_act = entity.clone();
                    let ent_cancel = entity.clone();

                    div()
                        .id(SharedString::from(format!("sftp-tx-{tid}")))
                        .p_2p5()
                        .rounded_lg()
                        .bg(rgb(BG_SECONDARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(
                                            div()
                                                .w(px(28.0))
                                                .h(px(28.0))
                                                .rounded_md()
                                                .bg(rgba(dir_bg))
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(icon(dir_icon, 14.0, rgb(dir_col))),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(TEXT_PRIMARY))
                                                                .truncate()
                                                                .child(file_name),
                                                        )
                                                        .child(status_badge),
                                                )
                                                .child(if let Some(err) = t.error.clone() {
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(DANGER_TEXT))
                                                        .truncate()
                                                        .child(err)
                                                } else {
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(TEXT_DIM))
                                                        .truncate()
                                                        .child(target_label)
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_MUTED))
                                                .child(stats_text),
                                        )
                                        .when(
                                            matches!(
                                                t.status,
                                                TransferStatus::InProgress
                                                    | TransferStatus::Queued
                                            ),
                                            |el| {
                                                let id_p = tid.clone();
                                                let ent_p = ent_act.clone();
                                                el.child(
                                                    Button::icon_only(
                                                        SharedString::from(format!(
                                                            "tx-pause-{id_p}"
                                                        )),
                                                        "pause",
                                                    )
                                                    .on_click(move |_, cx| {
                                                        let id = id_p.clone();
                                                        ent_p.update(cx, |this, cx| {
                                                            this.transfer_action(
                                                                id,
                                                                TransferAction::Pause,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                            },
                                        )
                                        .when(t.status == TransferStatus::Paused, |el| {
                                            let id_r = tid.clone();
                                            let ent_r = ent_act.clone();
                                            el.child(
                                                Button::icon_only(
                                                    SharedString::from(format!("tx-resume-{id_r}")),
                                                    "play",
                                                )
                                                .on_click(move |_, cx| {
                                                    let id = id_r.clone();
                                                    ent_r.update(cx, |this, cx| {
                                                        this.transfer_action(
                                                            id,
                                                            TransferAction::Resume,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                            )
                                        })
                                        .when(
                                            matches!(
                                                t.status,
                                                TransferStatus::Failed
                                                    | TransferStatus::Cancelled
                                            ),
                                            |el| {
                                                let id_r = tid.clone();
                                                let ent_r = ent_act.clone();
                                                el.child(
                                                    Button::icon_only(
                                                        SharedString::from(format!(
                                                            "tx-retry-{id_r}"
                                                        )),
                                                        "rotate-ccw",
                                                    )
                                                    .on_click(move |_, cx| {
                                                        let id = id_r.clone();
                                                        ent_r.update(cx, |this, cx| {
                                                            this.transfer_action(
                                                                id,
                                                                TransferAction::Retry,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                            },
                                        )
                                        .when(
                                            matches!(
                                                t.status,
                                                TransferStatus::InProgress
                                                    | TransferStatus::Queued
                                                    | TransferStatus::Paused
                                            ),
                                            |el| {
                                                let id_c = tid.clone();
                                                el.child(
                                                    Button::icon_only(
                                                        SharedString::from(format!(
                                                            "tx-cancel-{id_c}"
                                                        )),
                                                        "x",
                                                    )
                                                    .on_click(move |_, cx| {
                                                        let id = id_c.clone();
                                                        ent_cancel.update(cx, |this, cx| {
                                                            this.transfer_action(
                                                                id,
                                                                TransferAction::Cancel,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                                )
                                            },
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(4.0))
                                .rounded_full()
                                .bg(rgb(BG_PRIMARY))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(pct / 100.0))
                                        .rounded_full()
                                        .bg(rgb(bar_color)),
                                ),
                        )
                }))
                .into_any_element()
        };

        let ent_resize = cx.entity().clone();
        let is_resizing = self.resizing_transfers.is_some();

        div()
            .h(px(self.transfers_height))
            .w_full()
            .bg(rgb(BG_PRIMARY))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("sftp-transfers-resize")
                    .h(px(5.0))
                    .w_full()
                    .flex_shrink_0()
                    .cursor_row_resize()
                    .flex()
                    .items_center()
                    .hover(|s| s.bg(rgba(BLUE_500_20)))
                    .when(is_resizing, |el| el.bg(rgba(BLUE_500_20)))
                    .child(div().w_full().h(px(1.0)).bg(rgb(BORDER_GRAY_800)))
                    .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                        let y = f32::from(event.position.y);
                        ent_resize.update(cx, |this, cx| {
                            this.resizing_transfers = Some(y);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }),
            )
            .child(header)
            .child(list)
    }
}
