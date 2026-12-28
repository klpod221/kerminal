// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    /// Side-by-side split (left / right).
    Horizontal,
    /// Stacked split (top / bottom).
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropEdge {
    Top,
    Bottom,
    Left,
    Right,
    Center,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabStatus {
    Connecting,
    Connected,
    Disconnected(Option<String>),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: String,
    pub title: String,
    pub color: Option<String>,
    pub profile_id: Option<String>,
    pub ssh_profile_id: Option<String>,
    pub ssh_config_host: Option<String>,
    pub backend_terminal_id: Option<String>,
    pub status: TabStatus,
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Panel {
    pub id: String,
    pub active_tab_id: Option<String>,
    pub tabs: Vec<Tab>,
}

impl Panel {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            active_tab_id: None,
            tabs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PanelLayout {
    Panel(Panel),
    Split {
        id: String,
        direction: SplitDirection,
        sizes: Vec<f32>,
        children: Vec<PanelLayout>,
    },
}

impl PanelLayout {
    pub fn find_panel(&self, id: &str) -> Option<&Panel> {
        match self {
            Self::Panel(panel) => (panel.id == id).then_some(panel),
            Self::Split { children, .. } => children.iter().find_map(|c| c.find_panel(id)),
        }
    }

    pub fn find_panel_mut(&mut self, id: &str) -> Option<&mut Panel> {
        match self {
            Self::Panel(panel) => (panel.id == id).then_some(panel),
            Self::Split { children, .. } => {
                children.iter_mut().find_map(|c| c.find_panel_mut(id))
            }
        }
    }

    pub fn collect_all_panels(&self) -> Vec<&Panel> {
        let mut out = Vec::new();
        self.collect_panels_inner(&mut out);
        out
    }

    fn collect_panels_inner<'a>(&'a self, out: &mut Vec<&'a Panel>) {
        match self {
            Self::Panel(panel) => out.push(panel),
            Self::Split { children, .. } => {
                for child in children {
                    child.collect_panels_inner(out);
                }
            }
        }
    }

    pub fn panel_count(&self) -> usize {
        match self {
            Self::Panel(_) => 1,
            Self::Split { children, .. } => children.iter().map(Self::panel_count).sum(),
        }
    }

    pub fn first_panel_id(&self) -> Option<String> {
        match self {
            Self::Panel(panel) => Some(panel.id.clone()),
            Self::Split { children, .. } => children.iter().find_map(Self::first_panel_id),
        }
    }

    pub fn find_panel_by_tab(&self, tab_id: &str) -> Option<String> {
        match self {
            Self::Panel(panel) => panel
                .tabs
                .iter()
                .any(|t| t.id == tab_id)
                .then(|| panel.id.clone()),
            Self::Split { children, .. } => {
                children.iter().find_map(|c| c.find_panel_by_tab(tab_id))
            }
        }
    }

    pub fn split_panel(
        &mut self,
        target_panel_id: &str,
        direction: SplitDirection,
        new_panel: Panel,
        split_id: String,
        insert_before: bool,
    ) -> bool {
        match self {
            Self::Panel(panel) if panel.id == target_panel_id => {
                let existing = Self::Panel(panel.clone());
                let added = Self::Panel(new_panel);
                let children = if insert_before {
                    vec![added, existing]
                } else {
                    vec![existing, added]
                };
                *self = Self::Split {
                    id: split_id,
                    direction,
                    sizes: vec![0.5, 0.5],
                    children,
                };
                true
            }
            Self::Panel(_) => false,
            Self::Split {
                direction: split_dir,
                sizes,
                children,
                ..
            } => {
                if *split_dir == direction {
                    if let Some(pos) = children
                        .iter()
                        .position(|c| matches!(c, Self::Panel(p) if p.id == target_panel_id))
                    {
                        let insert_idx = if insert_before { pos } else { pos + 1 };
                        children.insert(insert_idx, Self::Panel(new_panel));
                        let len = children.len() as f32;
                        *sizes = vec![1.0 / len; children.len()];
                        return true;
                    }
                }

                for child in children.iter_mut() {
                    if child.split_panel(
                        target_panel_id,
                        direction,
                        new_panel.clone(),
                        split_id.clone(),
                        insert_before,
                    ) {
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn remove_panel(self, panel_id: &str) -> Option<Self> {
        match self {
            Self::Panel(panel) => {
                if panel.id == panel_id {
                    None
                } else {
                    Some(Self::Panel(panel))
                }
            }
            Self::Split {
                id,
                direction,
                sizes,
                children,
            } => {
                let mut next_children = Vec::with_capacity(children.len());
                let mut next_sizes = Vec::with_capacity(sizes.len());

                for (idx, child) in children.into_iter().enumerate() {
                    if let Some(kept) = child.remove_panel(panel_id) {
                        next_children.push(kept);
                        next_sizes.push(sizes.get(idx).copied().unwrap_or(1.0));
                    }
                }

                if next_children.is_empty() {
                    None
                } else if next_children.len() == 1 {
                    next_children.into_iter().next()
                } else {
                    normalize_sizes(&mut next_sizes);
                    Some(Self::Split {
                        id,
                        direction,
                        sizes: next_sizes,
                        children: next_children,
                    })
                }
            }
        }
    }

    pub fn resize_split(&mut self, split_id: &str, divider_idx: usize, delta_ratio: f32) -> bool {
        match self {
            Self::Panel(_) => false,
            Self::Split {
                id,
                sizes,
                children,
                ..
            } => {
                if id == split_id && divider_idx + 1 < sizes.len() {
                    let pair_sum = sizes[divider_idx] + sizes[divider_idx + 1];
                    let min_size = 0.10_f32.min(pair_sum * 0.5);
                    let max_size = (pair_sum - min_size).min(0.90);
                    let next_first = (sizes[divider_idx] + delta_ratio).clamp(min_size, max_size);
                    let next_second = (pair_sum - next_first).clamp(min_size, max_size);
                    sizes[divider_idx] = next_first;
                    sizes[divider_idx + 1] = next_second;
                    normalize_sizes(sizes);
                    return true;
                }
                for child in children.iter_mut() {
                    if child.resize_split(split_id, divider_idx, delta_ratio) {
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn reset_split_ratios(&mut self, split_id: &str) -> bool {
        match self {
            Self::Panel(_) => false,
            Self::Split {
                id,
                sizes,
                children,
                ..
            } => {
                if id == split_id && !sizes.is_empty() {
                    let equal = 1.0_f32 / (sizes.len() as f32);
                    for s in sizes.iter_mut() {
                        *s = equal;
                    }
                    normalize_sizes(sizes);
                    return true;
                }
                for child in children.iter_mut() {
                    if child.reset_split_ratios(split_id) {
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn reorder_tab(&mut self, panel_id: &str, from_idx: usize, to_idx: usize) -> bool {
        let Some(panel) = self.find_panel_mut(panel_id) else {
            return false;
        };
        if from_idx >= panel.tabs.len() || to_idx >= panel.tabs.len() || from_idx == to_idx {
            return false;
        }
        let tab = panel.tabs.remove(from_idx);
        panel.tabs.insert(to_idx, tab);
        true
    }

    pub fn move_tab(
        &mut self,
        from_panel_id: &str,
        tab_id: &str,
        to_panel_id: &str,
        target_idx: Option<usize>,
    ) -> bool {
        if from_panel_id == to_panel_id {
            let Some(panel) = self.find_panel(from_panel_id) else {
                return false;
            };
            let Some(from_idx) = panel.tabs.iter().position(|t| t.id == tab_id) else {
                return false;
            };
            let to_idx = target_idx
                .unwrap_or_else(|| panel.tabs.len().saturating_sub(1))
                .min(panel.tabs.len().saturating_sub(1));
            return self.reorder_tab(from_panel_id, from_idx, to_idx);
        }

        if self.find_panel(to_panel_id).is_none() {
            return false;
        }

        let moved_tab = {
            let Some(src) = self.find_panel_mut(from_panel_id) else {
                return false;
            };
            let Some(idx) = src.tabs.iter().position(|t| t.id == tab_id) else {
                return false;
            };
            let tab = src.tabs.remove(idx);
            if src.active_tab_id.as_deref() == Some(tab_id) {
                src.active_tab_id = src
                    .tabs
                    .get(idx)
                    .or_else(|| idx.checked_sub(1).and_then(|i| src.tabs.get(i)))
                    .map(|t| t.id.clone());
            }
            tab
        };

        let Some(dst) = self.find_panel_mut(to_panel_id) else {
            return false;
        };
        let insert_idx = target_idx.unwrap_or(dst.tabs.len()).min(dst.tabs.len());
        dst.active_tab_id = Some(moved_tab.id.clone());
        dst.tabs.insert(insert_idx, moved_tab);
        true
    }

    pub fn adjacent_panel_id(&self, current_panel_id: &str, forward: bool) -> Option<String> {
        let panels = self.collect_all_panels();
        if panels.is_empty() {
            return None;
        }
        let idx = panels
            .iter()
            .position(|p| p.id == current_panel_id)
            .unwrap_or(0);
        let next = if forward {
            (idx + 1) % panels.len()
        } else {
            (idx + panels.len() - 1) % panels.len()
        };
        Some(panels[next].id.clone())
    }
}

fn normalize_sizes(sizes: &mut [f32]) {
    let sum: f32 = sizes.iter().sum();
    if sum > 0.0 {
        for s in sizes.iter_mut() {
            *s /= sum;
        }
    } else if !sizes.is_empty() {
        let equal = 1.0 / sizes.len() as f32;
        for s in sizes.iter_mut() {
            *s = equal;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BroadcastScope {
    Selected,
    Workspace,
    Panel,
}

#[derive(Debug, Clone)]
pub struct BroadcastState {
    pub is_enabled: bool,
    pub scope: BroadcastScope,
    pub selected_tab_ids: HashSet<String>,
}

impl Default for BroadcastState {
    fn default() -> Self {
        Self {
            is_enabled: false,
            scope: BroadcastScope::Selected,
            selected_tab_ids: HashSet::new(),
        }
    }
}

impl BroadcastState {
    pub fn is_tab_broadcasting(
        &self,
        panel: &Panel,
        active_panel_id: Option<&str>,
        tab_id: &str,
    ) -> bool {
        if !self.is_enabled {
            return false;
        }
        match self.scope {
            BroadcastScope::Selected => self.selected_tab_ids.contains(tab_id),
            BroadcastScope::Workspace => panel.active_tab_id.as_deref() == Some(tab_id),
            BroadcastScope::Panel => active_panel_id == Some(panel.id.as_str()),
        }
    }

    pub fn resolve_target_terminal_ids(
        &self,
        layout: &PanelLayout,
        active_panel_id: &str,
        active_terminal_id: &str,
    ) -> Vec<String> {
        if !self.is_enabled {
            return vec![active_terminal_id.to_string()];
        }

        let mut seen = HashSet::new();
        let mut out = Vec::new();

        match self.scope {
            BroadcastScope::Selected => {
                let mut active_tab_id = None;
                for panel in layout.collect_all_panels() {
                    if let Some(tab) = panel
                        .tabs
                        .iter()
                        .find(|t| t.backend_terminal_id.as_deref() == Some(active_terminal_id))
                    {
                        active_tab_id = Some(tab.id.as_str());
                        break;
                    }
                }
                let in_selection = active_tab_id
                    .is_some_and(|tid| self.selected_tab_ids.contains(tid));
                if !in_selection {
                    return vec![active_terminal_id.to_string()];
                }
                for panel in layout.collect_all_panels() {
                    for tab in &panel.tabs {
                        if self.selected_tab_ids.contains(&tab.id) {
                            if let Some(tid) = &tab.backend_terminal_id {
                                if seen.insert(tid.clone()) {
                                    out.push(tid.clone());
                                }
                            }
                        }
                    }
                }
            }
            BroadcastScope::Panel => {
                if let Some(panel) = layout.find_panel(active_panel_id) {
                    for tab in &panel.tabs {
                        if let Some(tid) = &tab.backend_terminal_id {
                            if seen.insert(tid.clone()) {
                                out.push(tid.clone());
                            }
                        }
                    }
                }
            }
            BroadcastScope::Workspace => {
                for panel in layout.collect_all_panels() {
                    if let Some(active_id) = &panel.active_tab_id {
                        if let Some(tab) = panel.tabs.iter().find(|t| &t.id == active_id) {
                            if let Some(tid) = &tab.backend_terminal_id {
                                if seen.insert(tid.clone()) {
                                    out.push(tid.clone());
                                }
                            }
                        }
                    }
                }
            }
        }

        if out.is_empty() {
            out.push(active_terminal_id.to_string());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tab(id: &str, backend_id: &str) -> Tab {
        Tab {
            id: id.to_string(),
            title: format!("Tab {id}"),
            color: None,
            profile_id: None,
            ssh_profile_id: None,
            ssh_config_host: None,
            backend_terminal_id: Some(backend_id.to_string()),
            status: TabStatus::Connected,
            latency_ms: None,
        }
    }

    fn sample_panel(id: &str, tabs: Vec<Tab>) -> Panel {
        let active = tabs.first().map(|t| t.id.clone());
        Panel {
            id: id.to_string(),
            active_tab_id: active,
            tabs,
        }
    }

    #[test]
    fn split_resize_and_auto_collapse() {
        let mut layout = PanelLayout::Panel(sample_panel("p1", vec![sample_tab("t1", "b1")]));

        assert!(layout.split_panel(
            "p1",
            SplitDirection::Horizontal,
            sample_panel("p2", vec![sample_tab("t2", "b2")]),
            "s1".to_string(),
            false,
        ));
        assert_eq!(layout.panel_count(), 2);

        // Same-direction split extends existing split container
        assert!(layout.split_panel(
            "p2",
            SplitDirection::Horizontal,
            sample_panel("p3", vec![sample_tab("t3", "b3")]),
            "s2".to_string(),
            false,
        ));
        assert_eq!(layout.panel_count(), 3);

        // Resize clamps between 10% and 90%
        assert!(layout.resize_split("s1", 0, 5.0));
        if let PanelLayout::Split { sizes, .. } = &layout {
            assert!(sizes[0] <= 0.90 && sizes[1] >= 0.05);
        } else {
            panic!("expected split");
        }

        // Removing p2 and p3 collapses back to single panel p1
        let layout = layout.remove_panel("p2").unwrap();
        let layout = layout.remove_panel("p3").unwrap();
        assert!(matches!(layout, PanelLayout::Panel(ref p) if p.id == "p1"));
        assert!(layout.remove_panel("p1").is_none());
    }

    #[test]
    fn move_and_reorder_tabs_across_panels() {
        let mut layout = PanelLayout::Panel(sample_panel(
            "p1",
            vec![sample_tab("t1", "b1"), sample_tab("t2", "b2")],
        ));
        layout.split_panel(
            "p1",
            SplitDirection::Vertical,
            sample_panel("p2", vec![sample_tab("t3", "b3")]),
            "s1".to_string(),
            false,
        );

        assert!(layout.reorder_tab("p1", 0, 1));
        assert_eq!(layout.find_panel("p1").unwrap().tabs[0].id, "t2");

        assert!(layout.move_tab("p1", "t2", "p2", Some(0)));
        assert_eq!(layout.find_panel("p1").unwrap().tabs.len(), 1);
        let p2 = layout.find_panel("p2").unwrap();
        assert_eq!(p2.tabs.len(), 2);
        assert_eq!(p2.tabs[0].id, "t2");
        assert_eq!(p2.active_tab_id.as_deref(), Some("t2"));
    }

    #[test]
    fn broadcast_resolves_workspace_and_panel_targets() {
        let mut layout = PanelLayout::Panel(sample_panel(
            "p1",
            vec![sample_tab("t1", "b1"), sample_tab("t2", "b2")],
        ));
        layout.split_panel(
            "p1",
            SplitDirection::Horizontal,
            sample_panel("p2", vec![sample_tab("t3", "b3")]),
            "s1".to_string(),
            false,
        );

        let mut broadcast = BroadcastState::default();
        assert_eq!(
            broadcast.resolve_target_terminal_ids(&layout, "p1", "b1"),
            vec!["b1"]
        );

        broadcast.is_enabled = true;
        broadcast.scope = BroadcastScope::Workspace;
        assert_eq!(
            broadcast.resolve_target_terminal_ids(&layout, "p1", "b1"),
            vec!["b1", "b3"]
        );

        broadcast.scope = BroadcastScope::Panel;
        assert_eq!(
            broadcast.resolve_target_terminal_ids(&layout, "p1", "b1"),
            vec!["b1", "b2"]
        );

        broadcast.scope = BroadcastScope::Selected;
        broadcast.selected_tab_ids.insert("t1".to_string());
        broadcast.selected_tab_ids.insert("t3".to_string());
        assert_eq!(
            broadcast.resolve_target_terminal_ids(&layout, "p1", "b1"),
            vec!["b1", "b3"]
        );
        // Typing from a tab outside selected_tab_ids only sends to itself
        assert_eq!(
            broadcast.resolve_target_terminal_ids(&layout, "p1", "b2"),
            vec!["b2"]
        );
    }

    #[test]
    fn adjacent_panel_cycles_cleanly() {
        let mut layout = PanelLayout::Panel(sample_panel("p1", vec![]));
        layout.split_panel(
            "p1",
            SplitDirection::Horizontal,
            sample_panel("p2", vec![]),
            "s1".to_string(),
            false,
        );
        assert_eq!(layout.adjacent_panel_id("p1", true).as_deref(), Some("p2"));
        assert_eq!(layout.adjacent_panel_id("p2", true).as_deref(), Some("p1"));
        assert_eq!(layout.adjacent_panel_id("p1", false).as_deref(), Some("p2"));
    }

    #[test]
    fn move_tab_missing_target_preserves_tab() {
        let mut layout = PanelLayout::Panel(sample_panel(
            "p1",
            vec![sample_tab("t1", "b1"), sample_tab("t2", "b2")],
        ));
        assert!(!layout.move_tab("p1", "t1", "nonexistent", None));
        let p1 = layout.find_panel("p1").unwrap();
        assert_eq!(p1.tabs.len(), 2);
        assert_eq!(p1.tabs[0].id, "t1");
    }
}
