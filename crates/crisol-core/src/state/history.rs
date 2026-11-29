//! Transactional undo and redo with a real tree, not a stack.
//!
//! Undo moves to the parent; editing after an undo adds a sibling branch instead of
//! discarding the abandoned one. A group coalesces typing or a drag into one node, and a
//! the History panel in `crisol::app` lets the user jump anywhere.
//!
//! ```
//! use crisol_core::state::history;
//! ```

use std::fmt;

/// A node in the undo tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
/// # Example
///
/// ```
/// use crisol_core::state::NodeId;
/// ```
pub struct NodeId(u64);

impl NodeId {
    /// The numeric id, for a journal or a label.
    pub const fn index(self) -> u64 {
        self.0
    }

    /// A node id from its numeric value, for lookups and journal replay.
    pub const fn from_index(index: u64) -> Self {
        Self(index)
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// One state snapshot in the tree.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// # Example
///
/// ```
/// use crisol_core::state::HistoryNode;
/// ```
pub struct HistoryNode<S> {
    /// Stable id.
    pub id: NodeId,
    /// Parent, `None` for the root.
    pub parent: Option<NodeId>,
    /// Children in creation order.
    pub children: Vec<NodeId>,
    /// A short label shown in the History panel.
    pub label: String,
    /// The state at this node.
    pub state: S,
    /// The coalescing group, when this node is still open.
    pub group: Option<u64>,
    /// When the node was recorded, in the application's clock.
    pub timestamp: f64,
}

/// A coalescing group: typing or a drag records one node until the group ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
/// # Example
///
/// ```
/// use crisol_core::state::GroupId;
/// ```
pub struct GroupId(u64);

impl GroupId {
    /// The numeric id.
    pub const fn index(self) -> u64 {
        self.0
    }
}

impl fmt::Display for GroupId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Why a history operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::state::HistoryError;
/// ```
pub enum HistoryError {
    /// The node id does not exist.
    #[error("unknown history node {0}")]
    UnknownNode(NodeId),
    /// The history is empty.
    #[error("the history is empty")]
    Empty,
    /// A group is already open.
    #[error("group {0} is already open")]
    GroupAlreadyOpen(GroupId),
    /// No group is open.
    #[error("no group is open")]
    NoGroup,
}

/// A tree of state snapshots with a current node.
///
/// ```
/// # use crisol_core::state::History;
/// let mut history = History::new("a".to_owned());
/// history.record("type b", "ab".to_owned());
/// history.record("type c", "abc".to_owned());
/// assert_eq!(history.state(), "abc");
/// history.undo();
/// assert_eq!(history.state(), "ab");
/// history.record("branch", "a!".to_owned());
/// assert_eq!(history.len(), 4, "the abandoned branch is still there");
/// ```
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "HistoryRepr<S>"))]
pub struct History<S> {
    nodes: Vec<HistoryNode<S>>,
    current: NodeId,
    next_id: u64,
    next_group: u64,
    active_group: Option<GroupId>,
    /// The node the last undo came from, so redo returns there even when the parent has
    /// since grown another branch (CORE-DET-05). Transient: not persisted.
    #[cfg_attr(feature = "serde", serde(skip))]
    redo_to: Option<NodeId>,
}

#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct HistoryRepr<S> {
    nodes: Vec<HistoryNode<S>>,
    current: NodeId,
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    next_group: u64,
    #[serde(default)]
    active_group: Option<GroupId>,
}

#[cfg(feature = "serde")]
impl<S> TryFrom<HistoryRepr<S>> for History<S> {
    type Error = String;

    fn try_from(repr: HistoryRepr<S>) -> Result<Self, Self::Error> {
        if repr.nodes.is_empty() {
            return Err("a history needs at least one node".to_owned());
        }
        if repr.nodes.len() > 100_000 {
            return Err("the history has too many nodes".to_owned());
        }
        let len = repr.nodes.len();
        for (index, node) in repr.nodes.iter().enumerate() {
            if node.id.0 != index as u64 {
                return Err("history node ids must be dense and in order".to_owned());
            }
            if let Some(parent) = node.parent
                && (parent.0 as usize >= len || parent.0 as usize == index)
            {
                return Err("a history parent points outside the tree".to_owned());
            }
            if node.children.iter().any(|child| child.0 as usize >= len) {
                return Err("a history child points outside the tree".to_owned());
            }
        }
        let current = repr.current.0 as usize;
        if current >= len {
            return Err("the current history node does not exist".to_owned());
        }
        // A cycle in `parent` made `path()` and the panel's depth calculation loop.
        for node in &repr.nodes {
            let mut seen = 0usize;
            let mut cursor = node.parent;
            while let Some(parent) = cursor {
                seen += 1;
                if seen > len {
                    return Err("the history parent chain contains a cycle".to_owned());
                }
                cursor = repr.nodes.get(parent.0 as usize).and_then(|node| node.parent);
            }
        }
        let next_id = repr.next_id.max(len as u64);
        let next_group = repr
            .next_group
            .max(repr.nodes.iter().filter_map(|node| node.group).max().unwrap_or(0) + 1);
        Ok(Self {
            nodes: repr.nodes,
            current: repr.current,
            next_id,
            next_group,
            active_group: repr.active_group,
            redo_to: None,
        })
    }
}

/// Most snapshots kept in one history; old branches are not silently deleted, so
/// recording stops at the cap instead of growing without bound.
const MAX_NODES: usize = 50_000;

impl<S> History<S> {
    /// A history with one root node.
    pub fn new(initial: S) -> Self {
        Self {
            nodes: vec![HistoryNode {
                id: NodeId(0),
                parent: None,
                children: Vec::new(),
                label: "Initial".to_owned(),
                state: initial,
                group: None,
                timestamp: 0.0,
            }],
            current: NodeId(0),
            next_id: 1,
            next_group: 1,
            active_group: None,
            redo_to: None,
        }
    }

    /// The current node id.
    pub fn current(&self) -> NodeId {
        self.current
    }

    /// The current state.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn state(&self) -> &S {
        &self.nodes[self.current.0 as usize].state
    }

    /// The current node.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn current_node(&self) -> &HistoryNode<S> {
        &self.nodes[self.current.0 as usize]
    }

    /// A node by id.
    pub fn node(&self, id: NodeId) -> Option<&HistoryNode<S>> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Every node, in creation order (the root first).
    pub fn nodes(&self) -> &[HistoryNode<S>] {
        &self.nodes
    }

    /// The number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether there is only the root.
    pub fn is_empty(&self) -> bool {
        self.nodes.len() <= 1
    }

    /// Whether an undo is possible.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn can_undo(&self) -> bool {
        self.nodes[self.current.0 as usize].parent.is_some()
    }

    /// Whether a redo is possible.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn can_redo(&self) -> bool {
        !self.nodes[self.current.0 as usize].children.is_empty()
    }

    /// The open coalescing group.
    pub fn group(&self) -> Option<GroupId> {
        self.active_group
    }

    /// Start coalescing. Recording while a group is open updates the current node in
    /// place instead of adding a child.
    ///
    /// # Errors
    /// When a group is already open.
    pub fn begin_group(&mut self, _label: &str) -> Result<GroupId, HistoryError> {
        if let Some(group) = self.active_group {
            return Err(HistoryError::GroupAlreadyOpen(group));
        }
        let group = GroupId(self.next_group);
        self.next_group += 1;
        self.active_group = Some(group);
        Ok(group)
    }

    /// Stop coalescing.
    ///
    /// # Errors
    /// When no group is open.
    pub fn end_group(&mut self) -> Result<(), HistoryError> {
        if self.active_group.take().is_none() {
            return Err(HistoryError::NoGroup);
        }
        Ok(())
    }

    /// The path from the root to the current node.
    pub fn path(&self) -> Vec<NodeId> {
        let mut path = Vec::new();
        let mut node = Some(self.current);
        while let Some(id) = node {
            path.push(id);
            node = self.node(id).and_then(|node| node.parent);
        }
        path.reverse();
        path
    }

    /// Undo one step and return the new state.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn undo(&mut self) -> Option<&S> {
        let parent = self.nodes[self.current.0 as usize].parent?;
        self.redo_to = Some(self.current);
        self.active_group = None;
        self.current = parent;
        Some(self.state())
    }

    /// Redo the most recently created child.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn redo(&mut self) -> Option<&S> {
        let remembered = self
            .redo_to
            .filter(|id| self.nodes[self.current.0 as usize].children.contains(id));
        let child = match remembered {
            Some(id) => id,
            None => *self.nodes[self.current.0 as usize].children.last()?,
        };
        self.redo_to = None;
        self.active_group = None;
        self.current = child;
        Some(self.state())
    }

    /// Jump to a node.
    ///
    /// # Errors
    /// When the node id does not exist.
    pub fn jump_to(&mut self, id: NodeId) -> Result<&S, HistoryError> {
        if self.node(id).is_none() {
            return Err(HistoryError::UnknownNode(id));
        }
        self.redo_to = None;
        self.active_group = None;
        self.current = id;
        Ok(self.state())
    }
}

impl<S: Clone + PartialEq> History<S> {
    /// Record `state` as a child of the current node, or update the current node when a
    /// group is open and already owns it.
    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    pub fn record(&mut self, label: impl Into<String>, state: S) -> NodeId {
        self.redo_to = None;
        let label = label.into();
        if let Some(group) = self.active_group
            && self.current != NodeId(0)
            && self.current_node().group == Some(group.index())
        {
            let node = &mut self.nodes[self.current.0 as usize];
            node.state = state;
            node.label = label;
            return node.id;
        }
        if self.state() == &state {
            return self.current;
        }
        self.record_with_group(label, state, self.active_group.map(GroupId::index), 0.0)
    }

    /// Record a node with an explicit timestamp.
    pub fn record_at(&mut self, label: impl Into<String>, state: S, timestamp: f64) -> NodeId {
        self.record_with_group(label.into(), state, self.active_group.map(GroupId::index), timestamp)
    }

    // The constructor always inserts the root and nodes are never removed, so these
    // internal ids are valid; the index is not user input.
    #[allow(clippy::indexing_slicing)]
    fn record_with_group(&mut self, label: String, state: S, group: Option<u64>, timestamp: f64) -> NodeId {
        if self.nodes.len() >= MAX_NODES {
            return self.current;
        }
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.nodes.push(HistoryNode {
            id,
            parent: Some(self.current),
            children: Vec::new(),
            label,
            state,
            group,
            timestamp,
        });
        self.nodes[self.current.0 as usize].children.push(id);
        self.current = id;
        id
    }
}

#[cfg(test)]
mod tests;
