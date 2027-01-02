// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::state::{app_store, ActiveDrawer};
use crate::ui::{context_menu_store, ContextMenuItem};
use crate::workspace::layout::{BroadcastScope, TabStatus};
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
    let (is_ssh_tab, is_connected) = ws_dup
        .read(cx)
        .layout
        .as_ref()
        .and_then(|l| l.find_panel(panel_id))
        .and_then(|p| p.tabs.iter().find(|t| t.id == tab_id))
        .map(|t| {
            (
                t.ssh_profile_id.is_some() || t.ssh_config_host.is_some(),
                t.status == TabStatus::Connected,
            )
        })
        .unwrap_or((false, false));
    let ws_bc = ws_dup.clone();
    let ws_others = ws_dup.clone();
    let ws_right = ws_dup.clone();
    let ws_move = ws_dup.clone();
    let in_broadcast = ws_dup.read(cx).broadcast.selected_tab_ids.contains(tab_id);
    let is_rec = ws_dup.read(cx).is_tab_recording(tab_id, cx);
    let ws_rec = ws_dup.clone();
    let p1 = panel_id.to_string();
    let t1 = tab_id.to_string();
    let p2 = p1.clone();
    let t2 = t1.clone();
    let p3 = p1.clone();
    let t3 = t1.clone();
    let p4 = p1.clone();
    let t4 = t1.clone();
    let t_bc = t1.clone();
    let t_rec = t1.clone();
    let p_det = p1.clone();
    let t_det = t1.clone();

    let duplicate_item = if is_ssh_tab {
        is_connected.then(|| {
            ContextMenuItem::new("dup-connection", "Duplicate Connection", move |_, cx| {
                ws_dup.update(cx, |w, cx| w.duplicate_tab_connection(&p1, &t1, cx));
            })
            .icon("copy-plus")
        })
    } else {
        Some(
            ContextMenuItem::new("dup", "Duplicate Tab", move |_, cx| {
                ws_dup.update(cx, |w, cx| w.duplicate_tab(&p1, &t1, cx));
            })
            .icon("copy-plus"),
        )
    };

    let mut items = Vec::new();
    if let Some(item) = duplicate_item {
        items.push(item);
    }
    items.extend([
        ContextMenuItem::new(
            "toggle-bc",
            if in_broadcast {
                "Remove from Broadcast"
            } else {
                "Include in Broadcast"
            },
            move |_, cx| {
                ws_bc.update(cx, |w, cx| w.toggle_tab_broadcast(&t_bc, cx));
            },
        )
        .icon("radio"),
        ContextMenuItem::new(
            "toggle-rec",
            if is_rec {
                "Stop Recording"
            } else {
                "Start Recording"
            },
            move |_, cx| {
                let target = ws_rec.read(cx).tab_recording_target(&t_rec);
                if let Some((view, title)) = target {
                    view.update(cx, |v, cx| {
                        v.toggle_recording_with_label(title.as_deref(), cx);
                    });
                }
            },
        )
        .icon(if is_rec { "square" } else { "video" })
        .danger(is_rec),
        ContextMenuItem::new("detach-window", "Detach to New Window", move |_, cx| {
            crate::workspace::detached_window::open_detached_tab_window(&p_det, &t_det, cx);
        })
        .icon("maximize-2"),
    ]);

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

    const TAB_COLORS: &[(&str, &str)] = &[
        ("Red", "#ef4444"),
        ("Amber", "#f59e0b"),
        ("Green", "#22c55e"),
        ("Blue", "#3b82f6"),
        ("Purple", "#a855f7"),
        ("Cyan", "#06b6d4"),
    ];
    for (idx, (label, hex)) in TAB_COLORS.iter().enumerate() {
        let ws_col = workspace_store(cx);
        let p_col = panel_id.to_string();
        let t_col = tab_id.to_string();
        let hex_owned = (*hex).to_string();
        let mut item = ContextMenuItem::new(
            format!("tab-color-{idx}"),
            format!("Color: {label}"),
            move |_, cx| {
                ws_col.update(cx, |w, cx| {
                    w.set_tab_color(&p_col, &t_col, Some(hex_owned.clone()), cx);
                });
            },
        )
        .icon("circle");
        if idx == 0 {
            item = item.divider_before();
        }
        items.push(item);
    }
    {
        let ws_clr = workspace_store(cx);
        let p_clr = panel_id.to_string();
        let t_clr = tab_id.to_string();
        items.push(
            ContextMenuItem::new("tab-color-clear", "Clear Tab Color", move |_, cx| {
                ws_clr.update(cx, |w, cx| w.set_tab_color(&p_clr, &t_clr, None, cx));
            })
            .icon("x"),
        );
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

pub(crate) fn open_broadcast_scope_menu(
    position: Point<Pixels>,
    broadcast_scope: BroadcastScope,
    cx: &mut App,
) {
    let ws_s = workspace_store(cx);
    let ws_w = ws_s.clone();
    let ws_p = ws_s.clone();
    let ws_all = ws_s.clone();
    let ws_clr = ws_s.clone();
    let items = vec![
        ContextMenuItem::new(
            "bc-sel",
            if broadcast_scope == BroadcastScope::Selected {
                "Scope: Selected Tabs (Active)"
            } else {
                "Scope: Selected Tabs"
            },
            move |_, cx| {
                ws_s.update(cx, |w, cx| {
                    w.set_broadcast_scope(BroadcastScope::Selected, cx)
                });
            },
        )
        .icon("radio"),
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
        ContextMenuItem::new("bc-all", "Select All Tabs", move |_, cx| {
            ws_all.update(cx, |w, cx| w.select_all_tabs_for_broadcast(cx));
        })
        .icon("check-circle")
        .divider_before(),
        ContextMenuItem::new("bc-clear", "Clear Selection & Stop", move |_, cx| {
            ws_clr.update(cx, |w, cx| w.clear_broadcast_selection(cx));
        })
        .icon("x"),
    ];
    context_menu_store(cx).update(cx, |m, cx| m.show(position, items, cx));
}
