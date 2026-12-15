// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::terminal::element::TerminalElement;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, ClipboardItem, Context, CursorStyle, Focusable, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, Styled, Window,
};
use kerminal_core::models::terminal::ResizeTerminalRequest;
use std::sync::Arc;

use super::TerminalView;

impl Render for TerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = app_store(cx).read(cx);
        let palette = store.settings.palette.clone();
        let font_family = SharedString::from(store.settings.font_family.clone());
        let font_size = px(store.settings.effective_font_size());

        let entity = cx.entity().clone();
        let manager = self.terminal_manager.clone();
        let tokio_rt = self.tokio_rt.clone();
        let tid = self.terminal_id.clone();

        let on_resize: Arc<dyn Fn(u16, u16)> = Arc::new(move |new_cols, new_rows| {
            let m = manager.clone();
            let id = tid.clone();
            tokio_rt.spawn(async move {
                let _ = m
                    .resize_terminal(ResizeTerminalRequest {
                        terminal_id: id,
                        cols: new_cols,
                        rows: new_rows,
                    })
                    .await;
            });
        });

        let hovered_span = self
            .hovered_link
            .as_ref()
            .map(|(spans, _)| spans.clone())
            .unwrap_or_default();

        let cursor_style = if !hovered_span.is_empty() {
            CursorStyle::PointingHand
        } else {
            CursorStyle::IBeam
        };

        let is_recording = self.session.is_recording();
        let vi_active = self.copy_mode.is_active();
        let vi_mode_label = self.copy_mode.mode_label();
        let vi_cursor = self.copy_mode.cursor();
        let vi_cols = self.session.dimensions().0 as usize;
        let vi_selection = self.copy_mode.selection_bounds(vi_cols);
        let highlight_keywords = self.highlight_keywords;
        let qs_matches = self.quick_select_matches.clone();
        let qs_active = !qs_matches.is_empty();
        let metrics = *self.grid_metrics.lock();

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.background)
            .when(qs_active, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .right(if is_recording { px(118.0) } else { px(12.0) })
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(gpui::rgba(crate::theme::ui_tokens::BLUE_500_20))
                        .border_1()
                        .border_color(gpui::rgba(crate::theme::ui_tokens::BLUE_500_40))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .text_color(rgb(crate::theme::ui_tokens::ACCENT_BLUE))
                                .child("QUICK SELECT"),
                        )
                        .child(
                            div()
                                .text_color(rgb(crate::theme::ui_tokens::TEXT_MUTED))
                                .child("A–Z · click · Esc"),
                        ),
                )
            })
            .when(vi_active, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .right(if is_recording { px(118.0) } else { px(12.0) })
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(gpui::rgba(0xf59e0b33))
                        .border_1()
                        .border_color(gpui::rgba(0xf59e0b88))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(div().text_color(rgb(0xfbbf24)).child(vi_mode_label))
                        .child(
                            div()
                                .text_color(rgb(crate::theme::ui_tokens::TEXT_MUTED))
                                .child("hjkl · w/b · v/V · y · Esc"),
                        ),
                )
            })
            .when(is_recording, |el| {
                el.child(
                    div()
                        .id("terminal-rec-pill")
                        .absolute()
                        .top(px(8.0))
                        .right(px(12.0))
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(gpui::rgba(crate::theme::ui_tokens::DANGER_BG))
                        .border_1()
                        .border_color(gpui::rgba(crate::theme::ui_tokens::DANGER_BORDER))
                        .hover(|s| s.bg(gpui::rgba(crate::theme::ui_tokens::DANGER_BG_HOVER)))
                        .text_xs()
                        .text_color(rgb(crate::theme::ui_tokens::ROSE_TEXT))
                        .child("● REC  •  Stop")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.toggle_recording(cx);
                                cx.stop_propagation();
                            }),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .p_2()
                    .overflow_hidden()
                    .cursor(cursor_style)
                    .track_focus(&self.focus_handle)
                    .key_context("Terminal")
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_scroll_wheel(cx.listener(Self::on_scroll_wheel))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_mouse_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::on_mouse_up))
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .child(
                                TerminalElement::new(
                                    self.session.clone(),
                                    std::sync::Arc::new(crate::terminal::TerminalPalette {
                                        background: palette.background,
                                        foreground: palette.foreground,
                                        cursor: palette.cursor,
                                        accent: rgb(crate::theme::ui_tokens::ACCENT_BLUE).into(),
                                        ansi: palette.ansi,
                                        is_light: palette.is_light,
                                    }),
                                    font_family,
                                    font_size,
                                    self.focus_handle.clone(),
                                    entity,
                                    on_resize,
                                    self.cursor_bounds.clone(),
                                    self.grid_metrics.clone(),
                                    hovered_span,
                                )
                                .with_vi_overlay(vi_cursor, vi_selection)
                                .with_keyword_highlighting(highlight_keywords)
                                .with_ime_preedit(self.marked_text.clone()),
                            )
                            .when(qs_active, |el| {
                                el.children(qs_matches.into_iter().enumerate().map(
                                    |(idx, m)| {
                                        let left = metrics.cell_width * (m.start_col as f32);
                                        let top = metrics.line_height * (m.row as f32);
                                        let text = m.text.clone();
                                        let hint = m.hint.to_string();
                                        div()
                                            .id(SharedString::from(format!("qs-hint-{idx}")))
                                            .absolute()
                                            .left(left)
                                            .top(top)
                                            .px_1()
                                            .rounded_sm()
                                            .bg(rgb(crate::theme::ui_tokens::AMBER_TEXT))
                                            .border_1()
                                            .border_color(rgb(crate::theme::ui_tokens::BG_PRIMARY))
                                            .text_xs()
                                            .text_color(rgb(crate::theme::ui_tokens::BG_PRIMARY))
                                            .cursor_pointer()
                                            .shadow_md()
                                            .child(hint)
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(text.clone()),
                                                    );
                                                    app_store(cx).update(cx, |s, cx| {
                                                        s.push_toast(
                                                            ToastKind::Success,
                                                            format!("Copied: {text}"),
                                                            cx,
                                                        );
                                                    });
                                                    this.quick_select_matches.clear();
                                                    cx.notify();
                                                    cx.stop_propagation();
                                                }),
                                            )
                                    },
                                ))
                            }),
                    ),
            )
    }
}
