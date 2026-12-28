// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

impl SyncManagerModal {
    pub(super) fn render_logs_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::active(cx);
        let tc = theme.colors;
        let entity = cx.entity().clone();
        let ent_db = entity.clone();
        let ent_clean = entity;

        let db_options: Vec<SelectOption> = self
            .databases
            .iter()
            .map(|d| SelectOption::new(d.base.id.clone(), d.name.clone()))
            .collect();

        div()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tc.text_primary)
                            .child(format!("Unresolved Conflicts ({})", self.conflicts.len())),
                    )
                    .child(
                        Button::new("sync-clean-conf", "Cleanup Old Resolved")
                            .icon("trash-2")
                            .on_click(move |_, cx| {
                                ent_clean.update(cx, |this, cx| this.cleanup_conflicts(cx));
                            }),
                    ),
            )
            .when(!self.conflicts.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(self.conflicts.iter().map(|c| {
                            let conf_clone = c.clone();
                            div()
                                .p_2p5()
                                .rounded_lg()
                                .bg(tc.bg_secondary)
                                .border_1()
                                .border_color(tc.border_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(Badge::new(c.entity_type.clone()).danger())
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(tc.text_secondary)
                                                .child(c.entity_id.clone()),
                                        ),
                                )
                                .child(
                                    Button::new(
                                        SharedString::from(format!("conf-res-{}", c.id)),
                                        "Resolve",
                                    )
                                    .primary()
                                    .on_click(move |_, cx| {
                                        let c = conf_clone.clone();
                                        app_store(cx).update(cx, |s, cx| {
                                            s.resolving_conflict = Some(c);
                                            s.open_modal(ActiveModal::ConflictResolution, cx);
                                        });
                                    }),
                                )
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tc.text_primary)
                            .child("Recent Sync Logs"),
                    )
                    .when(!db_options.is_empty(), |el| {
                        el.child(div().w(px(220.0)).child(select_field(
                            "sync-log-db-sel",
                            db_options,
                            self.selected_log_db_id.clone(),
                            "Select Database",
                            Some("database"),
                            true,
                            move |val, _, cx| {
                                ent_db.update(cx, |this, cx| {
                                    this.selected_log_db_id = Some(val);
                                    this.refresh_all(cx);
                                });
                            },
                        )))
                    }),
            )
            .child(if self.logs.is_empty() {
                empty_state(
                    "history",
                    "No Sync Logs",
                    "Run a sync operation to see its history here.",
                    None,
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(self.logs.iter().map(|log| {
                        let status_badge = match log.status {
                            SyncStatus::Completed => Badge::new("Completed").success(),
                            SyncStatus::Failed => Badge::new("Failed").danger(),
                            SyncStatus::InProgress => Badge::new("In Progress").accent(),
                            SyncStatus::Cancelled => Badge::new("Cancelled"),
                        };
                        div()
                            .p_2p5()
                            .rounded_lg()
                            .bg(tc.bg_secondary)
                            .border_1()
                            .border_color(tc.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(status_badge)
                                    .child(Badge::new(log.direction.to_string()))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(tc.text_secondary)
                                            .child(format!("{} records", log.records_synced)),
                                    )
                                    .when_some(log.error_message.clone(), |el, err| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(gpui::rgb(0xf87171))
                                                .truncate()
                                                .child(err),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(tc.text_dim)
                                    .child(log.started_at.format("%Y-%m-%d %H:%M:%S").to_string()),
                            )
                    }))
                    .into_any_element()
            })
            .into_any_element()
    }
}
