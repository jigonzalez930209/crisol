//! Layouts as data: editor groups, splits, tabs, named layouts, and focus tools.
//!
//! The layout is a serializable tree. A host can save it with the workspace, switch
//! named layouts from the palette, and drive every drag with a keyboard action; the UI
//! is a view of this tree, not the source of truth.
//!
//! ```
//! use crisol_core::state::layout;
//! ```

mod node;

pub use node::{EditorGroup, EditorGroupId, LayoutNode, LayoutTab, SplitDirection};

/// A free-floating panel (a tool window, not a split).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::state::FloatingPanel;
///
/// let panel = FloatingPanel::new("inspector", [20.0, 40.0, 320.0, 200.0]);
/// assert!(panel.visible);
/// ```
pub struct FloatingPanel {
    /// Stable application id.
    pub id: String,
    /// Screen rectangle: x, y, width, height.
    pub rect: [f32; 4],
    /// Whether it is visible.
    pub visible: bool,
}

impl FloatingPanel {
    /// A visible floating panel.
    pub fn new(id: impl Into<String>, rect: [f32; 4]) -> Self {
        Self {
            id: id.into(),
            rect,
            visible: true,
        }
    }
}

use std::collections::VecDeque;

/// The whole layout.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::state::Layout;
/// ```
pub struct Layout {
    /// File format version.
    pub version: u32,
    /// The tree.
    pub root: LayoutNode,
    /// The focused group.
    pub active: EditorGroupId,
    /// A maximized group (the rest are hidden until restored).
    pub maximized: Option<EditorGroupId>,
    /// Zen mode hides the side bars, status bar, and activity bar.
    pub zen: bool,
    /// The last closed tabs, newest first.
    pub closed: VecDeque<LayoutTab>,
    /// Free-floating panels, with their screen rectangles.
    #[cfg_attr(feature = "serde", serde(default))]
    pub floating: Vec<FloatingPanel>,
    next_id: u64,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            root: LayoutNode::Group(EditorGroup::new(EditorGroupId(0))),
            active: EditorGroupId(0),
            maximized: None,
            zen: false,
            closed: VecDeque::new(),
            floating: Vec::new(),
            next_id: 1,
        }
    }
}

impl Layout {
    /// The current file version.
    pub const VERSION: u32 = 1;

    /// A layout with one empty group.
    pub fn single() -> Self {
        Self::default()
    }

    /// A layout with one group and `tabs`.
    pub fn with_tabs(tabs: Vec<LayoutTab>) -> Self {
        Self {
            root: LayoutNode::Group(EditorGroup::with_tabs(EditorGroupId(0), tabs)),
            ..Self::default()
        }
    }

    /// The group ids.
    pub fn groups(&self) -> Vec<EditorGroupId> {
        self.root.ids()
    }

    /// A group by id.
    pub fn group(&self, id: EditorGroupId) -> Option<&EditorGroup> {
        self.root.group(id)
    }

    /// A group by id, mutably.
    pub fn group_mut(&mut self, id: EditorGroupId) -> Option<&mut EditorGroup> {
        self.root.group_mut(id)
    }

    /// The focused group.
    pub fn active_group(&self) -> Option<&EditorGroup> {
        self.group(self.active)
    }

    /// Focus a group.
    pub fn focus(&mut self, id: EditorGroupId) -> bool {
        if self.group(id).is_some() {
            self.active = id;
            true
        } else {
            false
        }
    }

    /// Split `group` and return the new group id.
    ///
    /// The original group keeps the first half; the new group is empty and focused.
    pub fn split(&mut self, group: EditorGroupId, direction: SplitDirection) -> Option<EditorGroupId> {
        let old = self.root.group(group)?.clone();
        let new_id = EditorGroupId(self.next_id);
        self.next_id += 1;
        self.root = replace_group(
            std::mem::replace(&mut self.root, LayoutNode::Group(EditorGroup::new(EditorGroupId(0)))),
            group,
            LayoutNode::Split {
                direction,
                ratio: 0.5,
                first: Box::new(LayoutNode::Group(old)),
                second: Box::new(LayoutNode::Group(EditorGroup::new(new_id))),
            },
        );
        self.active = new_id;
        Some(new_id)
    }

    /// Open or raise a floating panel.
    pub fn float(&mut self, panel: FloatingPanel) {
        if let Some(existing) = self.floating.iter_mut().find(|candidate| candidate.id == panel.id) {
            existing.rect = panel.rect;
            existing.visible = true;
        } else {
            self.floating.push(panel);
        }
    }

    /// Close a floating panel by id.
    pub fn close_floating(&mut self, id: &str) -> bool {
        if let Some(index) = self.floating.iter().position(|panel| panel.id == id) {
            self.floating.remove(index);
            true
        } else {
            false
        }
    }

    /// A floating panel by id.
    pub fn floating_panel(&self, id: &str) -> Option<&FloatingPanel> {
        self.floating.iter().find(|panel| panel.id == id)
    }

    /// Close a group, promoting its sibling. The last group cannot be closed.
    pub fn close_group(&mut self, id: EditorGroupId) -> bool {
        if self.groups().len() <= 1 || self.group(id).is_none() {
            return false;
        }
        let removed = self.root.remove_group(id);
        if removed {
            if self.active == id
                && let Some(first) = self.root.first_id()
            {
                self.active = first;
            }
            if self.maximized == Some(id) {
                self.maximized = None;
            }
        }
        removed
    }

    /// Move a tab from one group to another. Returns whether it moved.
    pub fn move_tab(&mut self, from: EditorGroupId, index: usize, to: EditorGroupId, target: usize) -> bool {
        if from == to || !self.groups().contains(&to) {
            return false;
        }
        let Some(tab) = self.group_mut(from).and_then(|group| take_tab(group, index)) else {
            return false;
        };
        if let Some(group) = self.group_mut(from) {
            group.normalize();
        }
        let Some(group) = self.group_mut(to) else {
            return false;
        };
        let target = target.min(group.tabs.len());
        group.tabs.insert(target, tab);
        group.active = target;
        self.active = to;
        true
    }

    /// Close a tab and remember it for Reopen.
    pub fn close_tab(&mut self, group: EditorGroupId, index: usize) -> Option<LayoutTab> {
        let tab = self.group_mut(group).and_then(|group| take_tab(group, index))?;
        if let Some(group) = self.group_mut(group) {
            group.normalize();
        }
        self.closed.push_front(tab.clone());
        self.closed.truncate(20);
        Some(tab)
    }

    /// Reopen the newest closed tab in the focused group.
    pub fn reopen_closed(&mut self) -> Option<LayoutTab> {
        let tab = self.closed.pop_front()?;
        let Some(group) = self.group_mut(self.active) else {
            self.closed.push_front(tab);
            return None;
        };
        group.tabs.push(tab.clone());
        group.active = group.tabs.len() - 1;
        Some(tab)
    }

    /// Pin or unpin a tab.
    pub fn pin_tab(&mut self, group: EditorGroupId, index: usize, pinned: bool) -> bool {
        let Some(tab) = self.group_mut(group).and_then(|group| group.tabs.get_mut(index)) else {
            return false;
        };
        tab.pinned = pinned;
        if pinned {
            tab.preview = false;
        }
        true
    }

    /// Maximize a group, or restore with `None`.
    pub fn maximize(&mut self, group: Option<EditorGroupId>) -> bool {
        if let Some(group) = group
            && self.group(group).is_none()
        {
            return false;
        }
        self.maximized = group;
        true
    }

    /// Toggle Zen mode.
    pub fn set_zen(&mut self, zen: bool) {
        self.zen = zen;
    }

    /// Clamp active indices and the focused group after a load.
    #[allow(clippy::indexing_slicing)]
    pub fn normalize(&mut self) {
        // Duplicate ids made `group`/`replace_group` act on the first subtree twice and
        // left the rest unreachable. Reassign duplicates deterministically.
        let mut seen = std::collections::HashSet::new();
        let mut next = self.root.ids().into_iter().map(|id| id.0).max().unwrap_or(0) + 1;
        dedupe_groups(&mut self.root, &mut seen, &mut next);
        self.next_id = self.next_id.max(next);
        for id in self.groups() {
            if let Some(group) = self.group_mut(id) {
                group.normalize();
            }
        }
        if self.group(self.active).is_none()
            && let Some(first) = self.root.first_id()
        {
            self.active = first;
        }
        if let Some(maximized) = self.maximized
            && self.group(maximized).is_none()
        {
            self.maximized = None;
        }
        self.closed.truncate(20);
    }

    /// A JSON representation, for a host or a test.
    ///
    /// # Errors
    /// When serialization fails (it does not for this type).
    #[cfg(feature = "serde")]
    pub fn to_json(&self) -> Result<String, LayoutError> {
        serde_json::to_string_pretty(self).map_err(|error| LayoutError::Json(error.to_string()))
    }

    /// Parse a layout, rejecting a newer version.
    ///
    /// # Errors
    /// When the JSON is malformed or the version is newer than [`Self::VERSION`].
    #[cfg(feature = "serde")]
    pub fn from_json(json: &str) -> Result<Self, LayoutError> {
        let mut layout: Self = serde_json::from_str(json).map_err(|error| LayoutError::Json(error.to_string()))?;
        if layout.version > Self::VERSION {
            return Err(LayoutError::UnsupportedVersion(layout.version));
        }
        if layout.version < Self::VERSION {
            layout.version = Self::VERSION;
        }
        layout.normalize();
        Ok(layout)
    }
}

fn dedupe_groups(node: &mut LayoutNode, seen: &mut std::collections::HashSet<u64>, next: &mut u64) {
    match node {
        LayoutNode::Group(group) => {
            if !seen.insert(group.id.0) {
                group.id = EditorGroupId(*next);
                *next += 1;
                seen.insert(group.id.0);
            }
        }
        LayoutNode::Split { first, second, .. } => {
            dedupe_groups(first, seen, next);
            dedupe_groups(second, seen, next);
        }
    }
}

fn replace_group(node: LayoutNode, id: EditorGroupId, replacement: LayoutNode) -> LayoutNode {
    match node {
        LayoutNode::Group(group) if group.id == id => replacement,
        LayoutNode::Group(group) => LayoutNode::Group(group),
        LayoutNode::Split {
            direction,
            ratio,
            first,
            second,
        } => LayoutNode::Split {
            direction,
            ratio,
            first: Box::new(replace_group(*first, id, replacement.clone())),
            second: Box::new(replace_group(*second, id, replacement)),
        },
    }
}

/// A keyboard-drivable layout action. Every drag has one of these equivalents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::state::layout::LayoutAction;
/// ```
pub enum LayoutAction {
    /// Split the focused group horizontally.
    SplitRight,
    /// Split the focused group vertically.
    SplitDown,
    /// Focus the next group.
    FocusNext,
    /// Focus the previous group.
    FocusPrevious,
    /// Move the active tab to the next group.
    MoveTabToNextGroup,
    /// Close the focused group.
    CloseGroup,
    /// Maximize or restore the focused group.
    ToggleMaximize,
    /// Toggle Zen mode.
    ToggleZen,
    /// Reopen the last closed tab.
    ReopenClosed,
}

impl Layout {
    /// Apply a keyboard action. Returns whether the layout changed.
    #[allow(clippy::indexing_slicing)]
    pub fn apply(&mut self, action: LayoutAction) -> bool {
        match action {
            LayoutAction::SplitRight => self.split(self.active, SplitDirection::Horizontal).is_some(),
            LayoutAction::SplitDown => self.split(self.active, SplitDirection::Vertical).is_some(),
            LayoutAction::FocusNext => self.cycle_focus(1),
            LayoutAction::FocusPrevious => self.cycle_focus(-1),
            LayoutAction::MoveTabToNextGroup => self.move_active_tab_to_next(),
            LayoutAction::CloseGroup => self.close_group(self.active),
            LayoutAction::ToggleMaximize => self.maximize(if self.maximized.is_some() {
                None
            } else {
                Some(self.active)
            }),
            LayoutAction::ToggleZen => {
                self.zen = !self.zen;
                true
            }
            LayoutAction::ReopenClosed => self.reopen_closed().is_some(),
        }
    }

    fn cycle_focus(&mut self, step: isize) -> bool {
        let groups = self.groups();
        if groups.len() <= 1 {
            return false;
        }
        let Some(current) = groups.iter().position(|id| *id == self.active) else {
            return false;
        };
        let next = (current as isize + step).rem_euclid(groups.len() as isize) as usize;
        let Some(id) = groups.get(next) else {
            return false;
        };
        self.active = *id;
        true
    }

    fn move_active_tab_to_next(&mut self) -> bool {
        let groups = self.groups();
        if groups.len() <= 1 {
            return false;
        }
        let Some(current) = groups.iter().position(|id| *id == self.active) else {
            return false;
        };
        let Some(next) = groups.get((current + 1) % groups.len()).copied() else {
            return false;
        };
        let index = self.active_group().map_or(0, |group| group.active);
        if self.group(self.active).is_none_or(|group| index >= group.tabs.len()) {
            return false;
        }
        self.move_tab(self.active, index, next, 0)
    }
}

/// Why a layout could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::state::layout::LayoutError;
/// ```
pub enum LayoutError {
    /// Malformed JSON.
    #[error("invalid layout JSON: {0}")]
    Json(String),
    /// A newer file version.
    #[error("unsupported layout version {0}")]
    UnsupportedVersion(u32),
}

/// Remove one tab, keeping the same tab active when one to its left goes away.
fn take_tab(group: &mut EditorGroup, index: usize) -> Option<LayoutTab> {
    if index >= group.tabs.len() {
        return None;
    }
    if index < group.active {
        group.active -= 1;
    }
    Some(group.tabs.remove(index))
}

#[cfg(test)]
mod tests;
