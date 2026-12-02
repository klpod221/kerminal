// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{AssetSource, Result, SharedString};
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
struct EmbeddedIcons;

/// Embedded official Lucide SVG icons & app logo served to GPUI (`svg().path(...)` / `img(...)`).
pub struct KerminalAssets;

const LOGO_BYTES: &[u8] = include_bytes!("../../vue/assets/images/logo_250.png");
pub const FIRA_CODE_NERD_FONT: &[u8] =
    include_bytes!("../../vue/assets/fonts/FiraCodeNerdFont.ttf");

impl AssetSource for KerminalAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "images/logo_250.png" {
            return Ok(Some(Cow::Borrowed(LOGO_BYTES)));
        }
        Ok(EmbeddedIcons::get(path).map(|f| f.data))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = EmbeddedIcons::iter()
            .filter(|p| p.starts_with(path))
            .map(|p| SharedString::from(p.into_owned()))
            .collect();
        if "images/logo_250.png".starts_with(path) {
            items.push(SharedString::from("images/logo_250.png"));
        }
        Ok(items)
    }
}
