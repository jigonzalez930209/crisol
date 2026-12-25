//! Hit testing for wires and parallel branches on the circuit canvas.

use super::*;

pub(super) fn junction_degrees(graph: &EditableGraph, junction_id: &str) -> (usize, usize) {
    let in_left = graph.connections.iter().filter(|c| c.to_node_id == junction_id).count();
    let out_right = graph
        .connections
        .iter()
        .filter(|c| c.from_node_id == junction_id)
        .count();
    (in_left, out_right)
}

pub(super) fn collect_branch_elements(graph: &EditableGraph, start_junction: &str, forward: bool) -> Vec<String> {
    let mut visited = HashSet::new();
    let mut stack = vec![start_junction.to_owned()];
    let mut elements = Vec::new();
    while let Some(nid) = stack.pop() {
        if !visited.insert(nid.clone()) {
            continue;
        }
        for conn in &graph.connections {
            let next_id = if forward && conn.from_node_id == nid {
                &conn.to_node_id
            } else if !forward && conn.to_node_id == nid {
                &conn.from_node_id
            } else {
                continue;
            };
            if let Some(node) = graph.node(next_id) {
                if let Some(name) = node.element_name() {
                    if !elements.iter().any(|e| e == &name) {
                        elements.push(name);
                    }
                } else {
                    stack.push(next_id.clone());
                }
            }
        }
    }
    elements
}

pub(super) fn hit_test_connection(
    graph: &EditableGraph,
    canvas_rect: Rect,
    viewport: ViewportState,
    style: ConnectionStyle,
    pointer: Pos2,
) -> Option<ConnectionHover> {
    if !canvas_rect.contains(pointer) {
        return None;
    }

    // 1. Check parallel junction dots and their open stub leads first so users can hover
    //    directly on a terminal junction dot (e.g. end of `-p(C1,R1)` or start of `p(C1,R1)-`).
    for node in graph.nodes() {
        let is_junction = match node.circuit() {
            None => true,
            Some(CircuitNode::Parallel { children }) => children.is_empty(),
            Some(_) => false,
        };
        if !is_junction {
            continue;
        }
        let (in_left, out_right) = junction_degrees(graph, &node.node_id);
        if in_left == out_right {
            continue;
        }
        let hub = graph.junction_hub(node);
        let hub_screen = world_to_screen(canvas_rect, viewport, hub.x, hub.y);
        let on_hub = pointer.distance(hub_screen) <= 14.0;

        let stub_mid = if in_left == 0 && out_right >= 2 {
            let stub_end = world_to_screen(canvas_rect, viewport, hub.x - 24.0, hub.y);
            if on_hub || dist_point_segment(pointer, stub_end, hub_screen) <= 10.0 {
                Some(pos2((stub_end.x + hub_screen.x) * 0.5, hub_screen.y))
            } else {
                None
            }
        } else if out_right == 0 && in_left >= 2 {
            let stub_end = world_to_screen(canvas_rect, viewport, hub.x + 24.0, hub.y);
            if on_hub || dist_point_segment(pointer, hub_screen, stub_end) <= 10.0 {
                Some(pos2((hub_screen.x + stub_end.x) * 0.5, hub_screen.y))
            } else {
                None
            }
        } else if on_hub {
            Some(hub_screen)
        } else {
            None
        };

        if let Some(badge_pos) = stub_mid {
            let forward = in_left < out_right;
            let insert_mode = if forward {
                PickerTargetMode::BeforeParallel
            } else {
                PickerTargetMode::AfterParallel
            };
            let branch_members = collect_branch_elements(graph, &node.node_id, forward);
            if !branch_members.is_empty() {
                return Some(ConnectionHover {
                    from_node_id: node.node_id.clone(),
                    to_node_id: node.node_id.clone(),
                    midpoint: badge_pos,
                    insert_target_id: None,
                    branch_members,
                    insert_mode,
                });
            }
        }
    }

    // 2. Otherwise check regular wires between nodes, picking the side with fewer connections.
    let mut degree: HashMap<&str, usize> = HashMap::new();
    for c in &graph.connections {
        *degree.entry(c.from_node_id.as_str()).or_insert(0) += 1;
        *degree.entry(c.to_node_id.as_str()).or_insert(0) += 1;
    }

    let mut best: Option<(f32, ConnectionHover)> = None;
    for conn in &graph.connections {
        let Some((from, to)) = connection_endpoints(conn, graph) else {
            continue;
        };
        let p0 = world_to_screen(canvas_rect, viewport, from.x, from.y);
        let p3 = world_to_screen(canvas_rect, viewport, to.x, to.y);
        let (dist, midpoint) = wire_distance_and_midpoint(p0, p3, style, pointer);
        if dist > 10.0 {
            continue;
        }

        let from_elem = graph.node(&conn.from_node_id).and_then(GraphNode::element_name);
        let to_elem = graph.node(&conn.to_node_id).and_then(GraphNode::element_name);
        let from_deg = degree.get(conn.from_node_id.as_str()).copied().unwrap_or(0);
        let to_deg = degree.get(conn.to_node_id.as_str()).copied().unwrap_or(0);

        let (insert_target_id, branch_members, insert_mode) = match (from_elem, to_elem) {
            (Some(fe), Some(te)) => {
                if from_deg <= to_deg {
                    (Some(fe), Vec::new(), PickerTargetMode::After)
                } else {
                    (Some(te), Vec::new(), PickerTargetMode::Before)
                }
            }
            (Some(fe), None) => (Some(fe), Vec::new(), PickerTargetMode::After),
            (None, Some(te)) => (Some(te), Vec::new(), PickerTargetMode::Before),
            (None, None) => between_groups(graph, &conn.from_node_id, &conn.to_node_id),
        };

        let hover = ConnectionHover {
            from_node_id: conn.from_node_id.clone(),
            to_node_id: conn.to_node_id.clone(),
            midpoint,
            insert_target_id,
            branch_members,
            insert_mode,
        };
        if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
            best = Some((dist, hover));
        }
    }

    best.map(|(_, h)| h)
}

/// Where an element dropped on the wire between two parallel groups goes: before the group
/// that opens at its end, or after the one that closes at its start.
fn between_groups(graph: &EditableGraph, from: &str, to: &str) -> (Option<String>, Vec<String>, PickerTargetMode) {
    let (_, opened) = junction_degrees(graph, to);
    let (closed, _) = junction_degrees(graph, from);
    let (members, mode) = if opened >= 2 {
        (
            collect_branch_elements(graph, to, true),
            PickerTargetMode::BeforeParallel,
        )
    } else if closed >= 2 {
        (
            collect_branch_elements(graph, from, false),
            PickerTargetMode::AfterParallel,
        )
    } else {
        (Vec::new(), PickerTargetMode::Append)
    };
    if members.is_empty() {
        (None, members, PickerTargetMode::Append)
    } else {
        (None, members, mode)
    }
}

pub(super) fn wire_distance_and_midpoint(p0: Pos2, p3: Pos2, style: ConnectionStyle, pt: Pos2) -> (f32, Pos2) {
    if (p3.y - p0.y).abs() < 2.0 {
        let mid = pos2((p0.x + p3.x) * 0.5, (p0.y + p3.y) * 0.5);
        return (dist_point_segment(pt, p0, p3), mid);
    }
    let mid_x = (p0.x + p3.x) * 0.5;
    let mid = pos2(mid_x, (p0.y + p3.y) * 0.5);
    match style {
        ConnectionStyle::Orthogonal => {
            let p1 = pos2(mid_x, p0.y);
            let p2 = pos2(mid_x, p3.y);
            let d = dist_point_segment(pt, p0, p1)
                .min(dist_point_segment(pt, p1, p2))
                .min(dist_point_segment(pt, p2, p3));
            (d, mid)
        }
        ConnectionStyle::Curved => {
            let c1 = pos2(mid_x, p0.y);
            let c2 = pos2(mid_x, p3.y);
            let mut min_d = f32::MAX;
            let mut prev = p0;
            let steps = 12usize;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let u = 1.0 - t;
                let cur = pos2(
                    u * u * u * p0.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * p3.x,
                    u * u * u * p0.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * p3.y,
                );
                min_d = min_d.min(dist_point_segment(pt, prev, cur));
                prev = cur;
            }
            (min_d, mid)
        }
    }
}

pub(super) fn dist_point_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}
