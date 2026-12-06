//! The laid-out graph: placed nodes, ports, and wires.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::circuit::CircuitNode;

/// Which side of a node a port sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortSide {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
    /// Top edge.
    Top,
    /// Bottom edge.
    Bottom,
}

/// A connection point in world coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Port {
    /// Unique id such as `node-3-L`.
    pub id: String,
    /// Side of the node.
    pub side: PortSide,
    /// World x.
    pub x: f64,
    /// World y.
    pub y: f64,
}

/// What a placed node draws.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeContent {
    /// A circuit node: an element leaf, or a group in the editor's own graph.
    Circuit(CircuitNode),
    /// A parallel junction (the split or merge point of a parallel group).
    Junction,
}

/// A placed node.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphNode {
    /// Unique id such as `node-3`.
    pub node_id: String,
    /// What the node draws.
    pub content: NodeContent,
    /// World x of the top-left corner.
    pub visual_x: f64,
    /// World y of the top-left corner.
    pub visual_y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    /// Ports in creation order (left, then right).
    pub ports: Vec<Port>,
}

impl GraphNode {
    /// Whether the node is a parallel junction.
    pub fn is_junction(&self) -> bool {
        matches!(self.content, NodeContent::Junction)
    }

    /// The circuit node, unless this is a junction.
    pub fn circuit(&self) -> Option<&CircuitNode> {
        match &self.content {
            NodeContent::Circuit(node) => Some(node),
            NodeContent::Junction => None,
        }
    }

    /// The element name (`R0`) for an element node.
    pub fn element_name(&self) -> Option<String> {
        self.circuit()
            .and_then(CircuitNode::as_element)
            .map(|element| element.name())
    }

    /// The node's rectangle.
    pub fn bounds(&self) -> Bounds {
        Bounds {
            x: self.visual_x,
            y: self.visual_y,
            width: self.width,
            height: self.height,
        }
    }

    /// The port with this id.
    pub fn port(&self, id: &str) -> Option<&Port> {
        self.ports.iter().find(|port| port.id == id)
    }
}

/// A wire between two ports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    /// Unique id such as `conn-4`.
    pub id: String,
    /// Source node.
    pub from_node_id: String,
    /// Source port.
    pub from_port_id: String,
    /// Target node.
    pub to_node_id: String,
    /// Target port.
    pub to_port_id: String,
}

/// An axis-aligned rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// A point in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
}

/// Placed nodes in insertion order, plus wires.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditableGraph {
    nodes: Vec<GraphNode>,
    index: HashMap<String, usize>,
    /// Wires in creation order.
    pub connections: Vec<Connection>,
    /// The first inserted node.
    pub root_node_id: Option<String>,
}

impl EditableGraph {
    /// An empty graph.
    pub fn new() -> Self {
        EditableGraph::default()
    }

    /// Inserts a node, replacing one with the same id in place.
    pub fn insert(&mut self, node: GraphNode) {
        if let Some(slot) = self.index.get(&node.node_id).and_then(|&i| self.nodes.get_mut(i)) {
            *slot = node;
            return;
        }
        self.index.insert(node.node_id.clone(), self.nodes.len());
        self.nodes.push(node);
    }

    /// Nodes in insertion order.
    pub fn nodes(&self) -> &[GraphNode] {
        &self.nodes
    }

    /// The node with this id.
    pub fn node(&self, id: &str) -> Option<&GraphNode> {
        self.index.get(id).and_then(|&i| self.nodes.get(i))
    }

    /// Number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the graph has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The hub where a junction's wires meet: its most used port, or its centre when no
    /// wire touches it (`getJunctionHub`).
    pub fn junction_hub(&self, node: &GraphNode) -> Point {
        let mut usage: HashMap<&str, usize> = HashMap::new();
        for conn in &self.connections {
            if conn.from_node_id == node.node_id {
                *usage.entry(conn.from_port_id.as_str()).or_default() += 1;
            }
            if conn.to_node_id == node.node_id {
                *usage.entry(conn.to_port_id.as_str()).or_default() += 1;
            }
        }
        let mut hub = node.ports.first();
        let mut max_use: i64 = -1;
        for port in &node.ports {
            let count = i64::try_from(usage.get(port.id.as_str()).copied().unwrap_or(0)).unwrap_or(i64::MAX);
            if count > max_use {
                max_use = count;
                hub = Some(port);
            }
        }
        match hub {
            Some(port) if max_use > 0 => Point { x: port.x, y: port.y },
            _ => Point {
                x: node.visual_x + node.width / 2.0,
                y: node.visual_y + node.height / 2.0,
            },
        }
    }
}
