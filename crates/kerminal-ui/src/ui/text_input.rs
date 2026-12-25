// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::Theme;
use crate::ui::icon::icon;
use crate::ui::size::ControlSize;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, Bounds, ClipboardItem, Context, ElementInputHandler,
    EntityInputHandler, FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Pixels, Render, Styled, UTF16Selection, Window,
};
use parking_lot::Mutex;
use std::ops::Range;
use std::sync::Arc;
use zeroize::Zeroize;

#[derive(Clone, Debug)]
pub enum TextInputAction {
    Changed,
    Submit(String),
    Escape,
    ArrowUp,
    ArrowDown,
}

/// Reusable GPUI single-line text input.
/// Supports selection (`Ctrl+A`, `Shift+Left/Right/Home/End`, double-click),
/// clipboard (`Ctrl+C`/`X`/`V`), cursor navigation, and IME (`fcitx5`).
pub struct TextInput {
    focus_handle: FocusHandle,
    value: String,
    cursor: usize,
    anchor: Option<usize>,
    placeholder: String,
    is_password: bool,
    allow_newlines: bool,
    size: ControlSize,
    left_icon: Option<&'static str>,
    marked_text: Option<String>,
    bounds_ref: Arc<Mutex<Option<Bounds<Pixels>>>>,
    on_event: Option<Arc<dyn Fn(TextInputAction, &mut Window, &mut App) + Send + Sync>>,
}

impl TextInput {
    pub fn new(placeholder: impl Into<String>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            value: String::new(),
            cursor: 0,
            anchor: None,
            placeholder: placeholder.into(),
            is_password: false,
            allow_newlines: false,
            size: ControlSize::Md,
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

    pub fn multiline(mut self, allow: bool) -> Self {
        self.allow_newlines = allow;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = ControlSize::Sm;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn xs(mut self) -> Self {
        self.size = ControlSize::Xs;
        self
    }

    pub fn sm(mut self) -> Self {
        self.size = ControlSize::Sm;
        self
    }

    pub fn md(mut self) -> Self {
        self.size = ControlSize::Md;
        self
    }

    pub fn lg(mut self) -> Self {
        self.size = ControlSize::Lg;
        self
    }

    pub fn xl(mut self) -> Self {
        self.size = ControlSize::Xl;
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
        self.cursor = self.char_len();
        self.anchor = None;
        self.marked_text = None;
        cx.notify();
    }

    fn char_len(&self) -> usize {
        self.value.chars().count()
    }

    fn byte_idx(&self, char_pos: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_pos)
            .map(|(i, _)| i)
            .unwrap_or(self.value.len())
    }

    fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.cursor {
            None
        } else if anchor < self.cursor {
            Some((anchor, self.cursor))
        } else {
            Some((self.cursor, anchor))
        }
    }

    fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection_range()?;
        let b0 = self.byte_idx(start);
        let b1 = self.byte_idx(end);
        Some(self.value[b0..b1].to_string())
    }

    fn delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.selection_range() else {
            return false;
        };
        let b0 = self.byte_idx(start);
        let b1 = self.byte_idx(end);
        self.value.replace_range(b0..b1, "");
        self.cursor = start;
        self.anchor = None;
        true
    }

    fn insert_text(&mut self, text: &str) {
        self.delete_selection();
        let b = self.byte_idx(self.cursor);
        self.value.insert_str(b, text);
        self.cursor += text.chars().count();
        self.anchor = None;
    }

    fn move_cursor(&mut self, next: usize, extend_selection: bool) {
        let clamped = next.min(self.char_len());
        if extend_selection {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = clamped;
    }

    fn emit(&self, action: TextInputAction, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cb) = self.on_event.clone() {
            window.defer(cx, move |window, cx| {
                cb(action, window, cx);
            });
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let shift = ks.modifiers.shift;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;

        match ks.key.as_str() {
            "a" | "A" if ctrl => {
                self.anchor = Some(0);
                self.cursor = self.char_len();
                cx.notify();
                cx.stop_propagation();
            }
            "c" | "C" if ctrl => {
                if !self.is_password {
                    if let Some(sel) = self.selected_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                    }
                }
                cx.stop_propagation();
            }
            "x" | "X" if ctrl => {
                if !self.is_password {
                    if let Some(sel) = self.selected_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                    }
                }
                if self.delete_selection() {
                    self.emit(TextInputAction::Changed, window, cx);
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "v" | "V" if ctrl => {
                if let Some(item) = cx.read_from_clipboard() {
                    if let Some(text) = item.text() {
                        let cleaned = if self.allow_newlines {
                            text.replace("\r\n", "\n").replace('\r', "\n")
                        } else {
                            text.replace(['\r', '\n'], "")
                        };
                        self.insert_text(&cleaned);
                        self.emit(TextInputAction::Changed, window, cx);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
            }
            "u" | "U" if ctrl => {
                if self.is_password {
                    self.value.zeroize();
                } else {
                    self.value.clear();
                }
                self.cursor = 0;
                self.anchor = None;
                self.emit(TextInputAction::Changed, window, cx);
                cx.notify();
                cx.stop_propagation();
            }
            "backspace" => {
                let changed = if self.delete_selection() {
                    true
                } else if self.cursor > 0 {
                    let prev = self.cursor - 1;
                    let b0 = self.byte_idx(prev);
                    let b1 = self.byte_idx(self.cursor);
                    self.value.replace_range(b0..b1, "");
                    self.cursor = prev;
                    true
                } else {
                    false
                };
                if changed {
                    self.emit(TextInputAction::Changed, window, cx);
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "delete" => {
                let changed = if self.delete_selection() {
                    true
                } else if self.cursor < self.char_len() {
                    let b0 = self.byte_idx(self.cursor);
                    let b1 = self.byte_idx(self.cursor + 1);
                    self.value.replace_range(b0..b1, "");
                    true
                } else {
                    false
                };
                if changed {
                    self.emit(TextInputAction::Changed, window, cx);
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                if !shift && self.selection_range().is_some() {
                    let (start, _) = self.selection_range().unwrap();
                    self.cursor = start;
                    self.anchor = None;
                } else {
                    self.move_cursor(self.cursor.saturating_sub(1), shift);
                }
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                if !shift && self.selection_range().is_some() {
                    let (_, end) = self.selection_range().unwrap();
                    self.cursor = end;
                    self.anchor = None;
                } else {
                    self.move_cursor(self.cursor + 1, shift);
                }
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.move_cursor(0, shift);
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.move_cursor(self.char_len(), shift);
                cx.notify();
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
            "tab" => {
                if shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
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
        if let Some((start_ch, end_ch)) = self.selection_range() {
            let start_utf16 = self.value[..self.byte_idx(start_ch)].encode_utf16().count();
            let end_utf16 = self.value[..self.byte_idx(end_ch)].encode_utf16().count();
            let reversed = self.anchor.is_some_and(|a| self.cursor < a);
            Some(UTF16Selection {
                range: start_utf16..end_utf16,
                reversed,
            })
        } else {
            let pos = self.value[..self.byte_idx(self.cursor)].encode_utf16().count();
            let extra = self
                .marked_text
                .as_ref()
                .map_or(0, |t| t.encode_utf16().count());
            Some(UTF16Selection {
                range: (pos + extra)..(pos + extra),
                reversed: false,
            })
        }
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_text.as_ref().map(|t| {
            let start = self.value[..self.byte_idx(self.cursor)].encode_utf16().count();
            start..(start + t.encode_utf16().count())
        })
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_text = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        if let Some(range) = range_utf16 {
            let max_utf16 = self.value.encode_utf16().count();
            if range.start <= range.end && range.end <= max_utf16 {
                let mut utf16_acc = 0usize;
                let mut start_char = self.char_len();
                let mut end_char = self.char_len();
                for (ci, ch) in self.value.chars().enumerate() {
                    if utf16_acc == range.start {
                        start_char = ci;
                    }
                    if utf16_acc == range.end {
                        end_char = ci;
                        break;
                    }
                    utf16_acc += ch.len_utf16();
                    if utf16_acc == range.end {
                        end_char = ci + 1;
                        break;
                    }
                }
                if start_char < end_char {
                    let b0 = self.byte_idx(start_char);
                    let b1 = self.byte_idx(end_char);
                    self.value.replace_range(b0..b1, "");
                    self.cursor = start_char;
                    self.anchor = None;
                }
            }
        }
        if !new_text.is_empty() {
            let cleaned = if self.allow_newlines {
                new_text.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                new_text.replace(['\r', '\n'], "")
            };
            self.insert_text(&cleaned);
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
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let mut b = self.bounds_ref.lock().unwrap_or(bounds);
        let offset_x = px(((range_utf16.start as f32) * 7.5).min(f32::from(b.size.width) * 0.8));
        b.origin.x += offset_x;
        Some(b)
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

impl Drop for TextInput {
    fn drop(&mut self) {
        if self.is_password {
            self.value.zeroize();
        }
        if let Some(ref mut m) = self.marked_text {
            m.zeroize();
        }
    }
}

fn slice_chars(s: &str, start: usize, end: usize) -> String {
    s.chars().skip(start).take(end.saturating_sub(start)).collect()
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = &theme.colors;
        let is_focused = self.focus_handle.is_focused(window);
        let focus_handle = self.focus_handle.clone();
        let entity = cx.entity().clone();
        let bounds_ref = self.bounds_ref.clone();

        let rendered_str = if self.is_password {
            "•".repeat(self.char_len())
        } else if let Some(preedit) = &self.marked_text {
            let b = self.byte_idx(self.cursor);
            format!("{}{}{}", &self.value[..b], preedit, &self.value[b..])
        } else {
            self.value.clone()
        };

        let is_empty = rendered_str.is_empty();
        let selection = self.selection_range();

        let border_color: Hsla = if is_focused {
            c.border_focus.into()
        } else {
            c.border_input.into()
        };
        let border_hover = c.border_input_hover;
        let text_primary = c.text_primary;
        let text_muted = c.text_muted;
        let bg_input = c.bg_input;
        let sel_bg = c.accent_bg;

        let text_display = if is_empty {
            div()
                .whitespace_nowrap()
                .text_color(text_muted)
                .child(if is_focused {
                    format!("|{}", self.placeholder)
                } else {
                    self.placeholder.clone()
                })
                .into_any_element()
        } else if let Some((s0, s1)) = selection {
            let total = rendered_str.chars().count();
            let before = slice_chars(&rendered_str, 0, s0);
            let selected = slice_chars(&rendered_str, s0, s1);
            let after = slice_chars(&rendered_str, s1, total);
            div()
                .flex()
                .items_center()
                .whitespace_nowrap()
                .text_color(text_primary)
                .when(!before.is_empty(), |el| el.child(before))
                .child(
                    div()
                        .bg(sel_bg)
                        .rounded_xs()
                        .text_color(text_primary)
                        .child(selected),
                )
                .when(!after.is_empty(), |el| el.child(after))
                .into_any_element()
        } else {
            let cur = self.cursor.min(rendered_str.chars().count());
            let shown = if is_focused {
                let total = rendered_str.chars().count();
                format!(
                    "{}|{}",
                    slice_chars(&rendered_str, 0, cur),
                    slice_chars(&rendered_str, cur, total)
                )
            } else {
                rendered_str
            };
            div()
                .whitespace_nowrap()
                .text_color(text_primary)
                .child(shown)
                .into_any_element()
        };

        let ctrl_size = self.size;
        let icon_size = ctrl_size.icon_size_px();

        div()
            .w_full()
            .when(!self.allow_newlines, |el| {
                el.h(px(ctrl_size.height_px()))
                    .line_height(px(ctrl_size.font_size_px()))
            })
            .when(self.allow_newlines, |el| {
                el.min_h(px(ctrl_size.height_px())).py_1p5()
            })
            .px(px(ctrl_size.padding_x_px()))
            .rounded(px(ctrl_size.radius_px()))
            .text_size(px(ctrl_size.font_size_px()))
            .bg(bg_input)
            .border_1()
            .border_color(border_color)
            .hover(move |s| {
                if is_focused {
                    s
                } else {
                    s.border_color(border_hover)
                }
            })
            .flex()
            .items_center()
            .gap(px(ctrl_size.gap_px()))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    if ev.click_count >= 2 && !this.value.is_empty() {
                        this.anchor = Some(0);
                        this.cursor = this.char_len();
                    } else {
                        this.anchor = None;
                        this.cursor = this.char_len();
                    }
                    cx.notify();
                }),
            )
            .when_some(self.left_icon, |el, name| {
                el.child(icon(name, icon_size, text_muted))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .overflow_hidden()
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
                    .child(text_display),
            )
    }
}
