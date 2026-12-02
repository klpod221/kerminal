// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::Keystroke;
use kerminal_core::services::settings::SettingsStore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// All 27 keyboard shortcut actions matching `src/vue/types/shortcuts.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShortcutAction {
    SplitVertical,
    SplitHorizontal,
    HistorySearch,
    NewTab,
    CloseTab,
    NextTab,
    ToggleBroadcast,
    SwitchToTab1,
    SwitchToTab2,
    SwitchToTab3,
    SwitchToTab4,
    SwitchToTab5,
    SwitchToTab6,
    SwitchToTab7,
    SwitchToTab8,
    SwitchToTab9,
    FocusNextPanel,
    FocusPreviousPanel,
    OpenWorkspace,
    OpenFileBrowser,
    OpenSSHProfiles,
    OpenSavedCommands,
    OpenCommandPalette,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    StartTour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutCategory {
    Terminal,
    Navigation,
    Display,
    Help,
}

impl ShortcutCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Terminal => "Terminal",
            Self::Navigation => "Navigation",
            Self::Display => "Display",
            Self::Help => "Help",
        }
    }

    pub const ALL: [Self; 4] = [
        Self::Terminal,
        Self::Navigation,
        Self::Display,
        Self::Help,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding {
    pub key: String,
    #[serde(default, rename = "ctrlKey")]
    pub ctrl: bool,
    #[serde(default, rename = "shiftKey")]
    pub shift: bool,
    #[serde(default, rename = "altKey")]
    pub alt: bool,
}

impl KeyBinding {
    pub fn new(key: &str, ctrl: bool, shift: bool, alt: bool) -> Self {
        Self {
            key: key.to_string(),
            ctrl,
            shift,
            alt,
        }
    }

    pub fn format(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            #[cfg(target_os = "macos")]
            parts.push("Cmd".to_string());
            #[cfg(not(target_os = "macos"))]
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        let key_label = match self.key.as_str() {
            "arrowright" | "ArrowRight" => "Right".to_string(),
            "arrowleft" | "ArrowLeft" => "Left".to_string(),
            "tab" | "Tab" => "Tab".to_string(),
            other if other.len() == 1 => other.to_uppercase(),
            other => other.to_string(),
        };
        parts.push(key_label);
        parts.join("+")
    }

    pub fn matches_keystroke(&self, ks: &Keystroke) -> bool {
        let primary_ctrl = if cfg!(target_os = "macos") {
            ks.modifiers.platform
        } else {
            ks.modifiers.control
        };

        if self.ctrl != primary_ctrl
            || self.shift != ks.modifiers.shift
            || self.alt != ks.modifiers.alt
        {
            return false;
        }

        let target_key = self.key.to_ascii_lowercase();
        let actual_key = ks.key.to_ascii_lowercase();
        if target_key == actual_key {
            return true;
        }

        // Handle shifted symbols like Ctrl+Shift+/ ('?') or Ctrl+= ('+')
        if let Some(ch) = ks.key_char.as_deref() {
            if ch.eq_ignore_ascii_case(&self.key) {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone)]
pub struct KeyboardShortcut {
    pub id: ShortcutAction,
    pub label: &'static str,
    pub category: ShortcutCategory,
    pub default_binding: KeyBinding,
    pub custom_binding: Option<KeyBinding>,
}

impl KeyboardShortcut {
    pub fn active_binding(&self) -> &KeyBinding {
        self.custom_binding.as_ref().unwrap_or(&self.default_binding)
    }

    pub fn is_customized(&self) -> bool {
        self.custom_binding.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct ShortcutConflict {
    pub binding_label: String,
    pub actions: Vec<ShortcutAction>,
}

/// Manages all 27 shortcuts with `settings.json` persistence and conflict detection.
pub struct ShortcutRegistry {
    shortcuts: Vec<KeyboardShortcut>,
}

impl ShortcutRegistry {
    pub fn load(store: &SettingsStore) -> Self {
        let mut shortcuts = default_shortcuts();
        if let Some(overrides) = store.get::<HashMap<ShortcutAction, KeyBinding>>("keyboard-shortcuts")
        {
            for sc in &mut shortcuts {
                if let Some(custom) = overrides.get(&sc.id) {
                    sc.custom_binding = Some(custom.clone());
                }
            }
        }
        Self { shortcuts }
    }

    pub fn shortcuts(&self) -> &[KeyboardShortcut] {
        &self.shortcuts
    }

    pub fn match_keystroke(&self, ks: &Keystroke) -> Option<ShortcutAction> {
        self.shortcuts
            .iter()
            .find(|s| s.active_binding().matches_keystroke(ks))
            .map(|s| s.id)
    }

    pub fn detect_conflicts(&self) -> Vec<ShortcutConflict> {
        let mut by_binding: HashMap<(String, bool, bool, bool), Vec<ShortcutAction>> =
            HashMap::new();
        for sc in &self.shortcuts {
            let b = sc.active_binding();
            let key = (b.key.to_ascii_lowercase(), b.ctrl, b.shift, b.alt);
            by_binding.entry(key).or_default().push(sc.id);
        }

        by_binding
            .into_iter()
            .filter(|(_, actions)| actions.len() > 1)
            .map(|((k, c, s, a), actions)| ShortcutConflict {
                binding_label: KeyBinding::new(&k, c, s, a).format(),
                actions,
            })
            .collect()
    }

    pub fn reset_all(&mut self, store: &SettingsStore) {
        for sc in &mut self.shortcuts {
            sc.custom_binding = None;
        }
        let _ = store.delete("keyboard-shortcuts");
    }
}

/// Subsequence fuzzy scorer (exact > prefix > substring > subsequence).
pub fn fuzzy_score(query: &str, target: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let t = target.to_ascii_lowercase();

    if t == q {
        return Some(1000);
    }
    if t.starts_with(&q) {
        return Some(500 - t.len() as i32);
    }
    if let Some(pos) = t.find(&q) {
        return Some(300 - pos as i32);
    }

    let mut score = 0i32;
    let mut t_iter = t.chars().enumerate();
    let mut prev_idx: Option<usize> = None;

    for qc in q.chars() {
        let mut found = None;
        for (idx, tc) in t_iter.by_ref() {
            if tc == qc {
                found = Some(idx);
                break;
            }
        }
        let idx = found?;
        if let Some(prev) = prev_idx {
            if idx == prev + 1 {
                score += 15;
            } else {
                score += 2;
            }
        } else {
            score += 10;
        }
        prev_idx = Some(idx);
    }

    Some(score)
}

fn default_shortcuts() -> Vec<KeyboardShortcut> {
    let sc = |id, label, category, key: &str, ctrl, shift, alt| KeyboardShortcut {
        id,
        label,
        category,
        default_binding: KeyBinding::new(key, ctrl, shift, alt),
        custom_binding: None,
    };

    vec![
        sc(ShortcutAction::SplitVertical, "Split Terminal Vertically", ShortcutCategory::Terminal, "k", true, false, false),
        sc(ShortcutAction::SplitHorizontal, "Split Terminal Horizontally", ShortcutCategory::Terminal, "l", true, false, false),
        sc(ShortcutAction::HistorySearch, "Search Command History", ShortcutCategory::Terminal, "h", true, false, false),
        sc(ShortcutAction::NewTab, "New Tab", ShortcutCategory::Terminal, "t", true, false, false),
        sc(ShortcutAction::CloseTab, "Close Tab", ShortcutCategory::Terminal, "w", true, false, false),
        sc(ShortcutAction::NextTab, "Next Tab", ShortcutCategory::Terminal, "tab", true, false, false),
        sc(ShortcutAction::ToggleBroadcast, "Toggle Broadcast Input", ShortcutCategory::Terminal, "b", true, true, false),
        sc(ShortcutAction::SwitchToTab1, "Switch to Tab 1", ShortcutCategory::Terminal, "1", true, false, false),
        sc(ShortcutAction::SwitchToTab2, "Switch to Tab 2", ShortcutCategory::Terminal, "2", true, false, false),
        sc(ShortcutAction::SwitchToTab3, "Switch to Tab 3", ShortcutCategory::Terminal, "3", true, false, false),
        sc(ShortcutAction::SwitchToTab4, "Switch to Tab 4", ShortcutCategory::Terminal, "4", true, false, false),
        sc(ShortcutAction::SwitchToTab5, "Switch to Tab 5", ShortcutCategory::Terminal, "5", true, false, false),
        sc(ShortcutAction::SwitchToTab6, "Switch to Tab 6", ShortcutCategory::Terminal, "6", true, false, false),
        sc(ShortcutAction::SwitchToTab7, "Switch to Tab 7", ShortcutCategory::Terminal, "7", true, false, false),
        sc(ShortcutAction::SwitchToTab8, "Switch to Tab 8", ShortcutCategory::Terminal, "8", true, false, false),
        sc(ShortcutAction::SwitchToTab9, "Switch to Tab 9", ShortcutCategory::Terminal, "9", true, false, false),
        sc(ShortcutAction::FocusNextPanel, "Focus Next Panel", ShortcutCategory::Navigation, "right", true, false, false),
        sc(ShortcutAction::FocusPreviousPanel, "Focus Previous Panel", ShortcutCategory::Navigation, "left", true, false, false),
        sc(ShortcutAction::OpenWorkspace, "Open Terminal Workspace", ShortcutCategory::Navigation, "`", true, false, false),
        sc(ShortcutAction::OpenFileBrowser, "Open File Browser", ShortcutCategory::Navigation, "f", true, true, false),
        sc(ShortcutAction::OpenSSHProfiles, "Open SSH Profiles", ShortcutCategory::Navigation, "s", true, true, false),
        sc(ShortcutAction::OpenSavedCommands, "Open Saved Commands", ShortcutCategory::Navigation, "c", true, false, true),
        sc(ShortcutAction::OpenCommandPalette, "Open Command Palette", ShortcutCategory::Navigation, "p", true, true, false),
        sc(ShortcutAction::ZoomIn, "Zoom In (UI Scale)", ShortcutCategory::Display, "=", true, false, false),
        sc(ShortcutAction::ZoomOut, "Zoom Out (UI Scale)", ShortcutCategory::Display, "-", true, false, false),
        sc(ShortcutAction::ResetZoom, "Reset Zoom (100%)", ShortcutCategory::Display, "0", true, false, false),
        sc(ShortcutAction::StartTour, "Start Feature Tour", ShortcutCategory::Help, "/", true, true, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_all_27_default_shortcuts_without_conflicts() {
        let mut shortcuts = default_shortcuts();
        assert_eq!(shortcuts.len(), 27);
        let reg = ShortcutRegistry { shortcuts: std::mem::take(&mut shortcuts) };
        assert!(reg.detect_conflicts().is_empty());
    }

    #[test]
    fn fuzzy_score_ranks_exact_over_prefix_over_subsequence() {
        let exact = fuzzy_score("new tab", "New Tab").unwrap();
        let prefix = fuzzy_score("new", "New Tab").unwrap();
        let subseq = fuzzy_score("nt", "New Tab").unwrap();
        assert!(exact > prefix);
        assert!(prefix > subseq);
        assert!(fuzzy_score("xyz", "New Tab").is_none());
    }
}
