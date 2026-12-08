// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod buffer;
pub mod syntax;

use crate::theme::ui_tokens::*;
use crate::ui::badge::Badge;
use crate::ui::button::Button;
use crate::ui::text_input::{TextInput, TextInputAction};
use buffer::{CodeBuffer, TextPos};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, uniform_list, AnyElement, App, AppContext, Bounds, ClipboardItem, Context,
    ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Render,
    ScrollStrategy, SharedString, Styled, UTF16Selection, UniformListScrollHandle, Window,
};
use parking_lot::Mutex;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;
use syntax::{token_color, tokenize_line, Language, Token};

type SaveHandler = Arc<dyn Fn(&mut Window, &mut App) + Send + Sync>;

/// Multi-line GPUI code editor with line numbers, syntax highlighting, find/replace,
/// undo/redo, clipboard, selection, and IME support.
pub struct CodeEditor {
    focus_handle: FocusHandle,
    scroll_handle: UniformListScrollHandle,
    buffer: CodeBuffer,
    language: Language,
    read_only: bool,
    find_open: bool,
    find_input: Entity<TextInput>,
    replace_input: Entity<TextInput>,
    current_match: usize,
    marked_text: Option<String>,
    bounds_ref: Arc<Mutex<Option<Bounds<Pixels>>>>,
    token_cache: Mutex<HashMap<u64, Vec<Token>>>,
    on_save: Option<SaveHandler>,
}

impl CodeEditor {
    pub fn new(content: &str, filename: &str, cx: &mut Context<Self>) -> Self {
        let ent_find = cx.entity().clone();
        let find_input = cx.new(|cx| {
            TextInput::new("Find...", cx)
                .compact()
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Changed => {
                        ent_find.update(cx, |this, cx| {
                            this.current_match = 0;
                            cx.notify();
                        });
                    }
                    TextInputAction::Submit(_) => {
                        ent_find.update(cx, |this, cx| this.next_match(cx));
                    }
                    TextInputAction::Escape => {
                        ent_find.update(cx, |this, cx| {
                            this.find_open = false;
                            cx.notify();
                        });
                    }
                    _ => {}
                })
        });

        let ent_rep = cx.entity().clone();
        let replace_input = cx.new(|cx| {
            TextInput::new("Replace...", cx)
                .compact()
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Escape) {
                        ent_rep.update(cx, |this, cx| {
                            this.find_open = false;
                            cx.notify();
                        });
                    }
                })
        });

        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll_handle: UniformListScrollHandle::new(),
            buffer: CodeBuffer::from_str(content),
            language: Language::from_filename(filename),
            read_only: false,
            find_open: false,
            find_input,
            replace_input,
            current_match: 0,
            marked_text: None,
            bounds_ref: Arc::new(Mutex::new(None)),
            token_cache: Mutex::new(HashMap::new()),
            on_save: None,
        }
    }

    pub fn read_only(mut self, ro: bool) -> Self {
        self.read_only = ro;
        self
    }

    pub fn with_on_save(
        mut self,
        handler: impl Fn(&mut Window, &mut App) + Send + Sync + 'static,
    ) -> Self {
        self.on_save = Some(Arc::new(handler));
        self
    }

    pub fn content(&self) -> String {
        self.buffer.text()
    }

    pub fn is_dirty(&self) -> bool {
        self.buffer.is_dirty()
    }

    pub fn mark_saved(&mut self, cx: &mut Context<Self>) {
        self.buffer.mark_saved();
        cx.notify();
    }

    pub fn reset_content(&mut self, content: &str, cx: &mut Context<Self>) {
        self.buffer.reset(content);
        cx.notify();
    }

    fn current_matches(&self, cx: &App) -> Vec<(usize, usize, usize)> {
        let q = self.find_input.read(cx).value();
        self.buffer.find_matches(q, false)
    }

    fn next_match(&mut self, cx: &mut Context<Self>) {
        let matches = self.current_matches(cx);
        if matches.is_empty() {
            return;
        }
        self.current_match = (self.current_match + 1) % matches.len();
        let (line, col, _) = matches[self.current_match];
        self.buffer.set_cursor(TextPos::new(line, col), false);
        self.scroll_handle
            .scroll_to_item(line, ScrollStrategy::Center);
        cx.notify();
    }

    fn prev_match(&mut self, cx: &mut Context<Self>) {
        let matches = self.current_matches(cx);
        if matches.is_empty() {
            return;
        }
        self.current_match = if self.current_match == 0 {
            matches.len() - 1
        } else {
            self.current_match - 1
        };
        let (line, col, _) = matches[self.current_match];
        self.buffer.set_cursor(TextPos::new(line, col), false);
        self.scroll_handle
            .scroll_to_item(line, ScrollStrategy::Center);
        cx.notify();
    }

    fn replace_current(&mut self, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let matches = self.current_matches(cx);
        if matches.is_empty() {
            return;
        }
        let idx = self.current_match.min(matches.len() - 1);
        let (line, c0, c1) = matches[idx];
        let rep = self.replace_input.read(cx).value().to_string();
        self.buffer.replace_match(line, c0, c1, &rep);
        cx.notify();
    }

    fn replace_all(&mut self, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let q = self.find_input.read(cx).value().to_string();
        let rep = self.replace_input.read(cx).value().to_string();
        if self.buffer.replace_all(&q, &rep, false) > 0 {
            self.current_match = 0;
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;

        if ctrl {
            match key {
                "s" => {
                    if let Some(cb) = &self.on_save {
                        let cb = cb.clone();
                        cb(window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "f" => {
                    self.find_open = !self.find_open;
                    if self.find_open {
                        let fh = self.find_input.read(cx).focus_handle(cx);
                        window.focus(&fh);
                    }
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "a" => {
                    self.buffer.select_all();
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "c" => {
                    if let Some(sel) = self.buffer.selected_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                    }
                    cx.stop_propagation();
                    return;
                }
                "x" => {
                    if let Some(sel) = self.buffer.selected_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                        if !self.read_only {
                            self.buffer.backspace();
                            cx.notify();
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "v" => {
                    if !self.read_only {
                        if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                            self.buffer.insert_text(&text);
                            cx.notify();
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "z" | "Z" => {
                    if !self.read_only {
                        let changed = if shift {
                            self.buffer.redo()
                        } else {
                            self.buffer.undo()
                        };
                        if changed {
                            cx.notify();
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "y" => {
                    if !self.read_only && self.buffer.redo() {
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        match key {
            "left" => {
                self.buffer.move_left(shift);
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                self.buffer.move_right(shift);
                cx.notify();
                cx.stop_propagation();
            }
            "up" => {
                self.buffer.move_up(shift);
                self.scroll_handle
                    .scroll_to_item(self.buffer.cursor().line, ScrollStrategy::Center);
                cx.notify();
                cx.stop_propagation();
            }
            "down" => {
                self.buffer.move_down(shift);
                self.scroll_handle
                    .scroll_to_item(self.buffer.cursor().line, ScrollStrategy::Center);
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.buffer.move_home(shift);
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.buffer.move_end(shift);
                cx.notify();
                cx.stop_propagation();
            }
            "pageup" => {
                self.buffer.move_page_up(20, shift);
                self.scroll_handle
                    .scroll_to_item(self.buffer.cursor().line, ScrollStrategy::Center);
                cx.notify();
                cx.stop_propagation();
            }
            "pagedown" => {
                self.buffer.move_page_down(20, shift);
                self.scroll_handle
                    .scroll_to_item(self.buffer.cursor().line, ScrollStrategy::Center);
                cx.notify();
                cx.stop_propagation();
            }
            "backspace" if !self.read_only => {
                self.buffer.backspace();
                cx.notify();
                cx.stop_propagation();
            }
            "delete" if !self.read_only => {
                self.buffer.delete();
                cx.notify();
                cx.stop_propagation();
            }
            "enter" if !self.read_only => {
                self.buffer.insert_newline();
                self.scroll_handle
                    .scroll_to_item(self.buffer.cursor().line, ScrollStrategy::Center);
                cx.notify();
                cx.stop_propagation();
            }
            "tab" if !self.read_only => {
                self.buffer.insert_tab();
                cx.notify();
                cx.stop_propagation();
            }
            "escape" if self.find_open => {
                self.find_open = false;
                cx.notify();
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn render_find_bar(&self, matches_len: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let ent = cx.entity().clone();
        let ent_prev = ent.clone();
        let ent_next = ent.clone();
        let ent_rep = ent.clone();
        let ent_rep_all = ent.clone();
        let ent_close = ent;

        let match_label = if matches_len == 0 {
            "0/0".to_string()
        } else {
            format!("{}/{}", (self.current_match % matches_len) + 1, matches_len)
        };

        div()
            .px_3()
            .py_1p5()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex().w(px(200.0)).child(self.find_input.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .min_w(px(36.0))
                    .child(match_label),
            )
            .child(
                Button::icon_only("ce-find-prev", "chevron-up").on_click(move |_, cx| {
                    ent_prev.update(cx, |this, cx| this.prev_match(cx));
                }),
            )
            .child(
                Button::icon_only("ce-find-next", "chevron-down").on_click(move |_, cx| {
                    ent_next.update(cx, |this, cx| this.next_match(cx));
                }),
            )
            .when(!self.read_only, |el| {
                el.child(div().flex().w(px(180.0)).child(self.replace_input.clone()))
                    .child(
                        Button::new("ce-replace-one", "Replace")
                            .ghost()
                            .on_click(move |_, cx| {
                                ent_rep.update(cx, |this, cx| this.replace_current(cx));
                            }),
                    )
                    .child(
                        Button::new("ce-replace-all", "All")
                            .ghost()
                            .on_click(move |_, cx| {
                                ent_rep_all.update(cx, |this, cx| this.replace_all(cx));
                            }),
                    )
            })
            .child(div().flex_1())
            .child(
                Button::icon_only("ce-find-close", "x").on_click(move |_, cx| {
                    ent_close.update(cx, |this, cx| {
                        this.find_open = false;
                        cx.notify();
                    });
                }),
            )
    }

    fn render_line_content(
        &self,
        line_idx: usize,
        line: &str,
        is_focused: bool,
        sel: Option<(TextPos, TextPos)>,
    ) -> AnyElement {
        let cursor = self.buffer.cursor();
        let is_cursor_line = cursor.line == line_idx;
        let line_has_sel = sel.is_some_and(|(s, e)| line_idx >= s.line && line_idx <= e.line);

        if line_has_sel || (is_focused && is_cursor_line) {
            let chars: Vec<char> = line.chars().collect();
            let sel_range = sel.and_then(|(s, e)| {
                if line_idx < s.line || line_idx > e.line {
                    None
                } else {
                    let c0 = if line_idx == s.line { s.col } else { 0 };
                    let c1 = if line_idx == e.line { e.col } else { chars.len() };
                    Some((c0.min(chars.len()), c1.min(chars.len())))
                }
            });

            if let Some((c0, c1)) = sel_range {
                let before: String = chars[..c0].iter().collect();
                let mid: String = chars[c0..c1].iter().collect();
                let after: String = chars[c1..].iter().collect();
                return div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .text_color(rgb(TEXT_PRIMARY))
                    .when(!before.is_empty(), |el| el.child(before))
                    .child(
                        div()
                            .bg(rgba(BLUE_500_40))
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(if mid.is_empty() { " ".to_string() } else { mid }),
                    )
                    .when(!after.is_empty(), |el| el.child(after))
                    .into_any_element();
            }

            if is_focused && is_cursor_line {
                let col = cursor.col.min(chars.len());
                let before: String = chars[..col].iter().collect();
                let after: String = chars[col..].iter().collect();
                let preedit = self.marked_text.clone();
                return div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .when(!before.is_empty(), |el| {
                        el.child(div().text_color(rgb(TEXT_PRIMARY)).child(before))
                    })
                    .when_some(preedit, |el, p| {
                        el.child(
                            div()
                                .text_color(rgb(TEXT_PRIMARY))
                                .underline()
                                .child(p),
                        )
                    })
                    .child(div().w(px(1.5)).h(px(15.0)).bg(rgb(ACCENT_BLUE)))
                    .when(!after.is_empty(), |el| {
                        el.child(div().text_color(rgb(TEXT_PRIMARY)).child(after))
                    })
                    .into_any_element();
            }
        }

        let tokens = {
            let mut hasher = DefaultHasher::new();
            line.hash(&mut hasher);
            (self.language as u8).hash(&mut hasher);
            let key = hasher.finish();
            let mut cache = self.token_cache.lock();
            if let Some(cached) = cache.get(&key) {
                cached.clone()
            } else {
                let computed = tokenize_line(line, self.language);
                if cache.len() >= 8192 {
                    cache.clear();
                }
                cache.insert(key, computed.clone());
                computed
            }
        };
        if tokens.is_empty() {
            return div().flex_1().min_w_0().child(" ").into_any_element();
        }
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .whitespace_nowrap()
            .children(tokens.into_iter().map(|tok| {
                div()
                    .text_color(rgb(token_color(tok.kind)))
                    .child(tok.text)
            }))
            .into_any_element()
    }
}

impl Focusable for CodeEditor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for CodeEditor {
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
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_text
            .as_ref()
            .map(|t| 0..t.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_text = None;
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        if !self.read_only && !new_text.is_empty() {
            self.buffer.insert_text(new_text);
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
        self.bounds_ref.lock().or(Some(bounds))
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

impl Render for CodeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        let focus_handle = self.focus_handle.clone();
        let entity = cx.entity().clone();
        let bounds_ref = self.bounds_ref.clone();
        let cursor = self.buffer.cursor();
        let total_lines = self.buffer.lines().len();
        let matches = if self.find_open {
            self.current_matches(cx)
        } else {
            Vec::new()
        };
        let matches_len = matches.len();
        let matches = Arc::new(matches);

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .rounded_lg()
            .border_1()
            .border_color(if is_focused {
                rgba(BORDER_FOCUS_RGBA)
            } else {
                rgba(BORDER_GRAY_800 << 8 | 0xff)
            })
            .bg(rgb(BG_PRIMARY))
            .overflow_hidden()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .when(self.find_open, |el| el.child(self.render_find_bar(matches_len, cx)))
            .child(
                div()
                    .id("code-editor-scroll")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .py_2()
                    .font_family("FiraCode Nerd Font")
                    .text_xs()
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
                        .absolute()
                        .inset_0()
                        .size_full(),
                    )
                    .child(
                        uniform_list(
                            "code-editor-list",
                            total_lines,
                            cx.processor(move |this, range: Range<usize>, window, cx| {
                                let focused = this.focus_handle.is_focused(window);
                                let sel = this.buffer.selection_range();
                                let cursor = this.buffer.cursor();
                                let lines = this.buffer.lines();
                                let ent_click = cx.entity().clone();

                                range
                                    .map(|idx| {
                                        let line = lines.get(idx).map(String::as_str).unwrap_or("");
                                        let is_active = idx == cursor.line;
                                        let has_match = matches.iter().any(|&(ml, _, _)| ml == idx);
                                        let ent_row = ent_click.clone();
                                        let line_char_len = line.chars().count();

                                        div()
                                            .id(SharedString::from(format!("ce-line-{idx}")))
                                            .w_full()
                                            .h(px(20.0))
                                            .px_2()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .when(is_active, |el| el.bg(rgba(ZINC_800_70)))
                                            .when(!is_active && has_match, |el| el.bg(rgba(AMBER_BG)))
                                            .child(
                                                div()
                                                    .w(px(42.0))
                                                    .flex_shrink_0()
                                                    .text_right()
                                                    .text_color(if is_active {
                                                        rgb(TEXT_SECONDARY)
                                                    } else {
                                                        rgb(TEXT_DIM)
                                                    })
                                                    .child(format!("{}", idx + 1)),
                                            )
                                            .child(this.render_line_content(idx, line, focused, sel))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                move |_, window, cx| {
                                                    ent_row.update(cx, |this, cx| {
                                                        window.focus(&this.focus_handle);
                                                        this.buffer.set_cursor(
                                                            TextPos::new(idx, line_char_len),
                                                            false,
                                                        );
                                                        cx.notify();
                                                    });
                                                },
                                            )
                                    })
                                    .collect()
                            }),
                        )
                        .track_scroll(self.scroll_handle.clone())
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .h(px(26.0))
                    .px_3()
                    .bg(rgb(BG_SECONDARY))
                    .border_t_1()
                    .border_color(rgb(BORDER_GRAY_800))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(format!("Ln {}, Col {}", cursor.line + 1, cursor.col + 1))
                            .child(format!("{total_lines} lines"))
                            .when(self.buffer.is_dirty(), |el| {
                                el.child(Badge::new("Modified").accent())
                            })
                            .when(self.read_only, |el| el.child(Badge::new("Read-only"))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(self.language.display_name())
                            .child("UTF-8"),
                    ),
            )
    }
}
