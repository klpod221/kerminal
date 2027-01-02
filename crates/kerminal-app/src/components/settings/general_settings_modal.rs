// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::ui::{divider, toggle_switch, Card, SectionHeader, SettingRow};
use gpui::{
    div, App, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window,
};

pub struct GeneralSettingsModal {
    focus_handle: FocusHandle,
}

impl GeneralSettingsModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = app_store(cx);
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for GeneralSettingsModal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for GeneralSettingsModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx);
        let (keep_bg, confirm_close, show_ssh_config, copy_on_select, right_click_paste) = {
            let s = store.read(cx);
            (
                s.keep_running_in_background,
                s.confirm_close_tab,
                s.show_ssh_config_hosts,
                s.copy_on_select,
                s.right_click_paste,
            )
        };

        div()
            .id("general-settings-scroll")
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                SectionHeader::new("General")
                    .icon("settings")
                    .description("Configure application lifecycle, system tray, tab confirmation, and terminal interaction behavior."),
            )
            .child(
                Card::new()
                    .child(
                        SettingRow::new("Keep Running in Background (System Tray)")
                            .description("Keep MCP Server, SSH tunnels, and sessions alive in the system tray when closing the window.")
                            .control(toggle_switch(
                                "gen-toggle-bg",
                                keep_bg,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_keep_running_in_background(!keep_bg, cx);
                                    });
                                },
                            )),
                    )
                    .child(divider(cx))
                    .child(
                        SettingRow::new("Confirm Before Closing Active Tabs")
                            .description("Prompt for confirmation before closing tabs with active running sessions.")
                            .control(toggle_switch(
                                "gen-toggle-confirm-close",
                                confirm_close,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_confirm_close_tab(!confirm_close, cx);
                                    });
                                },
                            )),
                    )
                    .child(divider(cx))
                    .child(
                        SettingRow::new("Show ~/.ssh/config Hosts")
                            .description("Display hosts imported from ~/.ssh/config in the SSH Profiles drawer.")
                            .control(toggle_switch(
                                "gen-toggle-ssh-config",
                                show_ssh_config,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_show_ssh_config_hosts(!show_ssh_config, cx);
                                    });
                                },
                            )),
                    )
                    .child(divider(cx))
                    .child(
                        SettingRow::new("Copy on Select")
                            .description("Automatically copy selected terminal text to the clipboard when releasing the mouse button.")
                            .control(toggle_switch(
                                "gen-toggle-copy-on-select",
                                copy_on_select,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_copy_on_select(!copy_on_select, cx);
                                    });
                                },
                            )),
                    )
                    .child(divider(cx))
                    .child(
                        SettingRow::new("Right-Click Pastes Instead of Menu")
                            .description("Paste clipboard content directly on right-click instead of opening the terminal context menu.")
                            .control(toggle_switch(
                                "gen-toggle-right-click-paste",
                                right_click_paste,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_right_click_paste(!right_click_paste, cx);
                                    });
                                },
                            )),
                    ),
            )
    }
}
