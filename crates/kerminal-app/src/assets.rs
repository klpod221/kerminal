// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// Kerminal-specific assets (logo). Standard Lucide SVG icons are served by
/// `klpod221_ui::UiKitAssets` via `CompositeAssetSource`.
pub struct KerminalAssets;

pub const LOGO_BYTES: &[u8] = include_bytes!("../assets/images/logo_250.png");
pub const FIRA_CODE_NERD_FONT: &[u8] =
    include_bytes!("../assets/fonts/FiraCodeNerdFont.ttf");

impl AssetSource for KerminalAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "images/logo_250.png" {
            return Ok(Some(Cow::Borrowed(LOGO_BYTES)));
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if "images/logo_250.png".starts_with(path) {
            return Ok(vec![SharedString::from("images/logo_250.png")]);
        }
        Ok(Vec::new())
    }
}
