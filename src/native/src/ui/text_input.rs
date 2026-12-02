// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon::icon;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, App, Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle,
    Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    Pixels, Render, Styled, UTF16Selection, Window,
};
use parking_lot::Mutex;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum TextInputAction {
    Changed,
    Submit(String),
    Escape,
    ArrowUp,
    ArrowDown,
}

/// Reusable GPUI single-line text input matching `src/vue/components/ui/Input.vue`.
pub struct TextInput {
    focus_handle: FocusHandle,
    value: String,
    placeholder: String,
    is_password: bool,
    left_icon: Option<&'static str>,
    marked_text: Option<String>,
    bounds_ref: Arc<Mutex<Option<Bounds<Pixels>>>>,
    on_event: Option<Arc<dyn Fn(TextInputAction, &mut Window, &mut App) + Send + Sync>>,
}

impl TextInput {
    pub fn new(placeholder: impl Into<String>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            value: String::new(),
            placeholder: placeholder.into(),
            is_password: false,
            left_icon: None,
            marked_text: None,
            bounds_ref: Arc::new(Mutex::new(None)),
            on_event: None,
        }
    }

    pub fn password(mut self, is_password: bool) -> Self {
        self.is_password = is_password;
        self
    }

    pub fn with_left_icon(mut self, icon_name: &'static str) -> Self {
        self.left_icon = Some(icon_name);
        self
    }

    pub fn with_on_event(
        mut self,
        handler: impl Fn(TextInputAction, &mut Window, &mut App) + Send + Sync + 'static,
    ) -> Self {
        self.on_event = Some(Arc::new(handler));
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.marked_text = None;
        cx.notify();
    }

    fn emit(&self, action: TextInputAction, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cb) = &self.on_event {
            cb(action, window, cx);
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        match ks.key.as_str() {
            "backspace" => {
                if self.value.pop().is_some() {
                    self.emit(TextInputAction::Changed, window, cx);
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "enter" => {
                let val = self.value.clone();
                self.emit(TextInputAction::Submit(val), window, cx);
                cx.stop_propagation();
            }
            "escape" => {
                self.emit(TextInputAction::Escape, window, cx);
                cx.stop_propagation();
            }
            "up" => {
                self.emit(TextInputAction::ArrowUp, window, cx);
                cx.stop_propagation();
            }
            "down" => {
                self.emit(TextInputAction::ArrowDown, window, cx);
                cx.stop_propagation();
            }
            "u" | "U" if ks.modifiers.control => {
                self.value.clear();
                self.emit(TextInputAction::Changed, window, cx);
                cx.notify();
                cx.stop_propagation();
            }
            "v" | "V" if ks.modifiers.control => {
                if let Some(item) = cx.read_from_clipboard() {
                    if let Some(text) = item.text() {
                        let cleaned = text.replace(['\r', '\n'], "");
                        self.value.push_str(&cleaned);
                        self.emit(TextInputAction::Changed, window, cx);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        self.marked_text.clone()
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let len = self.value.encode_utf16().count();
        Some(UTF16Selection {
            range: len..len,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_text.as_ref().map(|t| {
            let start = self.value.encode_utf16().count();
            start..(start + t.encode_utf16().count())
        })
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_text = None;
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        if !new_text.is_empty() {
            let cleaned = new_text.replace(['\r', '\n'], "");
            self.value.push_str(&cleaned);
            self.emit(TextInputAction::Changed, window, cx);
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = if new_text.is_empty() {
            None
        } else {
            Some(new_text.to_string())
        };
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(self.bounds_ref.lock().unwrap_or(bounds))
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let entity = cx.entity().clone();
        let focus_handle = self.focus_handle.clone();
        let bounds_ref = self.bounds_ref.clone();

        let display_text = if self.value.is_empty() && self.marked_text.is_none() {
            None
        } else if self.is_password {
            let count = self.value.chars().count();
            Some("•".repeat(count))
        } else if let Some(preedit) = &self.marked_text {
            Some(format!("{}{}", self.value, preedit))
        } else {
            Some(self.value.clone())
        };

        let border_color: Hsla = if is_focused {
            rgba(BORDER_FOCUS_RGBA).into()
        } else {
            rgb(BORDER_INPUT).into()
        };

        div()
            .w_full()
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(rgb(BG_INPUT))
            .border_1()
            .border_color(border_color)
            .hover(move |s| {
                if is_focused {
                    s
                } else {
                    s.border_color(rgb(BORDER_INPUT_HOVER))
                }
            })
            .text_sm()
            .flex()
            .items_center()
            .gap_2()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, _| {
                    window.focus(&this.focus_handle);
                }),
            )
            .when_some(self.left_icon, |el, name| {
                el.child(icon(name, 15.0, rgb(TEXT_MUTED)))
            })
            .child(
                div()
                    .flex_1()
                    .relative()
                    .child(
                        gpui::canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                *bounds_ref.lock() = Some(bounds);
                                window.handle_input(
                                    &focus_handle,
                                    ElementInputHandler::new(bounds, entity.clone()),
                                    cx,
                                );
                            },
                        )
                        .h(px(0.0))
                        .w_full(),
                    )
                    .child(match display_text {
                        Some(txt) => div()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(if is_focused { format!("{txt}|") } else { txt }),
                        None => div().text_color(rgb(TEXT_MUTED)).child(if is_focused {
                            format!("|{}", self.placeholder)
                        } else {
                            self.placeholder.clone()
                        }),
                    }),
            )
    }
}
