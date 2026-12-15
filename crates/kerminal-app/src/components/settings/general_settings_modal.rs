// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::app_store;
use crate::theme::ui_tokens::*;
use crate::ui::{icon, toggle_switch};
use gpui::{
    div, px, App, Context, FocusHandle, Focusable, FontWeight, IntoElement, ParentElement, Render,
    Styled, Window,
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
        let (keep_bg, confirm_close, show_ssh_config) = {
            let s = store.read(cx);
            (
                s.keep_running_in_background,
                s.confirm_close_tab,
                s.show_ssh_config_hosts,
            )
        };

        div()
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("settings", 15.0, rgb(BLUE_400)))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("General"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Configure application lifecycle, system tray, and tab confirmation behavior."),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .p_3p5()
                    .rounded_lg()
                    .bg(rgb(BG_SECONDARY))
                    .border_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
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
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Keep Running in Background (System Tray)"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Keep MCP Server, SSH tunnels, and sessions alive in the system tray when closing the window."),
                                    ),
                            )
                            .child(toggle_switch(
                                "gen-toggle-bg",
                                keep_bg,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_keep_running_in_background(!keep_bg, cx);
                                    });
                                },
                            )),
                    )
                    .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_GRAY_800)))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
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
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Confirm Before Closing Active Tabs"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Prompt for confirmation before closing tabs with active running sessions."),
                                    ),
                            )
                            .child(toggle_switch(
                                "gen-toggle-confirm-close",
                                confirm_close,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_confirm_close_tab(!confirm_close, cx);
                                    });
                                },
                            )),
                    )
                    .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_GRAY_800)))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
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
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Show ~/.ssh/config Hosts"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Display hosts imported from ~/.ssh/config in the SSH Profiles drawer."),
                                    ),
                            )
                            .child(toggle_switch(
                                "gen-toggle-ssh-config",
                                show_ssh_config,
                                move |_, cx| {
                                    app_store(cx).update(cx, |s, cx| {
                                        s.set_show_ssh_config_hosts(!show_ssh_config, cx);
                                    });
                                },
                            )),
                    ),
            )
    }
}
