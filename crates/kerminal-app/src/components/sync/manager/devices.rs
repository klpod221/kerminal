// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

impl SyncManagerModal {
    pub(super) fn render_devices_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let entity = cx.entity().clone();
        let current_id = self.current_device.as_ref().map(|d| d.device_id.clone());

        div()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .p_3p5()
                    .rounded_xl()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_subtle)
                    .flex()
                    .items_end()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .child(form_field("Current Device Name", self.device_name_input.clone())),
                    )
                    .child(
                        Button::new(
                            "sync-dev-save",
                            if self.saving_device {
                                "Saving..."
                            } else {
                                "Register / Rename Device"
                            },
                        )
                        .primary()
                        .on_click(move |_, cx| {
                            entity.update(cx, |this, cx| this.register_device(cx));
                        }),
                    ),
            )
            .child(if self.devices.is_empty() {
                empty_state(
                    "laptop",
                    "No Registered Devices",
                    "Register this device above to identify it in sync logs.",
                    None,
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(self.devices.iter().map(|d| {
                        let is_curr = current_id.as_deref() == Some(d.device_id.as_str())
                            || d.is_current;
                        div()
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
                                                    .child(d.device_name.clone()),
                                            )
                                            .when(is_curr, |el| el.child(Badge::new("Current").success())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_dim)
                                            .child(format!(
                                                "{} ({}) • {} • v{}",
                                                d.os_info.os_type,
                                                d.os_info.arch,
                                                d.os_info.hostname,
                                                d.app_version
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_muted)
                                    .child(d.last_seen.format("%Y-%m-%d %H:%M").to_string()),
                            )
                    }))
                    .into_any_element()
            })
            .into_any_element()
    }

}
