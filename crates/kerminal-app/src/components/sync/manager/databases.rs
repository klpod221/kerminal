// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

impl SyncManagerModal {
    pub(super) fn render_databases_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let entity = cx.entity().clone();
        let ent_add = entity.clone();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_dim)
                    .child(format!("{} external database(s) configured", self.databases.len())),
            )
            .child(
                Button::new("sync-add-db", "Add Database")
                    .primary()
                    .icon("plus")
                    .on_click(move |_, cx| {
                        let _ = &ent_add;
                        app_store(cx).update(cx, |s, cx| {
                            s.editing_external_db_id = None;
                            s.open_modal(ActiveModal::ExternalDatabaseEditor, cx);
                        });
                    }),
            );

        let list = if self.databases.is_empty() {
            empty_state(
                "database",
                "No Sync Databases",
                "Add a MySQL, PostgreSQL, or MongoDB database to synchronize your profiles and settings.",
                None,
            )
            .into_any_element()
        } else {
            let pending_del = self.pending_delete_id.clone();
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(self.databases.iter().map(|db| {
                    let id = db.base.id.clone();
                    let is_conn = self.connected_map.get(&id).copied().unwrap_or(false);
                    let is_syncing = self.syncing_db_id.as_deref() == Some(id.as_str());
                    let is_conf = pending_del.as_deref() == Some(id.as_str());

                    let ent_conn = entity.clone();
                    let ent_sync = entity.clone();
                    let ent_push = entity.clone();
                    let ent_pull = entity.clone();
                    let ent_del = entity.clone();

                    let id_conn = id.clone();
                    let id_sync = id.clone();
                    let id_push = id.clone();
                    let id_pull = id.clone();
                    let id_edit = id.clone();
                    let id_del = id.clone();

                    div()
                        .id(SharedString::from(format!("sync-db-{}", id)))
                        .p_3()
                        .rounded_xl()
                        .bg(c.bg_secondary)
                        .border_1()
                        .border_color(c.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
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
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c.text_primary)
                                                .truncate()
                                                .child(db.name.clone()),
                                        )
                                        .child(Badge::new(db.db_type.to_string().to_uppercase()).accent())
                                        .child(if is_conn {
                                            Badge::new("Connected").success()
                                        } else {
                                            Badge::new("Disconnected")
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.text_dim)
                                        .child(format!("ID: {}", db.base.id)),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new(
                                        SharedString::from(format!("sync-conn-{}", id)),
                                        if is_conn { "Disconnect" } else { "Connect" },
                                    )
                                    .on_click(move |_, cx| {
                                        let did = id_conn.clone();
                                        ent_conn.update(cx, |this, cx| {
                                            this.toggle_connect(did, is_conn, cx);
                                        });
                                    }),
                                )
                                .when(is_conn, |el| {
                                    el.child(
                                        Button::new(
                                            SharedString::from(format!("sync-bi-{}", id)),
                                            if is_syncing { "Syncing..." } else { "Sync" },
                                        )
                                        .primary()
                                        .icon("refresh-cw")
                                        .on_click(move |_, cx| {
                                            let did = id_sync.clone();
                                            ent_sync.update(cx, |this, cx| {
                                                this.run_sync(did, LogSyncDirection::Bidirectional, cx);
                                            });
                                        }),
                                    )
                                    .child(
                                        Button::new(
                                            SharedString::from(format!("sync-push-{}", id)),
                                            "Push",
                                        )
                                        .on_click(move |_, cx| {
                                            let did = id_push.clone();
                                            ent_push.update(cx, |this, cx| {
                                                this.run_sync(did, LogSyncDirection::Push, cx);
                                            });
                                        }),
                                    )
                                    .child(
                                        Button::new(
                                            SharedString::from(format!("sync-pull-{}", id)),
                                            "Pull",
                                        )
                                        .on_click(move |_, cx| {
                                            let did = id_pull.clone();
                                            ent_pull.update(cx, |this, cx| {
                                                this.run_sync(did, LogSyncDirection::Pull, cx);
                                            });
                                        }),
                                    )
                                })
                                .child(
                                    Button::icon_only(
                                        SharedString::from(format!("sync-edit-{}", id)),
                                        "edit",
                                    )
                                    .on_click(move |_, cx| {
                                        let did = id_edit.clone();
                                        app_store(cx).update(cx, |s, cx| {
                                            s.editing_external_db_id = Some(did);
                                            s.open_modal(ActiveModal::ExternalDatabaseEditor, cx);
                                        });
                                    }),
                                )
                                .child(confirm_delete_button(
                                    SharedString::from(format!("sync-del-{}", id)),
                                    is_conf,
                                    move |_, cx| {
                                        let did = id_del.clone();
                                        ent_del.update(cx, |this, cx| {
                                            if is_conf {
                                                this.delete_db(did, cx);
                                            } else {
                                                this.pending_delete_id = Some(did);
                                                cx.notify();
                                            }
                                        });
                                    },
                                )),
                        )
                }))
                .into_any_element()
        };

        div()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(header)
            .child(list)
            .into_any_element()
    }

}
