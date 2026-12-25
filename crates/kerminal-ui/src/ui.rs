// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod badge;
pub mod button;
#[cfg(feature = "code-editor")]
pub mod code_editor;
#[cfg(feature = "color-picker")]
pub mod color_picker;
pub mod context_menu;
pub mod drawer;
#[cfg(feature = "env-var-editor")]
pub mod env_var_editor;
pub mod form;
pub mod icon;
#[cfg(feature = "markdown")]
pub mod markdown;
pub mod modal;
pub mod select;
pub mod size;
pub mod text_input;
pub mod toast;

pub use badge::Badge;
pub use button::Button;
#[cfg(feature = "code-editor")]
pub use code_editor::CodeEditor;
#[cfg(feature = "color-picker")]
pub use color_picker::{parse_hex_color, ColorPicker};
pub use context_menu::{
    context_menu_store, render_context_menu_overlay, ContextMenuItem, ContextMenuStore,
    ContextMenuStoreHandle,
};
pub use drawer::{Drawer, DrawerPosition};
#[cfg(feature = "env-var-editor")]
pub use env_var_editor::EnvVarEditor;
pub use form::{
    alert_box, checkbox, chip, confirm_delete_button, empty_state, field_label, form_field,
    toggle_switch, AlertKind,
};
pub use icon::icon;
#[cfg(feature = "markdown")]
pub use markdown::{parse_inline_markdown, render_markdown, InlineSpan};
pub use modal::Modal;
pub use select::{select_field, select_field_sized, SelectOption};
pub use size::ControlSize;
pub use text_input::{TextInput, TextInputAction};
pub use toast::{render_toast_stack, ToastKind, ToastMessage};
