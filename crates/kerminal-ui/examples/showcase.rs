// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Interactive showcase ("mini Storybook") for `kerminal-ui` / `klpod221-ui`.
//!
//! Run with:
//! `cargo run -p kerminal-ui --example showcase`

use gpui::{
    div, px, size, App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, TaskExt, Window, WindowBounds,
    WindowOptions,
};
use kerminal_ui::theme::{ui_tokens, Theme};
use kerminal_ui::ui::{
    alert_box, checkbox, toggle_switch, AlertKind, Badge, Button, ControlSize, TextInput,
};

const ACCENTS: &[(&str, u32)] = &[
    ("Cyan", 0x0284c7),
    ("Violet", 0x8b5cf6),
    ("Emerald", 0x10b981),
    ("Amber", 0xf59e0b),
    ("Rose", 0xf43f5e),
];

struct Showcase {
    is_light: bool,
    accent_hex: u32,
    input_sm: Entity<TextInput>,
    input_md: Entity<TextInput>,
    input_lg: Entity<TextInput>,
    checked: bool,
    toggled: bool,
}

impl Showcase {
    fn new(cx: &mut Context<Self>) -> Self {
        let input_sm = cx.new(|cx| TextInput::new("Search (Sm)...", cx).sm());
        let input_md = cx.new(|cx| TextInput::new("Hostname or URL (Md)...", cx).md());
        let input_lg = cx.new(|cx| TextInput::new("Project name (Lg)...", cx).lg());
        Self {
            is_light: false,
            accent_hex: ACCENTS[0].1,
            input_sm,
            input_md,
            input_lg,
            checked: true,
            toggled: true,
        }
    }

    fn apply_theme(&self, cx: &mut App) {
        ui_tokens::set_light_theme(self.is_light);
        let base = if self.is_light {
            Theme::light()
        } else {
            Theme::dark()
        };
        cx.set_global(base.with_accent(self.accent_hex).with_resolved_ui_font(cx));
    }

    fn section_card(title: &str, theme: &Theme, content: impl IntoElement) -> impl IntoElement {
        let c = &theme.colors;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .bg(c.bg_secondary)
            .border_1()
            .border_color(c.border_subtle)
            .child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c.text_muted)
                    .child(title.to_uppercase()),
            )
            .child(content)
    }
}

impl Render for Showcase {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = &theme.colors;
        let entity_mode = cx.entity().clone();
        let entity_check = cx.entity().clone();
        let entity_toggle = cx.entity().clone();

        let accent_buttons = ACCENTS.iter().map(|&(name, hex)| {
            let active = self.accent_hex == hex;
            let ent = cx.entity().clone();
            Button::new(format!("accent-{name}"), name)
                .sm()
                .active(active)
                .on_click(move |_, cx| {
                    ent.update(cx, |this, cx| {
                        this.accent_hex = hex;
                        this.apply_theme(cx);
                        cx.notify();
                    });
                })
        });

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .pb_3()
            .border_b_1()
            .border_color(c.border_subtle)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(c.text_primary)
                            .child("klpod221-ui Showcase"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("Dynamic Theme + Ant Design-style ControlSize (Xs..Xl)"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(accent_buttons)
                    .child(
                        Button::new(
                            "toggle-mode",
                            if self.is_light { "Light" } else { "Dark" },
                        )
                        .primary()
                        .sm()
                        .on_click(move |_, cx| {
                            entity_mode.update(cx, |this, cx| {
                                this.is_light = !this.is_light;
                                this.apply_theme(cx);
                                cx.notify();
                            });
                        }),
                    ),
            );

        let button_variants = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(Button::new("btn-primary", "Primary").primary())
            .child(Button::new("btn-secondary", "Secondary"))
            .child(Button::new("btn-active", "Active").active(true))
            .child(Button::new("btn-danger", "Danger").danger())
            .child(Button::new("btn-ghost", "Ghost").ghost());

        let button_sizes = div()
            .flex()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(Button::new("sz-xs", "Xs (22px)").primary().xs())
            .child(Button::new("sz-sm", "Sm (26px)").primary().sm())
            .child(Button::new("sz-md", "Md (30px)").primary().md())
            .child(Button::new("sz-lg", "Lg (36px)").primary().lg())
            .child(Button::new("sz-xl", "Xl (42px)").primary().xl());

        let aligned_rows = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(self.input_sm.clone()))
                    .child(Button::new("go-sm", "Run Sm").primary().sm()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(self.input_md.clone()))
                    .child(Button::new("go-md", "Connect Md").primary().md()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(self.input_lg.clone()))
                    .child(Button::new("go-lg", "Create Lg").primary().lg()),
            );

        let badges_and_forms = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(Badge::new("Accent").accent().size(ControlSize::Sm))
                    .child(Badge::new("Success").success().size(ControlSize::Sm))
                    .child(Badge::new("Danger").danger().size(ControlSize::Sm))
                    .child(Badge::new("Neutral").size(ControlSize::Md)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_6()
                    .child(checkbox(
                        "chk-demo",
                        "Enable auto-sync",
                        self.checked,
                        move |_, cx| {
                            entity_check.update(cx, |this, cx| {
                                this.checked = !this.checked;
                                cx.notify();
                            });
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(toggle_switch("tgl-demo", self.toggled, move |_, cx| {
                                entity_toggle.update(cx, |this, cx| {
                                    this.toggled = !this.toggled;
                                    cx.notify();
                                });
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c.text_secondary)
                                    .child("Keep running in background"),
                            ),
                    ),
            )
            .child(alert_box(
                AlertKind::Info,
                "All controls share the exact same ControlSize tokens and react immediately to Theme::with_accent() and Dark/Light mode.",
            ));

        let mut root = div()
            .id("showcase-root")
            .size_full()
            .overflow_y_scroll()
            .bg(c.bg_primary);
        if let Some(ui_font) = theme.ui_font_family() {
            root = root.font_family(ui_font.clone());
        }
        root
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(header)
            .child(Self::section_card(
                "Buttons — Variants",
                &theme,
                button_variants,
            ))
            .child(Self::section_card(
                "Buttons — ControlSize Scale",
                &theme,
                button_sizes,
            ))
            .child(Self::section_card(
                "Aligned Input + Button Rows",
                &theme,
                aligned_rows,
            ))
            .child(Self::section_card(
                "Badges, Form Controls & Alert",
                &theme,
                badges_and_forms,
            ))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.set_global(
            Theme::dark()
                .with_accent(ACCENTS[0].1)
                .with_resolved_ui_font(cx),
        );
        let bounds = Bounds::centered(None, size(px(960.0), px(720.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("klpod221-ui Showcase".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(Showcase::new),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
