// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod actions;
mod dialogs;
mod pane;
mod transfers;
pub mod types;

use crate::state::app_store;
use crate::theme::Theme;
use crate::ui::{icon, Badge, Button, CodeEditor, TextInput, TextInputAction};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, relative, AppContext, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
};
use kerminal_core::models::sftp::search::SearchResult;
use kerminal_core::models::sftp::sync::{DiffEntry, SyncDirection};
use kerminal_core::models::sftp::transfer::TransferProgress;
use kerminal_core::models::ssh::SSHProfile;
use kerminal_core::services::sftp::FileRevision;
use std::collections::HashSet;
use types::{default_local_dir, BrowserEntry, PaneEndpoint, PaneSide, SortField, SortOrder};

#[derive(Clone)]
pub(super) enum SftpOverlay {
    None,
    CreateFolder {
        side: PaneSide,
        input: Entity<TextInput>,
    },
    Rename {
        side: PaneSide,
        old_path: String,
        input: Entity<TextInput>,
    },
    DeleteConfirm {
        side: PaneSide,
        paths: Vec<String>,
    },
    Chmod {
        side: PaneSide,
        path: String,
        mode_input: Entity<TextInput>,
    },
    FileEditor {
        side: PaneSide,
        path: String,
        title: String,
        editor: Entity<CodeEditor>,
        revision: Option<FileRevision>,
        is_binary: bool,
        truncated: bool,
        saving: bool,
        conflict_error: Option<String>,
        confirm_discard: bool,
    },
    SearchRemote {
        side: PaneSide,
        query_input: Entity<TextInput>,
        results: Vec<SearchResult>,
        searching: bool,
    },
    CompareSync {
        local_side: PaneSide,
        remote_side: PaneSide,
        diffs: Vec<DiffEntry>,
        direction: SyncDirection,
        comparing: bool,
        syncing: bool,
    },
}

pub(super) struct PaneState {
    pub(super) endpoint: PaneEndpoint,
    pub(super) connecting: bool,
    pub(super) path: String,
    pub(super) home_path: String,
    pub(super) path_history: Vec<String>,
    pub(super) entries: Vec<BrowserEntry>,
    pub(super) selected: HashSet<String>,
    pub(super) path_input: Entity<TextInput>,
    pub(super) filter_input: Entity<TextInput>,
    pub(super) host_search_input: Entity<TextInput>,
    pub(super) host_picker_open: bool,
    pub(super) history_open: bool,
    pub(super) show_filter: bool,
    pub(super) sort: (SortField, SortOrder),
    pub(super) show_hidden: bool,
    pub(super) loading: bool,
    pub(super) error: Option<String>,
    pub(super) load_gen: u64,
}

impl PaneState {
    fn new(side: PaneSide, initial_local: String, cx: &mut Context<SftpBrowserView>) -> Self {
        let ent_p = cx.entity().clone();
        let path_input = cx.new(|cx| {
            let mut t = TextInput::new("Path...", cx)
                .compact()
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(path) = action {
                        ent_p.update(cx, |this, cx| this.load_pane_dir(side, path, cx));
                    }
                });
            t.set_value(initial_local.clone(), cx);
            t
        });

        let ent_f = cx.entity().clone();
        let filter_input = cx.new(|cx| {
            TextInput::new("Filter files...", cx)
                .compact()
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Changed => {
                        ent_f.update(cx, |_, cx| cx.notify());
                    }
                    TextInputAction::Escape => {
                        ent_f.update(cx, |this, cx| {
                            this.pane_mut(side).show_filter = false;
                            cx.notify();
                        });
                    }
                    _ => {}
                })
        });

        let ent_h = cx.entity().clone();
        let host_search_input = cx.new(|cx| {
            TextInput::new("Search hosts...", cx)
                .compact()
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| match action {
                    TextInputAction::Changed => {
                        ent_h.update(cx, |this, cx| {
                            this.pane_mut(side).host_picker_open = true;
                            this.pane_mut(side).history_open = false;
                            cx.notify();
                        });
                    }
                    TextInputAction::Escape => {
                        ent_h.update(cx, |this, cx| {
                            this.pane_mut(side).host_picker_open = false;
                            cx.notify();
                        });
                    }
                    _ => {}
                })
        });

        Self {
            endpoint: PaneEndpoint::Local,
            connecting: false,
            path: initial_local.clone(),
            home_path: initial_local,
            path_history: Vec::new(),
            entries: Vec::new(),
            selected: HashSet::new(),
            path_input,
            filter_input,
            host_search_input,
            host_picker_open: false,
            history_open: false,
            show_filter: false,
            sort: (SortField::Name, SortOrder::Asc),
            show_hidden: false,
            loading: false,
            error: None,
            load_gen: 0,
        }
    }
}

pub struct SftpBrowserView {
    focus_handle: FocusHandle,
    pub(super) profiles: Vec<SSHProfile>,
    pub(super) panes: [PaneState; 2],
    pub(super) active_side: PaneSide,
    pub(super) split_ratio: f32,
    pub(super) resizing_split: Option<f32>,
    pub(super) container_width: f32,
    pub(super) last_ssh_rev: u64,
    pub(super) last_sftp_rev: u64,

    // Transfers & overlay
    pub(super) transfers: Vec<TransferProgress>,
    pub(super) show_transfers: bool,
    pub(super) polling_transfers: bool,
    pub(super) transfers_height: f32,
    pub(super) resizing_transfers: Option<f32>,
    pub(super) overlay: SftpOverlay,
}

impl SftpBrowserView {
    pub(super) fn pane(&self, side: PaneSide) -> &PaneState {
        &self.panes[side.index()]
    }

    pub(super) fn pane_mut(&mut self, side: PaneSide) -> &mut PaneState {
        &mut self.panes[side.index()]
    }

    pub(super) fn is_session_shared(&self, side: PaneSide, session_id: &str) -> bool {
        self.pane(side.opposite()).endpoint.session_id() == Some(session_id)
    }

    pub(super) fn request_close_overlay(&mut self, cx: &mut Context<Self>) {
        let needs_confirm = matches!(
            &self.overlay,
            SftpOverlay::FileEditor {
                editor,
                is_binary: false,
                truncated: false,
                confirm_discard: false,
                ..
            } if editor.read(cx).is_dirty()
        );
        if needs_confirm {
            if let SftpOverlay::FileEditor {
                confirm_discard, ..
            } = &mut self.overlay
            {
                *confirm_discard = true;
            }
        } else {
            self.overlay = SftpOverlay::None;
        }
        cx.notify();
    }

    pub(super) fn local_remote_pair(&self) -> Option<(PaneSide, PaneSide)> {
        match (&self.panes[0].endpoint, &self.panes[1].endpoint) {
            (PaneEndpoint::Local, PaneEndpoint::Remote { .. }) => {
                Some((PaneSide::Left, PaneSide::Right))
            }
            (PaneEndpoint::Remote { .. }, PaneEndpoint::Local) => {
                Some((PaneSide::Right, PaneSide::Left))
            }
            _ => None,
        }
    }

    pub fn new(cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let initial_local = default_local_dir();

        let store = app_store(cx);
        cx.observe(&store, |this, store, cx| {
            let (pending, pending_pane, ssh_rev, sftp_rev) = store.update(cx, |s, _| {
                (
                    s.pending_sftp_profile_id.take(),
                    s.pending_sftp_pane_connect.take(),
                    s.ssh_rev,
                    s.sftp_rev,
                )
            });
            if let Some(pid) = pending {
                this.active_side = PaneSide::Right;
                this.connect_pane_profile(PaneSide::Right, pid, cx);
            }
            if let Some((side_idx, pid)) = pending_pane {
                let side = if side_idx == 0 {
                    PaneSide::Left
                } else {
                    PaneSide::Right
                };
                this.active_side = side;
                this.connect_pane_profile(side, pid, cx);
            }
            if ssh_rev != this.last_ssh_rev {
                this.last_ssh_rev = ssh_rev;
                this.reload_profiles(cx);
            }
            if sftp_rev != this.last_sftp_rev {
                this.last_sftp_rev = sftp_rev;
                this.refresh_transfers_once(cx);
                this.start_transfer_polling(cx);
            }
        })
        .detach();

        let left = PaneState::new(PaneSide::Left, initial_local.clone(), cx);
        let right = PaneState::new(PaneSide::Right, initial_local.clone(), cx);

        let mut view = Self {
            focus_handle,
            profiles: Vec::new(),
            panes: [left, right],
            active_side: PaneSide::Left,
            split_ratio: 0.5,
            resizing_split: None,
            container_width: 1100.0,
            last_ssh_rev: store.read(cx).ssh_rev,
            last_sftp_rev: store.read(cx).sftp_rev,
            transfers: Vec::new(),
            show_transfers: false,
            polling_transfers: false,
            transfers_height: 210.0,
            resizing_transfers: None,
            overlay: SftpOverlay::None,
        };

        view.reload_profiles(cx);
        view.load_pane_dir(PaneSide::Left, initial_local.clone(), cx);

        let pending = store.update(cx, |s, _| s.pending_sftp_profile_id.take());
        if let Some(pid) = pending {
            view.active_side = PaneSide::Right;
            view.connect_pane_profile(PaneSide::Right, pid, cx);
        } else {
            view.load_pane_dir(PaneSide::Right, initial_local, cx);
        }

        view
    }

    fn render_workspace_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let entity = cx.entity().clone();
        let left_label = self.panes[0].endpoint.display_label();
        let right_label = self.panes[1].endpoint.display_label();
        let active_transfers = self.transfers.iter().filter(|t| t.is_active()).count();

        let ent_tx = entity.clone();
        let ent_refresh = entity;

        div()
            .h(px(34.0))
            .w_full()
            .px_3()
            .bg(c.bg_secondary)
            .border_b_1()
            .border_color(c.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(icon("arrow-up-down", 13.0, c.accent))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_primary)
                            .child("Transfers"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_dim)
                            .truncate()
                            .child(format!("{left_label} ↔ {right_label}")),
                    )
                    .when(active_transfers > 0, |el| {
                        el.child(Badge::new(format!("{active_transfers} active")).accent())
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::icon_only("sftp-transfers-toggle", "arrow-up-down")
                            .active(self.show_transfers)
                            .on_click(move |_, cx| {
                                ent_tx.update(cx, |this, cx| {
                                    this.show_transfers = !this.show_transfers;
                                    if this.show_transfers {
                                        this.refresh_transfers_once(cx);
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::icon_only("sftp-refresh-both", "refresh-cw").on_click(
                            move |_, cx| {
                                ent_refresh.update(cx, |this, cx| this.reload_both_panes(cx));
                            },
                        ),
                    ),
            )
    }
}

impl Focusable for SftpBrowserView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SftpBrowserView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let vw = f32::from(window.viewport_size().width);
        if vw > 200.0 {
            self.container_width = vw;
        }

        let entity = cx.entity().clone();
        let ent_move = entity.clone();
        let ent_up = entity.clone();
        let ent_div_down = entity.clone();

        let left_ratio = self.split_ratio;
        let is_resizing_split = self.resizing_split.is_some();

        div()
            .relative()
            .flex_1()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(c.bg_primary)
            .track_focus(&self.focus_handle)
            .on_mouse_move(move |event, _, cx| {
                ent_move.update(cx, |this, cx| {
                    if let Some(last_x) = this.resizing_split {
                        let cur_x = f32::from(event.position.x);
                        let dx = cur_x - last_x;
                        if dx.abs() > 0.5 {
                            let width = this.container_width.max(400.0);
                            this.split_ratio = (this.split_ratio + dx / width).clamp(0.25, 0.75);
                            this.resizing_split = Some(cur_x);
                            cx.notify();
                        }
                    } else if let Some(last_y) = this.resizing_transfers {
                        let cur_y = f32::from(event.position.y);
                        let dy = last_y - cur_y;
                        if dy.abs() > 0.5 {
                            this.transfers_height = (this.transfers_height + dy).clamp(110.0, 480.0);
                            this.resizing_transfers = Some(cur_y);
                            cx.notify();
                        }
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                ent_up.update(cx, |this, cx| {
                    if this.resizing_split.is_some() || this.resizing_transfers.is_some() {
                        this.resizing_split = None;
                        this.resizing_transfers = None;
                        cx.notify();
                    }
                });
            })
            .child(self.render_workspace_header(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_1p5()
                    .flex()
                    .flex_row()
                    .gap_0()
                    .child(
                        div()
                            .h_full()
                            .min_w_0()
                            .flex_basis(relative(left_ratio))
                            .flex_shrink_0()
                            .flex()
                            .child(self.render_pane(PaneSide::Left, cx)),
                    )
                    .child(
                        div()
                            .id("sftp-split-divider")
                            .w(px(6.0))
                            .h_full()
                            .flex_shrink_0()
                            .cursor_col_resize()
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(c.accent_bg))
                            .when(is_resizing_split, |el| el.bg(c.accent_bg))
                            .child(
                                div()
                                    .w(px(1.0))
                                    .h_full()
                                    .bg(c.border_subtle),
                            )
                            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                                let x = f32::from(event.position.x);
                                ent_div_down.update(cx, |this, cx| {
                                    this.resizing_split = Some(x);
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .child(
                        div()
                            .h_full()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .child(self.render_pane(PaneSide::Right, cx)),
                    ),
            )
            .when(self.show_transfers, |el| {
                el.child(self.render_transfers_panel(cx))
            })
            .when(!matches!(self.overlay, SftpOverlay::None), |el| {
                el.child(self.render_overlay(cx))
            })
    }
}
