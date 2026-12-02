// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveDrawer};
use crate::ui::{context_menu_store, ContextMenuItem};
use crate::workspace::layout::BroadcastScope;
use crate::workspace::workspace_store;
use gpui::{App, Pixels, Point};
use kerminal_core::models::terminal::profile::TerminalProfile;

pub(super) fn open_tab_context_menu(
    position: Point<Pixels>,
    panel_id: &str,
    tab_id: &str,
    tab_idx: usize,
    tab_count: usize,
    cx: &mut App,
) {
    let ws_dup = workspace_store(cx);
    let ws_others = ws_dup.clone();
    let ws_right = ws_dup.clone();
    let ws_move = ws_dup.clone();
    let p1 = panel_id.to_string();
    let t1 = tab_id.to_string();
    let p2 = p1.clone();
    let t2 = t1.clone();
    let p3 = p1.clone();
    let t3 = t1.clone();
    let p4 = p1.clone();
    let t4 = t1.clone();

    let mut items = vec![ContextMenuItem::new("dup", "Duplicate Tab", move |_, cx| {
        ws_dup.update(cx, |w, cx| w.duplicate_tab(&p1, &t1, cx));
    })
    .icon("copy-plus")];

    if tab_count > 1 {
        items.push(
            ContextMenuItem::new("move-new", "Move to New Panel", move |_, cx| {
                ws_move.update(cx, |w, cx| w.move_tab_to_new_panel(&p4, &t4, cx));
            })
            .icon("arrow-right-from-line"),
        );
        items.push(
            ContextMenuItem::new("close-others", "Close Others", move |_, cx| {
                ws_others.update(cx, |w, cx| w.close_other_tabs(&p2, &t2, cx));
            })
            .icon("x")
            .divider_before(),
        );
        if tab_idx + 1 < tab_count {
            items.push(
                ContextMenuItem::new("close-right", "Close to Right", move |_, cx| {
                    ws_right.update(cx, |w, cx| w.close_tabs_to_right(&p3, &t3, cx));
                })
                .icon("x"),
            );
        }
    }

    context_menu_store(cx).update(cx, |m, cx| m.show(position, items, cx));
}

pub(super) fn open_add_tab_menu(
    position: Point<Pixels>,
    panel_id: &str,
    profiles: &[TerminalProfile],
    cx: &mut App,
) {
    let mut items = Vec::new();
    let ws_def = workspace_store(cx);
    let p_def = panel_id.to_string();
    items.push(
        ContextMenuItem::new("default-shell", "Default Shell", move |_, cx| {
            ws_def.update(cx, |w, cx| w.add_tab(Some(p_def.clone()), None, cx));
        })
        .icon("terminal"),
    );

    for (idx, prof) in profiles.iter().enumerate() {
        let ws_p = workspace_store(cx);
        let p_id = panel_id.to_string();
        let prof_clone = prof.clone();
        let label = if prof.is_default {
            format!("{} (Default)", prof.name)
        } else {
            prof.name.clone()
        };
        let mut item = ContextMenuItem::new(format!("prof-{idx}"), label, move |_, cx| {
            ws_p.update(cx, |w, cx| {
                w.add_tab(Some(p_id.clone()), Some(prof_clone.clone()), cx)
            });
        })
        .icon("terminal");
        if idx == 0 {
            item = item.divider_before();
        }
        items.push(item);
    }

    items.push(
        ContextMenuItem::new("manage-prof", "Manage Profiles...", |_, cx| {
            app_store(cx).update(cx, |s, cx| {
                s.open_drawer(ActiveDrawer::TerminalProfiles, cx);
            });
        })
        .icon("settings")
        .divider_before(),
    );

    context_menu_store(cx).update(cx, |m, cx| m.show(position, items, cx));
}

pub(super) fn open_broadcast_scope_menu(
    position: Point<Pixels>,
    broadcast_scope: BroadcastScope,
    cx: &mut App,
) {
    let ws_w = workspace_store(cx);
    let ws_p = ws_w.clone();
    let items = vec![
        ContextMenuItem::new(
            "bc-ws",
            if broadcast_scope == BroadcastScope::Workspace {
                "Scope: Workspace (Active)"
            } else {
                "Scope: Workspace"
            },
            move |_, cx| {
                ws_w.update(cx, |w, cx| {
                    w.set_broadcast_scope(BroadcastScope::Workspace, cx)
                });
            },
        )
        .icon("layout-grid"),
        ContextMenuItem::new(
            "bc-panel",
            if broadcast_scope == BroadcastScope::Panel {
                "Scope: Current Panel (Active)"
            } else {
                "Scope: Current Panel"
            },
            move |_, cx| {
                ws_p.update(cx, |w, cx| w.set_broadcast_scope(BroadcastScope::Panel, cx));
            },
        )
        .icon("panel-right-open"),
    ];
    context_menu_store(cx).update(cx, |m, cx| m.show(position, items, cx));
}
