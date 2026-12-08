// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use crate::ui::icon;
use gpui::{
    div, px, rgb, AnyElement, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Styled,
};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineSpan {
    Plain(String),
    Bold(String),
    Code(String),
    Link { label: String, url: String },
}

fn compact_url_label(url: &str) -> String {
    if let Some((_, tail)) = url.split_once("/compare/") {
        return tail.to_string();
    }
    url.to_string()
}

/// Parses inline Markdown tokens (`**bold**`, `` `code` ``, `[label](url)`, and bare URLs).
pub fn parse_inline_markdown(text: &str) -> Vec<InlineSpan> {
    let mut spans = Vec::new();
    let mut rest = text;

    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        let next_md_link = rest.find('[');
        let next_http = [rest.find("https://"), rest.find("http://")]
            .into_iter()
            .flatten()
            .min();

        let earliest = [next_bold, next_code, next_md_link, next_http]
            .into_iter()
            .flatten()
            .min();

        let Some(pos) = earliest else {
            spans.push(InlineSpan::Plain(rest.to_string()));
            break;
        };

        if pos > 0 {
            spans.push(InlineSpan::Plain(rest[..pos].to_string()));
            rest = &rest[pos..];
            continue;
        }

        if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                if end > 0 {
                    spans.push(InlineSpan::Bold(after[..end].to_string()));
                    rest = &after[end + 2..];
                    continue;
                }
            }
            spans.push(InlineSpan::Plain("**".to_string()));
            rest = after;
        } else if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                spans.push(InlineSpan::Code(after[..end].to_string()));
                rest = &after[end + 1..];
                continue;
            }
            spans.push(InlineSpan::Plain("`".to_string()));
            rest = after;
        } else if rest.starts_with('[') {
            if let Some(close_bracket) = rest.find("](") {
                let label = &rest[1..close_bracket];
                let after_paren = &rest[close_bracket + 2..];
                if let Some(close_paren) = after_paren.find(')') {
                    let url = &after_paren[..close_paren];
                    if url.starts_with("http://") || url.starts_with("https://") {
                        spans.push(InlineSpan::Link {
                            label: label.to_string(),
                            url: url.to_string(),
                        });
                        rest = &after_paren[close_paren + 1..];
                        continue;
                    }
                }
            }
            spans.push(InlineSpan::Plain("[".to_string()));
            rest = &rest[1..];
        } else if rest.starts_with("https://") || rest.starts_with("http://") {
            let end = rest
                .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"'))
                .unwrap_or(rest.len());
            let raw_url = rest[..end].trim_end_matches(['.', ',', ';', ':']);
            let consumed = raw_url.len();
            spans.push(InlineSpan::Link {
                label: compact_url_label(raw_url),
                url: raw_url.to_string(),
            });
            rest = &rest[consumed..];
        }
    }

    spans
}

fn render_inline_spans(
    spans: Vec<InlineSpan>,
    row_idx: usize,
    id_prefix: &'static str,
    on_open_url: &Arc<dyn Fn(&str) + Send + Sync>,
) -> AnyElement {
    let mut row = div().flex().flex_wrap().items_center().gap_x_1().gap_y_0p5();
    for (idx, span) in spans.into_iter().enumerate() {
        match span {
            InlineSpan::Plain(t) => {
                for word in t.split_inclusive(' ') {
                    row = row.child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(word.trim_end().to_string()),
                    );
                }
            }
            InlineSpan::Bold(t) => {
                row = row.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(t),
                );
            }
            InlineSpan::Code(t) => {
                row = row.child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(BG_SECONDARY))
                        .border_1()
                        .border_color(rgb(BORDER_GRAY_800))
                        .text_xs()
                        .text_color(rgb(ACCENT_BLUE))
                        .child(t),
                );
            }
            InlineSpan::Link { label, url } => {
                let cb = on_open_url.clone();
                row = row.child(
                    div()
                        .id((id_prefix, row_idx * 10_000 + idx))
                        .flex()
                        .items_center()
                        .gap_1()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(rgb(ACCENT_BLUE))
                        .hover(|s| s.underline())
                        .on_mouse_down(MouseButton::Left, move |_, _, _| {
                            cb(&url);
                        })
                        .child(label)
                        .child(icon("external-link", 11.0, rgb(ACCENT_BLUE))),
                );
            }
        }
    }
    row.into_any_element()
}

/// Renders a Markdown string (headings, bullet lists, bold, inline code, links) into GPUI elements.
pub fn render_markdown(
    markdown: &str,
    id_prefix: &'static str,
    on_open_url: Arc<dyn Fn(&str) + Send + Sync>,
) -> Vec<AnyElement> {
    let mut elements = Vec::new();
    for (idx, raw_line) in markdown.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            elements.push(div().h(px(4.0)).into_any_element());
            continue;
        }

        if let Some(heading) = line
            .strip_prefix("### ")
            .or_else(|| line.strip_prefix("## "))
            .or_else(|| line.strip_prefix("# "))
        {
            elements.push(
                div()
                    .pt_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child(heading.trim().to_string())
                    .into_any_element(),
            );
            continue;
        }

        if let Some(bullet) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            let spans = parse_inline_markdown(bullet.trim());
            elements.push(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .pl_1()
                    .child(div().text_xs().text_color(rgb(ACCENT_BLUE)).child("•"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(render_inline_spans(spans, idx, id_prefix, &on_open_url)),
                    )
                    .into_any_element(),
            );
            continue;
        }

        let spans = parse_inline_markdown(line);
        elements.push(render_inline_spans(spans, idx, id_prefix, &on_open_url));
    }
    elements
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bold_code_and_links() {
        let spans = parse_inline_markdown(
            "**Full Changelog**: `cargo` [Docs](https://example.com) https://github.com/klpod221/kerminal/compare/v3.0.0...v3.0.1",
        );
        assert!(spans.contains(&InlineSpan::Bold("Full Changelog".into())));
        assert!(spans.contains(&InlineSpan::Code("cargo".into())));
        assert!(spans.contains(&InlineSpan::Link {
            label: "Docs".into(),
            url: "https://example.com".into(),
        }));
        assert!(spans.contains(&InlineSpan::Link {
            label: "v3.0.0...v3.0.1".into(),
            url: "https://github.com/klpod221/kerminal/compare/v3.0.0...v3.0.1".into(),
        }));
    }

    #[test]
    fn parses_http_before_https_in_order() {
        let spans = parse_inline_markdown("first http://a.example then https://b.example");
        assert!(matches!(
            &spans[1],
            InlineSpan::Link { url, .. } if url == "http://a.example"
        ));
        assert!(matches!(
            &spans[3],
            InlineSpan::Link { url, .. } if url == "https://b.example"
        ));
    }
}
