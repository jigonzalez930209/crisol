//! Places a circuit on the canvas (`buildLayout`).
//!
//! Only leaves and parallel junctions become nodes. A series lays its children out left
//! to right and wires each child's right port to the next child's left port. A parallel
//! group gets a junction on each side, stacks its branches, centres each one
//! horizontally, and wires every branch to both junctions.

use std::collections::HashMap;

use crate::domain::{Bounds, CircuitNode, Connection, EditableGraph, GraphNode, NodeContent, Port, PortSide};

/// Spacing and sizes, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutOptions {
    /// Gap between series children.
    pub horizontal_spacing: f64,
    /// Gap between parallel branches.
    pub vertical_spacing: f64,
    /// Element width.
    pub element_width: f64,
    /// Element height.
    pub element_height: f64,
    /// Kept for compatibility; the layout does not read it.
    pub parallel_width: f64,
    /// Offset of the circuit's top-left corner.
    pub padding: f64,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        LayoutOptions {
            horizontal_spacing: 60.0,
            vertical_spacing: 40.0,
            element_width: 80.0,
            element_height: 40.0,
            parallel_width: 120.0,
            padding: 40.0,
        }
    }
}

/// Width of a parallel junction.
const JUNCTION_SIZE: f64 = 10.0;

struct Placed {
    width: f64,
    height: f64,
    left_ports: Vec<String>,
    right_ports: Vec<String>,
}

impl Placed {
    fn empty() -> Self {
        Placed {
            width: 0.0,
            height: 0.0,
            left_ports: Vec::new(),
            right_ports: Vec::new(),
        }
    }
}

struct Builder {
    opts: LayoutOptions,
    graph: EditableGraph,
    port_owner: HashMap<String, String>,
    node_counter: usize,
    conn_counter: usize,
}

fn make_ports(node_id: &str, x: f64, y: f64, w: f64, h: f64) -> Vec<Port> {
    vec![
        Port {
            id: format!("{node_id}-L"),
            side: PortSide::Left,
            x,
            y: y + h / 2.0,
        },
        Port {
            id: format!("{node_id}-R"),
            side: PortSide::Right,
            x: x + w,
            y: y + h / 2.0,
        },
    ]
}

fn port_id(ports: &[Port], i: usize) -> String {
    ports.get(i).map(|p| p.id.clone()).unwrap_or_default()
}

impl Builder {
    fn next_node_id(&mut self) -> String {
        self.node_counter += 1;
        format!("node-{}", self.node_counter)
    }

    fn insert(&mut self, node: GraphNode) {
        for port in &node.ports {
            self.port_owner.insert(port.id.clone(), node.node_id.clone());
        }
        self.graph.insert(node);
    }

    fn connect(&mut self, from_node: String, from_port: String, to_node: String, to_port: String) {
        self.conn_counter += 1;
        self.graph.connections.push(Connection {
            id: format!("conn-{}", self.conn_counter),
            from_node_id: from_node,
            from_port_id: from_port,
            to_node_id: to_node,
            to_port_id: to_port,
        });
    }

    fn owner(&self, port: &str) -> Option<String> {
        self.port_owner.get(port).cloned()
    }

    fn layout(&mut self, circuit: &CircuitNode, x: f64, y: f64) -> Placed {
        match circuit {
            CircuitNode::Element(_) => self.layout_element(circuit, x, y),
            CircuitNode::Series { children } => self.layout_series(children, x, y),
            CircuitNode::Parallel { children } => self.layout_parallel(children, x, y),
        }
    }

    fn layout_element(&mut self, circuit: &CircuitNode, x: f64, y: f64) -> Placed {
        let node_id = self.next_node_id();
        let (w, h) = (self.opts.element_width, self.opts.element_height);
        let ports = make_ports(&node_id, x, y, w, h);
        let placed = Placed {
            width: w,
            height: h,
            left_ports: vec![port_id(&ports, 0)],
            right_ports: vec![port_id(&ports, 1)],
        };
        self.insert(GraphNode {
            node_id,
            content: NodeContent::Circuit(circuit.clone()),
            visual_x: x,
            visual_y: y,
            width: w,
            height: h,
            ports,
        });
        placed
    }

    fn layout_series(&mut self, children: &[CircuitNode], x: f64, y: f64) -> Placed {
        match children {
            [] => return Placed::empty(),
            [only] => return self.layout(only, x, y),
            _ => {}
        }
        let mut results = Vec::with_capacity(children.len());
        let mut current_x = x;
        let mut max_height: f64 = 0.0;
        for child in children {
            let result = self.layout(child, current_x, y);
            current_x += result.width + self.opts.horizontal_spacing;
            max_height = max_height.max(result.height);
            results.push(result);
        }
        let total_width = current_x - x - self.opts.horizontal_spacing;
        for pair in results.windows(2) {
            let [left, right] = pair else { continue };
            for right_port in &left.right_ports {
                for left_port in &right.left_ports {
                    if let (Some(from), Some(to)) = (self.owner(right_port), self.owner(left_port)) {
                        self.connect(from, right_port.clone(), to, left_port.clone());
                    }
                }
            }
        }
        let mut results = results.into_iter();
        let first = results.next().map(|r| r.left_ports).unwrap_or_default();
        let last = results.next_back().map(|r| r.right_ports).unwrap_or_default();
        Placed {
            width: total_width,
            height: max_height,
            left_ports: first,
            right_ports: last,
        }
    }

    fn layout_parallel(&mut self, children: &[CircuitNode], x: f64, y: f64) -> Placed {
        match children {
            [] => return Placed::empty(),
            [only] => return self.layout(only, x, y),
            _ => {}
        }
        let junction_left = self.next_node_id();
        let junction_right = self.next_node_id();

        let measurements: Vec<(f64, f64)> = children.iter().map(|c| self.measure(c)).collect();
        let max_child_width = measurements.iter().fold(0.0_f64, |m, &(w, _)| m.max(w));
        let mut total_child_height: f64 = measurements.iter().map(|&(_, h)| h).sum();
        total_child_height += (children.len() as f64 - 1.0) * self.opts.vertical_spacing;

        let half = self.opts.horizontal_spacing / 2.0;
        let inner_start_x = x + JUNCTION_SIZE + half;
        let total_width = JUNCTION_SIZE + half + max_child_width + half + JUNCTION_SIZE;

        let left_ports = make_ports(&junction_left, x, y, JUNCTION_SIZE, total_child_height);
        let right_x = x + total_width - JUNCTION_SIZE;
        let right_ports = make_ports(&junction_right, right_x, y, JUNCTION_SIZE, total_child_height);
        let left_in = port_id(&left_ports, 0);
        let right_out = port_id(&right_ports, 1);
        self.insert(GraphNode {
            node_id: junction_left.clone(),
            content: NodeContent::Junction,
            visual_x: x,
            visual_y: y,
            width: JUNCTION_SIZE,
            height: total_child_height,
            ports: left_ports,
        });
        self.insert(GraphNode {
            node_id: junction_right.clone(),
            content: NodeContent::Junction,
            visual_x: right_x,
            visual_y: y,
            width: JUNCTION_SIZE,
            height: total_child_height,
            ports: right_ports,
        });

        let mut current_y = y;
        for (child, &(width, _)) in children.iter().zip(&measurements) {
            let child_x = inner_start_x + (max_child_width - width) / 2.0;
            let result = self.layout(child, child_x, current_y);
            for port in &result.left_ports {
                if let Some(target) = self.owner(port) {
                    self.connect(junction_left.clone(), left_in.clone(), target, port.clone());
                }
            }
            for port in &result.right_ports {
                if let Some(target) = self.owner(port) {
                    self.connect(target, port.clone(), junction_right.clone(), right_out.clone());
                }
            }
            current_y += result.height + self.opts.vertical_spacing;
        }

        Placed {
            width: total_width,
            height: total_child_height,
            left_ports: vec![left_in],
            right_ports: vec![right_out],
        }
    }

    fn measure(&self, circuit: &CircuitNode) -> (f64, f64) {
        match circuit {
            CircuitNode::Element(_) => (self.opts.element_width, self.opts.element_height),
            CircuitNode::Series { children } => {
                if children.is_empty() {
                    return (0.0, 0.0);
                }
                let mut width = 0.0;
                let mut height: f64 = 0.0;
                for child in children {
                    let (w, h) = self.measure(child);
                    width += w;
                    height = height.max(h);
                }
                width += (children.len() as f64 - 1.0) * self.opts.horizontal_spacing;
                (width, height)
            }
            CircuitNode::Parallel { children } => {
                if children.is_empty() {
                    return (0.0, 0.0);
                }
                let mut width: f64 = 0.0;
                let mut height = 0.0;
                for child in children {
                    let (w, h) = self.measure(child);
                    width = width.max(w);
                    height += h;
                }
                height += (children.len() as f64 - 1.0) * self.opts.vertical_spacing;
                let half = self.opts.horizontal_spacing / 2.0;
                (JUNCTION_SIZE + half + width + half + JUNCTION_SIZE, height)
            }
        }
    }
}

/// Lays out a circuit with the default options.
pub fn build_layout(circuit: &CircuitNode) -> EditableGraph {
    build_layout_with(circuit, LayoutOptions::default())
}

/// Lays out a circuit, starting at `(padding, padding)`.
pub fn build_layout_with(circuit: &CircuitNode, options: LayoutOptions) -> EditableGraph {
    let mut builder = Builder {
        opts: options,
        graph: EditableGraph::new(),
        port_owner: HashMap::new(),
        node_counter: 0,
        conn_counter: 0,
    };
    builder.layout(circuit, options.padding, options.padding);
    let mut graph = builder.graph;
    graph.root_node_id = graph.nodes().first().map(|n| n.node_id.clone());
    graph
}

/// The bounding box of all nodes with a 20-unit margin (`computeBounds`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutBounds {
    /// Width plus 40.
    pub width: f64,
    /// Height plus 40.
    pub height: f64,
    /// Left minus 20.
    pub min_x: f64,
    /// Top minus 20.
    pub min_y: f64,
}

/// Bounds of every node, padded by 20 on each side; all zero for an empty graph.
pub fn compute_bounds(graph: &EditableGraph) -> LayoutBounds {
    let Some(extent) = extent(graph.nodes().iter().map(GraphNode::bounds)) else {
        return LayoutBounds {
            width: 0.0,
            height: 0.0,
            min_x: 0.0,
            min_y: 0.0,
        };
    };
    LayoutBounds {
        width: extent.width + 40.0,
        height: extent.height + 40.0,
        min_x: extent.x - 20.0,
        min_y: extent.y - 20.0,
    }
}

/// The smallest rectangle containing every rectangle, or `None` for none.
pub(crate) fn extent(rects: impl Iterator<Item = Bounds>) -> Option<Bounds> {
    let mut found = false;
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for r in rects {
        found = true;
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_x = max_x.max(r.x + r.width);
        max_y = max_y.max(r.y + r.height);
    }
    found.then_some(Bounds {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}
