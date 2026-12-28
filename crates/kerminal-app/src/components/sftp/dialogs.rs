// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{SftpBrowserView, SftpOverlay};
use crate::theme::Theme;
use crate::ui::{alert_box, chip, empty_state, form_field, AlertKind, Badge, Button, Modal};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};
use kerminal_core::models::sftp::sync::{DiffType, SyncDirection};

impl SftpBrowserView {
    pub(super) fn render_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::active(cx);
        let c = theme.colors;
        let entity = cx.entity().clone();
        match &self.overlay {
            SftpOverlay::None => div().into_any_element(),

            SftpOverlay::CreateFolder { side, input } => {
                let side = *side;
                let input_c = input.clone();
                let ent_ok = entity.clone();
                let ent_cancel = entity.clone();
                let ent_close = entity.clone();
                let body = div()
                    .p_4()
                    .child(form_field("Folder Name", input.clone()));
                let footer = div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .child(Button::new("sftp-mkdir-cancel", "Cancel").on_click(move |_, cx| {
                        ent_cancel.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }))
                    .child(
                        Button::new("sftp-mkdir-ok", "Create")
                            .primary()
                            .icon("folder-plus")
                            .on_click(move |_, cx| {
                                let name = input_c.read(cx).value().to_string();
                                ent_ok.update(cx, |this, cx| this.create_folder(side, name, cx));
                            }),
                    );
                Modal::new("Create Folder", px(400.0), px(230.0), body)
                    .icon("folder-plus")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }

            SftpOverlay::Rename {
                side,
                old_path,
                input,
            } => {
                let side = *side;
                let op = old_path.clone();
                let input_c = input.clone();
                let ent_ok = entity.clone();
                let ent_cancel = entity.clone();
                let ent_close = entity.clone();
                let body = div().p_4().child(form_field("New Name", input.clone()));
                let footer = div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .child(Button::new("sftp-ren-cancel", "Cancel").on_click(move |_, cx| {
                        ent_cancel.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }))
                    .child(
                        Button::new("sftp-ren-ok", "Rename")
                            .primary()
                            .icon("pencil")
                            .on_click(move |_, cx| {
                                let name = input_c.read(cx).value().to_string();
                                let old = op.clone();
                                ent_ok.update(cx, |this, cx| {
                                    this.rename_entry(side, old, name, cx);
                                });
                            }),
                    );
                Modal::new("Rename Item", px(400.0), px(230.0), body)
                    .icon("pencil")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }

            SftpOverlay::DeleteConfirm { side, paths } => {
                let side = *side;
                let count = paths.len();
                let paths_c = paths.clone();
                let ent_ok = entity.clone();
                let ent_cancel = entity.clone();
                let ent_close = entity.clone();
                let body = div().p_4().child(alert_box(
                    AlertKind::Error,
                    format!(
                        "Are you sure you want to permanently delete {count} selected item(s)? This cannot be undone."
                    ),
                ));
                let footer = div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .child(Button::new("sftp-del-cancel", "Cancel").on_click(move |_, cx| {
                        ent_cancel.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }))
                    .child(
                        Button::new("sftp-del-ok", "Delete")
                            .danger()
                            .icon("trash-2")
                            .on_click(move |_, cx| {
                                let p = paths_c.clone();
                                ent_ok.update(cx, |this, cx| this.delete_entries(side, p, cx));
                            }),
                    );
                Modal::new("Confirm Delete", px(420.0), px(230.0), body)
                    .icon("trash-2")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }

            SftpOverlay::Chmod {
                side,
                path,
                mode_input,
            } => {
                let side = *side;
                let path_c = path.clone();
                let input_c = mode_input.clone();
                let ent_ok = entity.clone();
                let ent_cancel = entity.clone();
                let ent_close = entity.clone();
                let body = div()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_dim)
                            .truncate()
                            .child(path.clone()),
                    )
                    .child(form_field("Octal Mode (e.g. 755, 644)", mode_input.clone()));
                let footer = div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .child(Button::new("sftp-chmod-cancel", "Cancel").on_click(move |_, cx| {
                        ent_cancel.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }))
                    .child(
                        Button::new("sftp-chmod-ok", "Apply")
                            .primary()
                            .icon("check")
                            .on_click(move |_, cx| {
                                let m = input_c.read(cx).value().to_string();
                                let p = path_c.clone();
                                ent_ok.update(cx, |this, cx| this.chmod_entry(side, p, m, cx));
                            }),
                    );
                Modal::new("Change Permissions", px(400.0), px(260.0), body)
                    .icon("shield")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }

            SftpOverlay::FileEditor {
                side,
                path,
                title,
                editor,
                is_binary,
                truncated,
                saving,
                conflict_error,
                confirm_discard,
                ..
            } => {
                let ent_close = entity.clone();
                let ent_btn = entity.clone();
                let ent_save = entity.clone();
                let ent_reload = entity.clone();
                let ent_reload_c = entity.clone();
                let ent_force = entity.clone();
                let ent_keep = entity.clone();
                let ent_discard = entity.clone();
                let is_dirty = editor.read(cx).is_dirty();
                let confirm_discard_val = *confirm_discard;
                let modal_title = if is_dirty {
                    format!("{title} •")
                } else {
                    title.clone()
                };
                let side_badge = match &self.pane(*side).endpoint {
                    super::types::PaneEndpoint::Local => Badge::new("Local"),
                    super::types::PaneEndpoint::Remote { profile_name, .. } => {
                        Badge::new(profile_name.clone()).accent()
                    }
                    super::types::PaneEndpoint::Disconnected => Badge::new("Disconnected"),
                };

                let body = div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(side_badge)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(c.text_dim)
                                    .truncate()
                                    .child(path.clone()),
                            ),
                    )
                    .when(confirm_discard_val, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(alert_box(
                                    AlertKind::Warning,
                                    "You have unsaved changes. Discard changes and close?",
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            Button::new("sftp-ed-keep-editing", "Keep Editing")
                                                .on_click(move |_, cx| {
                                                    ent_keep.update(cx, |this, cx| {
                                                        if let SftpOverlay::FileEditor {
                                                            confirm_discard,
                                                            ..
                                                        } = &mut this.overlay
                                                        {
                                                            *confirm_discard = false;
                                                        }
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new("sftp-ed-discard-close", "Discard & Close")
                                                .danger()
                                                .on_click(move |_, cx| {
                                                    ent_discard.update(cx, |this, cx| {
                                                        this.overlay = SftpOverlay::None;
                                                        cx.notify();
                                                    });
                                                }),
                                        ),
                                ),
                        )
                    })
                    .when(*truncated, |el| {
                        el.child(alert_box(
                            AlertKind::Warning,
                            "File exceeds 2 MB and was opened in read-only mode.",
                        ))
                    })
                    .when_some(conflict_error.clone(), |el, err| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(alert_box(AlertKind::Error, err))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            Button::new("sftp-ed-conflict-reload", "Reload")
                                                .icon("refresh-cw")
                                                .on_click(move |_, cx| {
                                                    ent_reload_c.update(cx, |this, cx| {
                                                        this.reload_open_file(cx);
                                                    });
                                                }),
                                        )
                                        .child(
                                            Button::new(
                                                "sftp-ed-conflict-force",
                                                "Overwrite Anyway",
                                            )
                                            .danger()
                                            .on_click(move |_, cx| {
                                                ent_force.update(cx, |this, cx| {
                                                    this.save_open_file(true, cx);
                                                });
                                            }),
                                        ),
                                ),
                        )
                    })
                    .child(if *is_binary {
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(empty_state(
                                "file-warning",
                                "Binary File",
                                "This file contains binary data and cannot be edited as text.",
                                None,
                            ))
                            .into_any_element()
                    } else {
                        editor.clone().into_any_element()
                    });

                let footer = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.text_dim)
                            .child("Ctrl+F Find  •  Ctrl+S Save"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("sftp-ed-reload", "Reload")
                                    .ghost()
                                    .icon("refresh-cw")
                                    .on_click(move |_, cx| {
                                        ent_reload.update(cx, |this, cx| {
                                            this.reload_open_file(cx);
                                        });
                                    }),
                            )
                            .child(Button::new("sftp-ed-close", "Close").on_click(move |_, cx| {
                                ent_btn.update(cx, |this, cx| {
                                    this.request_close_overlay(cx);
                                });
                            }))
                            .when(!*is_binary && !*truncated, |el| {
                                el.child(
                                    Button::new(
                                        "sftp-ed-save",
                                        if *saving { "Saving..." } else { "Save" },
                                    )
                                    .primary()
                                    .icon("save")
                                    .on_click(move |_, cx| {
                                        ent_save.update(cx, |this, cx| {
                                            this.save_open_file(false, cx);
                                        });
                                    }),
                                )
                            }),
                    );

                Modal::new(modal_title, px(920.0), px(640.0), body)
                    .icon("file-code")
                    .fixed_height()
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }

            SftpOverlay::SearchRemote {
                side,
                query_input,
                results,
                searching,
            } => {
                let side = *side;
                let q_in = query_input.clone();
                let ent_go = entity.clone();
                let ent_close = entity.clone();
                let ent_btn = entity.clone();
                let body = div()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(query_input.clone()))
                            .child(
                                Button::new(
                                    "sftp-search-go",
                                    if *searching { "Searching..." } else { "Search" },
                                )
                                .primary()
                                .icon("search")
                                .on_click(move |_, cx| {
                                    let q = q_in.read(cx).value().to_string();
                                    ent_go.update(cx, |this, cx| this.run_remote_search(side, q, cx));
                                }),
                            ),
                    )
                    .child(if results.is_empty() && !*searching {
                        empty_state(
                            "search",
                            "No Results",
                            "Enter a search query and press Enter to grep in the current remote directory.",
                            None,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .id("sftp-search-results")
                            .h(px(300.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(results.iter().enumerate().map(|(i, r)| {
                                div()
                                    .id(SharedString::from(format!("sftp-sr-{i}")))
                                    .p_2()
                                    .rounded_md()
                                    .bg(c.bg_secondary)
                                    .border_1()
                                    .border_color(c.border_subtle)
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.accent)
                                            .truncate()
                                            .child(format!("{}:{}", r.file_path, r.line_number)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c.text_secondary)
                                            .truncate()
                                            .child(r.content.clone()),
                                    )
                            }))
                            .into_any_element()
                    });
                let footer = div().flex().justify_end().w_full().child(
                    Button::new("sftp-search-close", "Close").on_click(move |_, cx| {
                        ent_btn.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }),
                );
                Modal::new("Search Remote Files", px(640.0), px(480.0), body)
                    .icon("search")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }

            SftpOverlay::CompareSync {
                local_side: _,
                remote_side: _,
                diffs,
                direction,
                comparing,
                syncing,
            } => {
                let dir_cur = direction.clone();
                let ent_sync = entity.clone();
                let ent_close = entity.clone();
                let ent_cancel = entity.clone();
                let non_identical: Vec<_> = diffs
                    .iter()
                    .filter(|d| d.diff_type != DiffType::Identical)
                    .collect();

                let body = div()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .children(
                                [
                                    (SyncDirection::LocalToRemote, "Local → Remote"),
                                    (SyncDirection::RemoteToLocal, "Remote → Local"),
                                    (SyncDirection::Bidirectional, "Bidirectional"),
                                ]
                                .into_iter()
                                .map(|(d, lbl)| {
                                    let sel = *direction == d;
                                    let ent_d = entity.clone();
                                    chip(
                                        SharedString::from(format!("sftp-sync-dir-{lbl}")),
                                        lbl,
                                        sel,
                                        move |_, cx| {
                                            let dir = d.clone();
                                            ent_d.update(cx, |this, cx| {
                                                if let SftpOverlay::CompareSync {
                                                    direction, ..
                                                } = &mut this.overlay
                                                {
                                                    *direction = dir;
                                                    cx.notify();
                                                }
                                            });
                                        },
                                    )
                                }),
                            ),
                    )
                    .child(if *comparing {
                        div()
                            .h(px(260.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(c.text_muted)
                            .child("Comparing local and remote directories...")
                            .into_any_element()
                    } else if non_identical.is_empty() {
                        empty_state(
                            "check",
                            "Directories Match",
                            "Local and remote directories are already in sync.",
                            None,
                        )
                        .into_any_element()
                    } else {
                        div()
                            .id("sftp-diff-scroll")
                            .h(px(260.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(non_identical.into_iter().enumerate().map(|(i, d)| {
                                let badge = match d.diff_type {
                                    DiffType::OnlyLocal => Badge::new("Only Local").accent(),
                                    DiffType::OnlyRemote => Badge::new("Only Remote").accent(),
                                    DiffType::SizeDiffers => Badge::new("Size Differs").danger(),
                                    DiffType::TimeDiffers => Badge::new("Time Differs"),
                                    DiffType::PermissionsDiffer => Badge::new("Perms"),
                                    DiffType::ChecksumDiffers => Badge::new("Checksum").danger(),
                                    DiffType::Identical => Badge::new("Same").success(),
                                };
                                div()
                                    .id(SharedString::from(format!("sftp-diff-{i}")))
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(c.bg_secondary)
                                    .border_1()
                                    .border_color(c.border_subtle)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(c.text_primary)
                                            .truncate()
                                            .child(d.path.clone()),
                                    )
                                    .child(badge)
                            }))
                            .into_any_element()
                    });

                let footer = div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .w_full()
                    .child(Button::new("sftp-sync-close", "Close").on_click(move |_, cx| {
                        ent_cancel.update(cx, |this, cx| {
                            this.overlay = SftpOverlay::None;
                            cx.notify();
                        });
                    }))
                    .child(
                        Button::new(
                            "sftp-sync-run",
                            if *syncing { "Syncing..." } else { "Run Sync" },
                        )
                        .primary()
                        .icon("git-compare")
                        .on_click(move |_, cx| {
                            let d = dir_cur.clone();
                            ent_sync.update(cx, |this, cx| this.run_sync_dirs(d, cx));
                        }),
                    );
                Modal::new("Compare & Sync Directories", px(640.0), px(480.0), body)
                    .icon("git-compare")
                    .footer(footer)
                    .on_close(move |_, cx| {
                        ent_close.update(cx, |this, cx| {
                            this.request_close_overlay(cx);
                        });
                    })
                    .into_any_element()
            }
        }
    }
}
