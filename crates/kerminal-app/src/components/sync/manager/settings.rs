// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

impl SyncManagerModal {
    pub(super) fn render_settings_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let entity = cx.entity().clone();
        let ent_act = entity.clone();
        let ent_auto = entity.clone();
        let ent_dir = entity.clone();
        let ent_conf = entity.clone();
        let ent_save = entity;

        let dir_options = vec![
            SelectOption::new("Both", "Bidirectional (Push & Pull)"),
            SelectOption::new("Push", "Push Only"),
            SelectOption::new("Pull", "Pull Only"),
        ];
        let conf_options = vec![
            SelectOption::new("Manual", "Manual Resolution"),
            SelectOption::new("LastWriteWins", "Last Write Wins"),
            SelectOption::new("FirstWriteWins", "First Write Wins"),
            SelectOption::new("LocalWins", "Local Always Wins"),
            SelectOption::new("RemoteWins", "Remote Always Wins"),
        ];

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
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_secondary)
                            .child("Enable Multi-Device Sync"),
                    )
                    .child(crate::ui::toggle_switch(
                        "sync-set-active",
                        self.sync_active,
                        move |_, cx| {
                            ent_act.update(cx, |this, cx| {
                                this.sync_active = !this.sync_active;
                                cx.notify();
                            });
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_secondary)
                            .child("Enable Automatic Background Sync"),
                    )
                    .child(crate::ui::toggle_switch(
                        "sync-set-auto",
                        self.auto_sync_enabled,
                        move |_, cx| {
                            ent_auto.update(cx, |this, cx| {
                                this.auto_sync_enabled = !this.auto_sync_enabled;
                                cx.notify();
                            });
                        },
                    )),
            )
            .child(div().w(px(220.0)).child(form_field(
                "Sync Interval (minutes)",
                self.interval_input.clone(),
            )))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_1().child(form_field(
                        "Default Direction",
                        select_field(
                            "sync-set-dir",
                            dir_options,
                            Some(self.sync_direction.clone()),
                            "Direction",
                            Some("refresh-cw"),
                            true,
                            move |val, _, cx| {
                                ent_dir.update(cx, |this, cx| {
                                    this.sync_direction = val;
                                    cx.notify();
                                });
                            },
                        ),
                    )))
                    .child(div().flex_1().child(form_field(
                        "Conflict Strategy",
                        select_field(
                            "sync-set-conf",
                            conf_options,
                            Some(self.conflict_strategy.clone()),
                            "Strategy",
                            Some("shield-alert"),
                            true,
                            move |val, _, cx| {
                                ent_conf.update(cx, |this, cx| {
                                    this.conflict_strategy = val;
                                    cx.notify();
                                });
                            },
                        ),
                    ))),
            )
            .child(
                div().flex().justify_end().pt_2().child(
                    Button::new(
                        "sync-set-save",
                        if self.saving_settings {
                            "Saving..."
                        } else {
                            "Save Settings"
                        },
                    )
                    .primary()
                    .on_click(move |_, cx| {
                        ent_save.update(cx, |this, cx| this.save_settings(cx));
                    }),
                ),
            )
            .into_any_element()
    }

}
