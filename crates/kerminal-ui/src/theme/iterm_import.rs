// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Zero-dependency Apple plist `.itermcolors` color scheme importer.

use crate::theme::{CustomTheme, TerminalTheme};
use std::time::{SystemTime, UNIX_EPOCH};

/// Parses an iTerm2 `.itermcolors` XML plist into a Kerminal `CustomTheme`.
pub fn parse_itermcolors(xml: &str, name: &str) -> Result<CustomTheme, String> {
    let bg = extract_color_hex(xml, "Background Color")
        .ok_or_else(|| "Missing 'Background Color' in .itermcolors file".to_string())?;
    let fg = extract_color_hex(xml, "Foreground Color")
        .ok_or_else(|| "Missing 'Foreground Color' in .itermcolors file".to_string())?;

    let colors = TerminalTheme {
        background: bg,
        foreground: fg,
        cursor: extract_color_hex(xml, "Cursor Color"),
        black: extract_color_hex(xml, "Ansi 0 Color"),
        red: extract_color_hex(xml, "Ansi 1 Color"),
        green: extract_color_hex(xml, "Ansi 2 Color"),
        yellow: extract_color_hex(xml, "Ansi 3 Color"),
        blue: extract_color_hex(xml, "Ansi 4 Color"),
        magenta: extract_color_hex(xml, "Ansi 5 Color"),
        cyan: extract_color_hex(xml, "Ansi 6 Color"),
        white: extract_color_hex(xml, "Ansi 7 Color"),
        bright_black: extract_color_hex(xml, "Ansi 8 Color"),
        bright_red: extract_color_hex(xml, "Ansi 9 Color"),
        bright_green: extract_color_hex(xml, "Ansi 10 Color"),
        bright_yellow: extract_color_hex(xml, "Ansi 11 Color"),
        bright_blue: extract_color_hex(xml, "Ansi 12 Color"),
        bright_magenta: extract_color_hex(xml, "Ansi 13 Color"),
        bright_cyan: extract_color_hex(xml, "Ansi 14 Color"),
        bright_white: extract_color_hex(xml, "Ansi 15 Color"),
    };

    let clean_name = name.trim();
    let display_name = if clean_name.is_empty() {
        "Imported Theme".to_string()
    } else {
        clean_name.to_string()
    };
    let slug: String = display_name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string());

    Ok(CustomTheme {
        id: format!("iterm-{slug}-{ts}"),
        name: display_name,
        colors,
        created_at: ts.clone(),
        updated_at: ts,
    })
}

fn extract_color_hex(xml: &str, key_name: &str) -> Option<String> {
    let needle = format!("<key>{key_name}</key>");
    let key_pos = xml.find(&needle)?;
    let after_key = &xml[key_pos + needle.len()..];
    let dict_start = after_key.find("<dict>")?;
    let inside = &after_key[dict_start + "<dict>".len()..];
    let dict_end = inside.find("</dict>")?;
    let block = &inside[..dict_end];

    let r = extract_component(block, "Red Component")?;
    let g = extract_component(block, "Green Component")?;
    let b = extract_component(block, "Blue Component")?;

    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

fn extract_component(block: &str, component_key: &str) -> Option<u8> {
    let needle = format!("<key>{component_key}</key>");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let val_str = if let Some(inner) = rest.strip_prefix("<real>") {
        let end = inner.find("</real>")?;
        &inner[..end]
    } else if let Some(inner) = rest.strip_prefix("<integer>") {
        let end = inner.find("</integer>")?;
        &inner[..end]
    } else {
        return None;
    };
    let v = val_str.trim().parse::<f64>().ok()?;
    Some((v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_itermcolors_plist() {
        let sample = r#"
<plist version="1.0"><dict>
    <key>Background Color</key>
    <dict>
        <key>Red Component</key><real>0.1</real>
        <key>Green Component</key><real>0.2</real>
        <key>Blue Component</key><real>0.3</real>
    </dict>
    <key>Foreground Color</key>
    <dict>
        <key>Red Component</key><real>1.0</real>
        <key>Green Component</key><real>1.0</real>
        <key>Blue Component</key><real>1.0</real>
    </dict>
    <key>Ansi 1 Color</key>
    <dict>
        <key>Red Component</key><real>1</real>
        <key>Green Component</key><integer>0</integer>
        <key>Blue Component</key><real>0.5</real>
    </dict>
</dict></plist>
"#;
        let theme = parse_itermcolors(sample, "My Scheme").unwrap();
        assert_eq!(theme.name, "My Scheme");
        assert_eq!(theme.colors.background, "#1a334d");
        assert_eq!(theme.colors.foreground, "#ffffff");
        assert_eq!(theme.colors.red.as_deref(), Some("#ff0080"));
    }

    #[test]
    fn rejects_invalid_itermcolors_without_bg_fg() {
        assert!(parse_itermcolors("<plist></plist>", "Bad").is_err());
    }
}
