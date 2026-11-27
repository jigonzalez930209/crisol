//! Agent permissions and the accessibility tree.

pub mod access;
mod permissions;

pub use access::{AccessNode, accessibility_tree, find_node, series_summary, to_json};
pub use permissions::Permissions;
