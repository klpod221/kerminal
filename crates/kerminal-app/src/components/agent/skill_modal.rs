// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Modal displaying versioned `SKILL.md` and System Prompt templates for AI agents.

use super::skill::{skill_markdown, system_prompt_text, KERMINAL_CTL_SKILL_VERSION};
use crate::state::{app_store, ToastKind};
use crate::palette::StatusPalette;
use crate::theme::Theme;
use crate::ui::{Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, App, ClipboardItem, Context, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GuideFormat {
    Skill,
    Prompt,
}

pub struct AgentSkillModal {
    format: GuideFormat,
    focus_handle: FocusHandle,
}

impl AgentSkillModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            format: GuideFormat::Skill,
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for AgentSkillModal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AgentSkillModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let p = StatusPalette::for_theme(&theme);
        let is_skill = self.format == GuideFormat::Skill;
        let content = if is_skill {
            skill_markdown()
        } else {
            system_prompt_text()
        };
        let copy_content = content.clone();
        let copy_label = if is_skill { "Copy SKILL.md" } else { "Copy Prompt" };

        let ent_tab_skill = cx.entity().clone();
        let ent_tab_prompt = cx.entity().clone();

        let body = div()
            .flex_1()
            .min_h_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    app_store(cx).update(cx, |s, cx| s.close_modal(cx));
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .p_0p5()
                            .rounded_md()
                            .bg(c.bg_secondary)
                            .border_1()
                            .border_color(c.border_subtle)
                            .child(
                                div()
                                    .id("agent-guide-tab-skill")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(if is_skill {
                                        c.bg_tertiary
                                    } else {
                                        c.bg_secondary
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_skill {
                                        c.text_primary
                                    } else {
                                        c.text_dim
                                    })
                                    .child("SKILL.md (Skill Format)")
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        ent_tab_skill.update(cx, |this, cx| {
                                            this.format = GuideFormat::Skill;
                                            cx.notify();
                                        });
                                        cx.stop_propagation();
                                    }),
                            )
                            .child(
                                div()
                                    .id("agent-guide-tab-prompt")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .bg(if !is_skill {
                                        c.bg_tertiary
                                    } else {
                                        c.bg_secondary
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if !is_skill {
                                        c.text_primary
                                    } else {
                                        c.text_dim
                                    })
                                    .child("System Prompt (Prompt Format)")
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        ent_tab_prompt.update(cx, |this, cx| {
                                            this.format = GuideFormat::Prompt;
                                            cx.notify();
                                        });
                                        cx.stop_propagation();
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_full()
                            .bg(c.bg_secondary)
                            .border_1()
                            .border_color(c.border_subtle)
                            .text_xs()
                            .text_color(p.success_text)
                            .child(format!("v{KERMINAL_CTL_SKILL_VERSION}")),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c.text_dim)
                    .when(is_skill, |el| {
                        el.child("Save as `kerminal-ctl/SKILL.md` in your AI CLI's skills folder.")
                    })
                    .when(!is_skill, |el| {
                        el.child("Paste into your custom AI CLI's system prompt or project instructions (e.g. AGENTS.md).")
                    }),
            )
            .child(
                div()
                    .id("agent-guide-scroll")
                    .flex_1()
                    .min_h_0()
                    .p_3()
                    .rounded_md()
                    .bg(c.bg_secondary)
                    .border_1()
                    .border_color(c.border_subtle)
                    .overflow_y_scroll()
                    .text_xs()
                    .text_color(c.text_secondary)
                    .child(content),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .child(Button::new("agent-guide-close", "Close").on_click(|_, cx| {
                app_store(cx).update(cx, |s, cx| s.close_modal(cx));
            }))
            .child(Button::new("agent-guide-copy", copy_label).primary().on_click(
                move |_, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy_content.clone()));
                    app_store(cx).update(cx, |s, cx| {
                        s.push_toast(
                            ToastKind::Success,
                            format!("Copied kerminal-ctl (v{KERMINAL_CTL_SKILL_VERSION}) to clipboard"),
                            cx,
                        );
                    });
                },
            ));

        Modal::new(
            "Kerminal Agent Skill & Prompt",
            px(640.0),
            px(520.0),
            body,
        )
        .icon("bot")
        .footer(footer)
        .on_close(|_, cx| {
            app_store(cx).update(cx, |s, cx| s.close_modal(cx));
        })
        .into_any_element()
    }
}
