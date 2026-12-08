// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

mod actions;
mod dialogs;
mod pane;
mod transfers;
pub mod types;

use crate::state::{app_store, ToastKind};
use crate::theme::ui_tokens::*;
use crate::ui::{
    icon, select_field, Badge, Button, CodeEditor, SelectOption, TextInput, TextInputAction,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Styled, Window,
};
use kerminal_core::models::sftp::search::SearchResult;
use kerminal_core::models::sftp::sync::{DiffEntry, SyncDirection};
use kerminal_core::models::sftp::transfer::TransferProgress;
use kerminal_core::models::ssh::SSHProfile;
use kerminal_core::services::sftp::FileRevision;
use std::collections::HashSet;
use types::{default_local_dir, BrowserEntry, PaneSide, SortField, SortOrder};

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
    },
    SearchRemote {
        query_input: Entity<TextInput>,
        results: Vec<SearchResult>,
        searching: bool,
    },
    CompareSync {
        diffs: Vec<DiffEntry>,
        direction: SyncDirection,
        comparing: bool,
        syncing: bool,
    },
}

pub struct SftpBrowserView {
    focus_handle: FocusHandle,
    // Connection state
    pub(super) profiles: Vec<SSHProfile>,
    pub(super) selected_profile_id: Option<String>,
    pub(super) session_id: Option<String>,
    pub(super) connected_profile_name: Option<String>,
    pub(super) connecting: bool,

    // Local pane
    pub(super) local_path: String,
    pub(super) local_entries: Vec<BrowserEntry>,
    pub(super) local_selected: HashSet<String>,
    pub(super) local_path_input: Entity<TextInput>,
    pub(super) local_filter_input: Entity<TextInput>,
    pub(super) local_sort: (SortField, SortOrder),
    pub(super) local_show_hidden: bool,
    pub(super) local_loading: bool,
    pub(super) local_error: Option<String>,
    pub(super) local_load_gen: u64,

    // Remote pane
    pub(super) remote_path: String,
    pub(super) remote_entries: Vec<BrowserEntry>,
    pub(super) remote_selected: HashSet<String>,
    pub(super) remote_path_input: Entity<TextInput>,
    pub(super) remote_filter_input: Entity<TextInput>,
    pub(super) remote_sort: (SortField, SortOrder),
    pub(super) remote_show_hidden: bool,
    pub(super) remote_loading: bool,
    pub(super) remote_error: Option<String>,
    pub(super) remote_load_gen: u64,
    pub(super) last_ssh_rev: u64,
    pub(super) last_sftp_rev: u64,

    // Transfers & overlay
    pub(super) transfers: Vec<TransferProgress>,
    pub(super) show_transfers: bool,
    pub(super) polling_transfers: bool,
    pub(super) overlay: SftpOverlay,
}

impl SftpBrowserView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let initial_local = default_local_dir();

        let store = app_store(cx);
        cx.observe(&store, |this, store, cx| {
            let (pending, ssh_rev, sftp_rev) = store.update(cx, |s, _| {
                (s.pending_sftp_profile_id.take(), s.ssh_rev, s.sftp_rev)
            });
            if let Some(pid) = pending {
                this.selected_profile_id = Some(pid.clone());
                this.connect_profile(pid, cx);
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

        let ent_lp = cx.entity().clone();
        let local_path_input = cx.new(|cx| {
            let mut t = TextInput::new("Local path...", cx)
                .compact()
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(path) = action {
                        ent_lp.update(cx, |this, cx| this.load_local_dir(path, cx));
                    }
                });
            t.set_value(initial_local.clone(), cx);
            t
        });

        let ent_lf = cx.entity().clone();
        let local_filter_input = cx.new(|cx| {
            TextInput::new("", cx)
                .compact()
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ent_lf.update(cx, |_, cx| cx.notify());
                    }
                })
        });

        let ent_rp = cx.entity().clone();
        let remote_path_input = cx.new(|cx| {
            TextInput::new("Remote path...", cx)
                .compact()
                .with_on_event(move |action, _, cx| {
                    if let TextInputAction::Submit(path) = action {
                        ent_rp.update(cx, |this, cx| this.load_remote_dir(path, cx));
                    }
                })
        });

        let ent_rf = cx.entity().clone();
        let remote_filter_input = cx.new(|cx| {
            TextInput::new("", cx)
                .compact()
                .with_left_icon("search")
                .with_on_event(move |action, _, cx| {
                    if matches!(action, TextInputAction::Changed) {
                        ent_rf.update(cx, |_, cx| cx.notify());
                    }
                })
        });

        let mut view = Self {
            focus_handle,
            profiles: Vec::new(),
            selected_profile_id: None,
            session_id: None,
            connected_profile_name: None,
            connecting: false,
            local_path: initial_local.clone(),
            local_entries: Vec::new(),
            local_selected: HashSet::new(),
            local_path_input,
            local_filter_input,
            local_sort: (SortField::Name, SortOrder::Asc),
            local_show_hidden: false,
            local_loading: false,
            local_error: None,
            local_load_gen: 0,
            remote_path: "/".to_string(),
            remote_entries: Vec::new(),
            remote_selected: HashSet::new(),
            remote_path_input,
            remote_filter_input,
            remote_sort: (SortField::Name, SortOrder::Asc),
            remote_show_hidden: false,
            remote_loading: false,
            remote_error: None,
            remote_load_gen: 0,
            last_ssh_rev: store.read(cx).ssh_rev,
            last_sftp_rev: store.read(cx).sftp_rev,
            transfers: Vec::new(),
            show_transfers: false,
            polling_transfers: false,
            overlay: SftpOverlay::None,
        };

        view.reload_profiles(cx);
        view.load_local_dir(initial_local, cx);

        let pending = store.update(cx, |s, _| s.pending_sftp_profile_id.take());
        if let Some(pid) = pending {
            view.selected_profile_id = Some(pid.clone());
            view.connect_profile(pid, cx);
        }

        view
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let connected = self.session_id.is_some();
        let entity = cx.entity().clone();
        let active_transfers = self
            .transfers
            .iter()
            .filter(|t| t.is_active())
            .count();
        let local_sel_count = self.local_selected.len();
        let remote_sel_count = self.remote_selected.len();

        let profile_options: Vec<SelectOption> = self
            .profiles
            .iter()
            .map(|p| {
                SelectOption::new(
                    p.base.id.clone(),
                    format!("{} ({}@{})", p.display_name(), p.username, p.host),
                )
            })
            .collect();
        let ent_prof_sel = entity.clone();

        div()
            .relative()
            .h(px(44.0))
            .w_full()
            .px_3()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_GRAY_800))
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
                    .child(icon("hard-drive", 15.0, rgb(BLUE_400)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("SFTP"),
                    )
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(16.0))
                            .bg(rgb(BORDER_GRAY_800)),
                    )
                    .child(
                        div().w(px(220.0)).child(select_field(
                            "sftp-profile-select",
                            profile_options,
                            self.selected_profile_id.clone(),
                            if self.profiles.is_empty() {
                                "No SSH profiles"
                            } else {
                                "Select SSH Profile"
                            },
                            Some("server"),
                            true,
                            move |val, _, cx| {
                                ent_prof_sel.update(cx, |this, cx| {
                                    this.selected_profile_id = Some(val);
                                    cx.notify();
                                });
                            },
                        )),
                    )
                    .when(!connected, |el| {
                        let ent = entity.clone();
                        let label = if self.connecting {
                            "Connecting..."
                        } else {
                            "Connect"
                        };
                        el.child(
                            Button::new("sftp-connect-btn", label)
                                .primary()
                                .icon("plug")
                                .on_click(move |_, cx| {
                                    ent.update(cx, |this, cx| {
                                        if this.connecting {
                                            return;
                                        }
                                        if let Some(pid) = this.selected_profile_id.clone() {
                                            this.connect_profile(pid, cx);
                                        } else {
                                            app_store(cx).update(cx, |s, cx| {
                                                s.push_toast(
                                                    ToastKind::Warning,
                                                    "Select an SSH profile first",
                                                    cx,
                                                );
                                            });
                                        }
                                    });
                                }),
                        )
                    })
                    .when(connected, |el| {
                        let ent = entity.clone();
                        el.child(Badge::new("Connected").success()).child(
                            Button::new("sftp-disconnect-btn", "Disconnect")
                                .danger()
                                .icon("unplug")
                                .on_click(move |_, cx| {
                                    ent.update(cx, |this, cx| this.disconnect(cx));
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when(connected && local_sel_count > 0, |el| {
                        let ent = entity.clone();
                        el.child(
                            Button::new(
                                "sftp-upload-sel",
                                format!("Upload ({local_sel_count})"),
                            )
                            .primary()
                            .icon("upload")
                            .on_click(move |_, cx| {
                                ent.update(cx, |this, cx| {
                                    let paths: Vec<String> =
                                        this.local_selected.iter().cloned().collect();
                                    this.upload_paths(paths, cx);
                                });
                            }),
                        )
                    })
                    .when(connected && remote_sel_count > 0, |el| {
                        let ent = entity.clone();
                        el.child(
                            Button::new(
                                "sftp-download-sel",
                                format!("Download ({remote_sel_count})"),
                            )
                            .primary()
                            .icon("download")
                            .on_click(move |_, cx| {
                                ent.update(cx, |this, cx| {
                                    let paths: Vec<String> =
                                        this.remote_selected.iter().cloned().collect();
                                    this.download_paths(paths, cx);
                                });
                            }),
                        )
                    })
                    .when(connected, |el| {
                        let ent_s = entity.clone();
                        let ent_c = entity.clone();
                        el.child(
                            Button::new("sftp-search-btn", "Search")
                                .icon("search")
                                .on_click(move |_, cx| {
                                    ent_s.update(cx, |this, cx| this.open_search_dialog(cx));
                                }),
                        )
                        .child(
                            Button::new("sftp-compare-btn", "Compare")
                                .icon("git-compare")
                                .on_click(move |_, cx| {
                                    ent_c.update(cx, |this, cx| {
                                        this.open_compare_dialog(cx);
                                    });
                                }),
                        )
                    })
                    .child({
                        let ent = entity.clone();
                        let lbl = if active_transfers > 0 {
                            format!("Transfers ({active_transfers})")
                        } else {
                            "Transfers".to_string()
                        };
                        Button::new("sftp-transfers-toggle", lbl)
                            .icon("arrow-up-down")
                            .active(self.show_transfers)
                            .on_click(move |_, cx| {
                                ent.update(cx, |this, cx| {
                                    this.show_transfers = !this.show_transfers;
                                    if this.show_transfers {
                                        this.refresh_transfers_once(cx);
                                    }
                                    cx.notify();
                                });
                            })
                    }),
            )
    }
}

impl Focusable for SftpBrowserView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SftpBrowserView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .flex_1()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(BG_PRIMARY))
            .track_focus(&self.focus_handle)
            .child(self.render_toolbar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(self.render_pane(PaneSide::Local, cx))
                    .child(div().w(px(1.0)).h_full().bg(rgb(BORDER_GRAY_800)))
                    .child(self.render_pane(PaneSide::Remote, cx)),
            )
            .when(self.show_transfers, |el| {
                el.child(self.render_transfers_panel(cx))
            })
            .when(!matches!(self.overlay, SftpOverlay::None), |el| {
                el.child(self.render_overlay(cx))
            })
    }
}
