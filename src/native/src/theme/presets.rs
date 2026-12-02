// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::TerminalTheme;

macro_rules! theme {
    (bg: $bg:expr, fg: $fg:expr) => {
        TerminalTheme {
            background: $bg.to_string(),
            foreground: $fg.to_string(),
            cursor: None,
            black: None,
            red: None,
            green: None,
            yellow: None,
            blue: None,
            magenta: None,
            cyan: None,
            white: None,
            bright_black: None,
            bright_red: None,
            bright_green: None,
            bright_yellow: None,
            bright_blue: None,
            bright_magenta: None,
            bright_cyan: None,
            bright_white: None,
        }
    };
    (
        bg: $bg:expr, fg: $fg:expr, cursor: $cursor:expr,
        black: $k:expr, red: $r:expr, green: $g:expr, yellow: $y:expr,
        blue: $b:expr, magenta: $m:expr, cyan: $c:expr, white: $w:expr,
        bblack: $bk:expr, bred: $br:expr, bgreen: $bg2:expr, byellow: $by:expr,
        bblue: $bb:expr, bmagenta: $bm:expr, bcyan: $bc:expr, bwhite: $bw:expr
    ) => {
        TerminalTheme {
            background: $bg.to_string(),
            foreground: $fg.to_string(),
            cursor: Some($cursor.to_string()),
            black: Some($k.to_string()),
            red: Some($r.to_string()),
            green: Some($g.to_string()),
            yellow: Some($y.to_string()),
            blue: Some($b.to_string()),
            magenta: Some($m.to_string()),
            cyan: Some($c.to_string()),
            white: Some($w.to_string()),
            bright_black: Some($bk.to_string()),
            bright_red: Some($br.to_string()),
            bright_green: Some($bg2.to_string()),
            bright_yellow: Some($by.to_string()),
            bright_blue: Some($bb.to_string()),
            bright_magenta: Some($bm.to_string()),
            bright_cyan: Some($bc.to_string()),
            bright_white: Some($bw.to_string()),
        }
    };
}

/// All 28 built-in terminal themes matching `src/vue/config/terminalThemes.ts`.
pub const BUILTIN_THEMES: &[(&str, fn() -> TerminalTheme)] = &[
    ("Default", || theme!(bg: "#171717", fg: "#d4d4d4")),
    ("Arc Dark", || theme!(
        bg: "#2f343f", fg: "#d3dae3", cursor: "#d3dae3",
        black: "#4b5162", red: "#e67e80", green: "#a7c080", yellow: "#dbbc7f",
        blue: "#7fbbb3", magenta: "#d699b6", cyan: "#83c092", white: "#d3dae3",
        bblack: "#4b5162", bred: "#e67e80", bgreen: "#a7c080", byellow: "#dbbc7f",
        bblue: "#7fbbb3", bmagenta: "#d699b6", bcyan: "#83c092", bwhite: "#d3dae3"
    )),
    ("Ayu Mirage", || theme!(
        bg: "#232936", fg: "#cbccc6", cursor: "#ffcc66",
        black: "#191e2a", red: "#ff3333", green: "#b8cc52", yellow: "#e6c446",
        blue: "#36a3d9", magenta: "#f07078", cyan: "#95e6cb", white: "#c7c7c7",
        bblack: "#686868", bred: "#f27983", bgreen: "#a6cc70", byellow: "#ffcc66",
        bblue: "#5ccfe6", bmagenta: "#d4bfff", bcyan: "#95e6cb", bwhite: "#ffffff"
    )),
    ("Catppuccin Frappe", || theme!(
        bg: "#303446", fg: "#c6d0f5", cursor: "#c6d0f5",
        black: "#575268", red: "#ed8796", green: "#a6da95", yellow: "#eed49f",
        blue: "#8aadf4", magenta: "#f5bde6", cyan: "#8bd5ca", white: "#c6d0f5",
        bblack: "#787c99", bred: "#ed8796", bgreen: "#a6da95", byellow: "#eed49f",
        bblue: "#8aadf4", bmagenta: "#f5bde6", bcyan: "#8bd5ca", bwhite: "#c6d0f5"
    )),
    ("Catppuccin Latte", || theme!(
        bg: "#eff1f5", fg: "#4c4f69", cursor: "#575268",
        black: "#6c6f85", red: "#d20f39", green: "#40a02b", yellow: "#df8e1d",
        blue: "#1e66f5", magenta: "#ea76cb", cyan: "#179299", white: "#4c4f69",
        bblack: "#9ca0b0", bred: "#d20f39", bgreen: "#40a02b", byellow: "#df8e1d",
        bblue: "#1e66f5", bmagenta: "#ea76cb", bcyan: "#179299", bwhite: "#4c4f69"
    )),
    ("Catppuccin Macchiato", || theme!(
        bg: "#24273a", fg: "#cad3f5", cursor: "#cad3f5",
        black: "#494d64", red: "#ed8796", green: "#a6da95", yellow: "#eed49f",
        blue: "#8aadf4", magenta: "#f5bde6", cyan: "#8bd5ca", white: "#cad3f5",
        bblack: "#6c7086", bred: "#ed8796", bgreen: "#a6da95", byellow: "#eed49f",
        bblue: "#8aadf4", bmagenta: "#f5bde6", bcyan: "#8bd5ca", bwhite: "#cad3f5"
    )),
    ("Catppuccin Mocha", || theme!(
        bg: "#1e1e2e", fg: "#cdd6f4", cursor: "#f5e0dc",
        black: "#45475a", red: "#f38ba8", green: "#a6e3a1", yellow: "#f9e2af",
        blue: "#89b4fa", magenta: "#f5c2e7", cyan: "#94e2d5", white: "#cdd6f4",
        bblack: "#585b70", bred: "#f38ba8", bgreen: "#a6e3a1", byellow: "#f9e2af",
        bblue: "#89b4fa", bmagenta: "#f5c2e7", bcyan: "#94e2d5", bwhite: "#cdd6f4"
    )),
    ("Dracula", || theme!(
        bg: "#282a36", fg: "#f8f8f2", cursor: "#f8f8f0",
        black: "#21222c", red: "#ff5555", green: "#50fa7b", yellow: "#f1fa8c",
        blue: "#6272a4", magenta: "#ff79c6", cyan: "#8be9fd", white: "#f8f8f2",
        bblack: "#6272a4", bred: "#ff6e6e", bgreen: "#69ff94", byellow: "#ffffa5",
        bblue: "#8fa1ff", bmagenta: "#ff92d0", bcyan: "#9aedff", bwhite: "#ffffff"
    )),
    ("Gruvbox Dark", || theme!(
        bg: "#282828", fg: "#ebdbb2", cursor: "#fe8019",
        black: "#282828", red: "#cc241d", green: "#98971a", yellow: "#d79921",
        blue: "#458588", magenta: "#b16286", cyan: "#689d6a", white: "#a89984",
        bblack: "#928374", bred: "#fb4934", bgreen: "#b8bb26", byellow: "#fabd2f",
        bblue: "#83a598", bmagenta: "#d3869b", bcyan: "#8ec07c", bwhite: "#ebdbb2"
    )),
    ("Gruvbox Light", || theme!(
        bg: "#fbf1c7", fg: "#3c3836", cursor: "#d65d0e",
        black: "#3c3836", red: "#9d0006", green: "#79740e", yellow: "#b57614",
        blue: "#076678", magenta: "#8f3f71", cyan: "#427b58", white: "#ebdbb2",
        bblack: "#7c6f64", bred: "#cc241d", bgreen: "#98971a", byellow: "#d79921",
        bblue: "#458588", bmagenta: "#b16286", bcyan: "#689d6a", bwhite: "#3c3836"
    )),
    ("Gruvbox Material", || theme!(
        bg: "#282828", fg: "#d4be98", cursor: "#d4be98",
        black: "#32302f", red: "#ea6962", green: "#a9b665", yellow: "#d8a657",
        blue: "#7daea3", magenta: "#d3869b", cyan: "#89b482", white: "#d4be98",
        bblack: "#928374", bred: "#ea6962", bgreen: "#a9b665", byellow: "#d8a657",
        bblue: "#7daea3", bmagenta: "#d3869b", bcyan: "#89b482", bwhite: "#f2e5bc"
    )),
    ("High Contrast", || theme!(
        bg: "#000000", fg: "#ffffff", cursor: "#ffffff",
        black: "#000000", red: "#ff0000", green: "#00ff00", yellow: "#ffff00",
        blue: "#0000ff", magenta: "#ff00ff", cyan: "#00ffff", white: "#ffffff",
        bblack: "#555555", bred: "#ff5555", bgreen: "#55ff55", byellow: "#ffff55",
        bblue: "#5555ff", bmagenta: "#ff55ff", bcyan: "#55ffff", bwhite: "#ffffff"
    )),
    ("Horizon Dark", || theme!(
        bg: "#1c1e26", fg: "#e0e0e0", cursor: "#e95678",
        black: "#16161c", red: "#e95678", green: "#29d398", yellow: "#fab795",
        blue: "#26bbd9", magenta: "#ee64ac", cyan: "#59e1e3", white: "#e0e0e0",
        bblack: "#6f6f70", bred: "#ec6a88", bgreen: "#3fdaa4", byellow: "#fbc3a7",
        bblue: "#3fc4de", bmagenta: "#f075b5", bcyan: "#6be4e6", bwhite: "#ffffff"
    )),
    ("Material", || theme!(
        bg: "#263238", fg: "#eeffff", cursor: "#ffcc00",
        black: "#000000", red: "#ff5370", green: "#c3e88d", yellow: "#ffcb6b",
        blue: "#82aaff", magenta: "#c792ea", cyan: "#89ddff", white: "#ffffff",
        bblack: "#546e7a", bred: "#ff5370", bgreen: "#c3e88d", byellow: "#ffcb6b",
        bblue: "#82aaff", bmagenta: "#c792ea", bcyan: "#89ddff", bwhite: "#ffffff"
    )),
    ("Monokai", || theme!(
        bg: "#272822", fg: "#f8f8f2", cursor: "#f8f8f0",
        black: "#272822", red: "#f92672", green: "#a6e22e", yellow: "#f4bf75",
        blue: "#66d9ef", magenta: "#ae81ff", cyan: "#38bee3", white: "#f8f8f2",
        bblack: "#75715e", bred: "#f92672", bgreen: "#a6e22e", byellow: "#f4bf75",
        bblue: "#66d9ef", bmagenta: "#ae81ff", bcyan: "#38bee3", bwhite: "#f9f8f5"
    )),
    ("Night Owl", || theme!(
        bg: "#011627", fg: "#d6deeb", cursor: "#80a4c2",
        black: "#011627", red: "#ef5350", green: "#22da6e", yellow: "#c5e478",
        blue: "#82aaff", magenta: "#c792ea", cyan: "#21c7a8", white: "#ffffff",
        bblack: "#575656", bred: "#ef5350", bgreen: "#22da6e", byellow: "#ffeb95",
        bblue: "#82aaff", bmagenta: "#c792ea", bcyan: "#7fdbca", bwhite: "#ffffff"
    )),
    ("Nord", || theme!(
        bg: "#2e3440", fg: "#d8dee9", cursor: "#88c0d0",
        black: "#3b4252", red: "#bf616a", green: "#a3be8c", yellow: "#ebcb8b",
        blue: "#81a1c1", magenta: "#b48ead", cyan: "#88c0d0", white: "#e5e9f0",
        bblack: "#4c566a", bred: "#bf616a", bgreen: "#a3be8c", byellow: "#ebcb8b",
        bblue: "#8fbcbb", bmagenta: "#b48ead", bcyan: "#8fbcbb", bwhite: "#eceff4"
    )),
    ("One Dark", || theme!(
        bg: "#282c34", fg: "#abb2bf", cursor: "#528bff",
        black: "#282c34", red: "#e06c75", green: "#98c379", yellow: "#e5c07b",
        blue: "#61afef", magenta: "#c678dd", cyan: "#56b6c2", white: "#dcdfe4",
        bblack: "#5a6374", bred: "#e06c75", bgreen: "#98c379", byellow: "#e5c07b",
        bblue: "#61afef", bmagenta: "#c678dd", bcyan: "#56b6c2", bwhite: "#ffffff"
    )),
    ("One Light", || theme!(
        bg: "#fafafa", fg: "#383a42", cursor: "#528bff",
        black: "#383a42", red: "#e45649", green: "#50a14f", yellow: "#c18401",
        blue: "#4078f2", magenta: "#a626a4", cyan: "#0184bc", white: "#fafafa",
        bblack: "#4f5259", bred: "#e45649", bgreen: "#50a14f", byellow: "#c18401",
        bblue: "#4078f2", bmagenta: "#a626a4", bcyan: "#0184bc", bwhite: "#ffffff"
    )),
    ("Palenight", || theme!(
        bg: "#292d3e", fg: "#a6accd", cursor: "#ffcb6b",
        black: "#292d3e", red: "#f07178", green: "#c3e88d", yellow: "#ffcb6b",
        blue: "#82aaff", magenta: "#c792ea", cyan: "#89ddff", white: "#d0d0d0",
        bblack: "#434758", bred: "#ff8b92", bgreen: "#ddffa7", byellow: "#ffe585",
        bblue: "#9cc4ff", bmagenta: "#e1acff", bcyan: "#a3f7ff", bwhite: "#ffffff"
    )),
    ("PaperColor Dark", || theme!(
        bg: "#1c1c1c", fg: "#d0d0d0", cursor: "#d0d0d0",
        black: "#1c1c1c", red: "#af005f", green: "#5faf00", yellow: "#d7af5f",
        blue: "#5fafd7", magenta: "#808080", cyan: "#d7875f", white: "#d0d0d0",
        bblack: "#585858", bred: "#5faf5f", bgreen: "#afd700", byellow: "#af87d7",
        bblue: "#ffaf00", bmagenta: "#ff5faf", bcyan: "#00afaf", bwhite: "#5f8787"
    )),
    ("PaperColor Light", || theme!(
        bg: "#eeeeee", fg: "#878787", cursor: "#878787",
        black: "#eeeeee", red: "#af0000", green: "#008700", yellow: "#5f8700",
        blue: "#0087af", magenta: "#870087", cyan: "#005f87", white: "#444444",
        bblack: "#bcbcbc", bred: "#d70000", bgreen: "#d70087", byellow: "#8700af",
        bblue: "#d75f00", bmagenta: "#d75f00", bcyan: "#005faf", bwhite: "#005f87"
    )),
    ("Solarized Dark", || theme!(
        bg: "#002b36", fg: "#839496", cursor: "#93a1a1",
        black: "#073642", red: "#dc322f", green: "#859900", yellow: "#b58900",
        blue: "#268bd2", magenta: "#d33682", cyan: "#2aa198", white: "#eee8d5",
        bblack: "#002b36", bred: "#cb4b16", bgreen: "#586e75", byellow: "#657b83",
        bblue: "#268bd2", bmagenta: "#6c71c4", bcyan: "#2aa198", bwhite: "#fdf6e3"
    )),
    ("Solarized Light", || theme!(
        bg: "#fdf6e3", fg: "#657b83", cursor: "#93a1a1",
        black: "#073642", red: "#dc322f", green: "#859900", yellow: "#b58900",
        blue: "#268bd2", magenta: "#d33682", cyan: "#2aa198", white: "#eee8d5",
        bblack: "#002b36", bred: "#cb4b16", bgreen: "#586e75", byellow: "#657b83",
        bblue: "#268bd2", bmagenta: "#6c71c4", bcyan: "#2aa198", bwhite: "#fdf6e3"
    )),
    ("SynthWave '84", || theme!(
        bg: "#2b213a", fg: "#f92aad", cursor: "#f92aad",
        black: "#241b2f", red: "#fe4450", green: "#72f1b8", yellow: "#fede5d",
        blue: "#03edf9", magenta: "#f92aad", cyan: "#3fffd9", white: "#fff",
        bblack: "#9d8ec7", bred: "#f97e72", bgreen: "#72f1b8", byellow: "#fff5b1",
        bblue: "#03edf9", bmagenta: "#f92aad", bcyan: "#3fffd9", bwhite: "#fff"
    )),
    ("Tokyo Night", || theme!(
        bg: "#1a1b26", fg: "#a9b1d6", cursor: "#c0caf5",
        black: "#15161e", red: "#f7768e", green: "#9ece6a", yellow: "#e0af68",
        blue: "#7aa2f7", magenta: "#bb9af7", cyan: "#7dcfff", white: "#a9b1d6",
        bblack: "#414868", bred: "#f7768e", bgreen: "#9ece6a", byellow: "#e0af68",
        bblue: "#7aa2f7", bmagenta: "#bb9af7", bcyan: "#7dcfff", bwhite: "#c0caf5"
    )),
    ("VSCode Dark", || theme!(
        bg: "#1e1e1e", fg: "#d4d4d4", cursor: "#aeafad",
        black: "#000000", red: "#cd3131", green: "#0dbc79", yellow: "#e5e510",
        blue: "#2472c8", magenta: "#bc3fbc", cyan: "#11a8cd", white: "#e5e5e5",
        bblack: "#666666", bred: "#f14c4c", bgreen: "#23d18b", byellow: "#f5f543",
        bblue: "#3b8eea", bmagenta: "#d670d6", bcyan: "#29b8db", bwhite: "#e5e5e5"
    )),
    ("VSCode Light", || theme!(
        bg: "#ffffff", fg: "#333333", cursor: "#000000",
        black: "#000000", red: "#cd3131", green: "#0dbc79", yellow: "#e5e510",
        blue: "#2472c8", magenta: "#bc3fbc", cyan: "#11a8cd", white: "#e5e5e5",
        bblack: "#666666", bred: "#f14c4c", bgreen: "#23d18b", byellow: "#f5f543",
        bblue: "#3b8eea", bmagenta: "#d670d6", bcyan: "#29b8db", bwhite: "#e5e5e5"
    )),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{parse_hex_color, ThemePalette};

    #[test]
    fn all_28_builtin_themes_parse_cleanly() {
        assert_eq!(BUILTIN_THEMES.len(), 28);
        for (name, builder) in BUILTIN_THEMES {
            let theme = builder();
            assert!(
                parse_hex_color(&theme.background).is_some(),
                "Invalid background for {name}"
            );
            assert!(
                parse_hex_color(&theme.foreground).is_some(),
                "Invalid foreground for {name}"
            );
            let palette = ThemePalette::from_theme(&theme);
            assert!(palette.ansi.len() == 16);
        }
    }
}
