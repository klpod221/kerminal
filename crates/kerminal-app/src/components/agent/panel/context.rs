// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ToastKind};
use crate::workspace::workspace_store;
use alacritty_terminal::term::TermMode;
use gpui::prelude::FluentBuilder;
use gpui::Context;
use kerminal_core::models::terminal::WriteTerminalRequest;

use super::{AiAgentPanel, ContextMode, AGENT_CONTEXT_MAX_BYTES};

impl AiAgentPanel {
    pub fn send_bound_context(&mut self, mode: ContextMode, cx: &mut Context<Self>) {
        let Some(agent_tid) = self.agent_terminal_id.clone() else {
            return;
        };
        let Some((bound_tid, bound_title, bound_view)) =
            workspace_store(cx).read(cx).active_bound_terminal_view()
        else {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(ToastKind::Info, "No active terminal tab to capture", cx);
            });
            return;
        };

        let (emitter, tm, rt) = {
            let s = app_store(cx).read(cx);
            (
                s.emitter.clone(),
                s.app_state.terminal_manager.clone(),
                s.tokio_rt.clone(),
            )
        };

        let (source_label, content) = match mode {
            ContextMode::Selection => (
                "selection",
                bound_view.read(cx).selected_text().unwrap_or_default(),
            ),
            ContextMode::LastOutput => (
                "last command output",
                bound_view
                    .read(cx)
                    .last_command_output()
                    .unwrap_or_default(),
            ),
            ContextMode::Screen => (
                "screen snapshot",
                emitter
                    .mcp_output_buffer()
                    .snapshot(&bound_tid, AGENT_CONTEXT_MAX_BYTES, true),
            ),
            ContextMode::Smart => {
                if let Some(sel) = bound_view.read(cx).selected_text() {
                    ("selection", sel)
                } else if let Some(last) = bound_view.read(cx).last_command_output() {
                    ("last command output", last)
                } else {
                    (
                        "screen snapshot",
                        emitter.mcp_output_buffer().snapshot(
                            &bound_tid,
                            AGENT_CONTEXT_MAX_BYTES,
                            true,
                        ),
                    )
                }
            }
        };

        if content.trim().is_empty() && mode != ContextMode::Smart {
            app_store(cx).update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Info,
                    format!("No {source_label} available in '{bound_title}'"),
                    cx,
                );
            });
            return;
        }

        let body = if content.trim().is_empty() {
            format!(
                "[Kerminal Bound Terminal: {bound_title} (id: {bound_tid}) — no recent output | ctl: `kerminal ctl help`]\n"
            )
        } else {
            format!(
                "[Kerminal Bound Terminal: {bound_title} (id: {bound_tid}) | {source_label} | ctl: `kerminal ctl help`]\n```\n{content}\n```\n"
            )
        };

        let bracketed = self
            .agent_session
            .as_ref()
            .is_some_and(|s| s.mode().contains(TermMode::BRACKETED_PASTE));
        let payload = if bracketed {
            format!("\x1b[200~{body}\x1b[201~")
        } else {
            body
        };

        rt.spawn(async move {
            let _ = tm
                .write_to_terminal(WriteTerminalRequest {
                    terminal_id: agent_tid,
                    data: payload,
                })
                .await;
        });

        self.pending_focus_agent = true;
        cx.notify();

        app_store(cx).update(cx, |s, cx| {
            s.push_toast(
                ToastKind::Success,
                format!("Sent {source_label} from '{bound_title}' to AI Agent"),
                cx,
            );
        });
    }
}

pub(super) fn format_session_time(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%m/%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}


