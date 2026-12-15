// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod detached_window;
pub mod layout;
pub mod panel_view;
mod profiles;
pub mod store;
pub mod tab_bar;
pub mod terminal_registry;
mod terminal_spawn;
mod ui_events;

pub use layout::SplitDirection;
pub use panel_view::PanelManagerView;
pub use store::{workspace_store, WorkspaceStore, WorkspaceStoreHandle};
