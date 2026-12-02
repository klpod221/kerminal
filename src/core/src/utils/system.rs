// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::env;
use std::path::PathBuf;
use std::process::Command;

/// Returns the shared Kerminal application data directory (`com.klpod221.kerminal`).
pub fn get_app_data_dir() -> PathBuf {
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("com.klpod221.kerminal");

    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        log::warn!("Could not create app data directory {:?}: {}", data_dir, e);
    }

    data_dir
}

/// Returns the current `username@hostname` string for terminal titles.
pub fn get_user_hostname() -> String {
    let username = env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_else(|_| "user".to_string());

    let hostname = gethostname::gethostname().to_string_lossy().to_string();

    format!("{}@{}", username, hostname)
}

/// Lists available system font families, ensuring `"FiraCode Nerd Font"` is first.
pub fn get_system_fonts() -> Vec<String> {
    let mut fonts = HashSet::new();

    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = Command::new("fc-list").arg(":").arg("family").output() {
            if let Ok(result) = String::from_utf8(output.stdout) {
                for line in result.lines() {
                    let font_name = line.split(',').next().unwrap_or("").trim();
                    if !font_name.is_empty() {
                        fonts.insert(font_name.to_string());
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = Command::new("system_profiler").arg("SPFontsDataType").output() {
            if let Ok(result) = String::from_utf8(output.stdout) {
                for line in result.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("Family:") {
                        let font_name = trimmed.replace("Family:", "").trim().to_string();
                        if !font_name.is_empty() {
                            fonts.insert(font_name);
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;

        const FONTS_REG_PATH: &str =
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
        let suffixes = [" (TrueType)", " (OpenType)", " (Type 1)"];

        let strip_suffix = |name: &str| -> String {
            let mut s = name.to_string();
            for suffix in &suffixes {
                if s.ends_with(suffix) {
                    s.truncate(s.len() - suffix.len());
                    break;
                }
            }
            s.trim().to_string()
        };

        if let Ok(hklm) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(FONTS_REG_PATH) {
            for (name, _value) in hklm.enum_values().flatten() {
                let font_name = strip_suffix(&name);
                if !font_name.is_empty() {
                    fonts.insert(font_name);
                }
            }
        }

        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(FONTS_REG_PATH) {
            for (name, _value) in hkcu.enum_values().flatten() {
                let font_name = strip_suffix(&name);
                if !font_name.is_empty() {
                    fonts.insert(font_name);
                }
            }
        }
    }

    fonts.insert("FiraCode Nerd Font".to_string());

    let mut font_list: Vec<String> = fonts.into_iter().collect();
    font_list.sort();

    if let Some(pos) = font_list.iter().position(|f| f == "FiraCode Nerd Font") {
        let firacode = font_list.remove(pos);
        font_list.insert(0, firacode);
    }

    font_list
}
