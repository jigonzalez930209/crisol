//! Circuit canvas renderer using [`egui::Painter`].

use std::collections::{HashMap, HashSet};

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2,
    epaint::CubicBezierShape, pos2, vec2,
};

use super::palette::UiPalette;
use super::plugins::PickerTargetMode;
use super::symbols::{paint_element_symbol, paint_junction_dot, paint_parallel_symbol, paint_series_symbol};
use crate::domain::{CircuitNode, EditableGraph, ElementKind, GraphNode, ViewportState};
use crate::editor::{CircuitEditor, RelativePosition};
use crate::layout::build_layout;
use crate::render::{
    ConnectionStyle, InfiniteGridOptions, InteractionOverlay, OverlayKind, SYMBOL_STROKE_WIDTH, SymbolColorMode,
    ThemeMode, collect_invalid_element_ids, connection_endpoints, format_param_label, visible_world,
};

/// Hovered wire or junction with midpoint `+` insert target (biased toward fewer connections).
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectionHover {
    /// Source node ID of the wire (or junction node ID).
    pub from_node_id: String,
    /// Target node ID of the wire (or junction node ID).
    pub to_node_id: String,
    /// Screen-space position where the `+` badge is drawn.
    pub midpoint: Pos2,
    /// Element ID to insert relative to (or `None` for parallel/append).
    pub insert_target_id: Option<String>,
    /// Element IDs belonging to the parallel group (for `BeforeParallel` / `AfterParallel`).
    pub branch_members: Vec<String>,
    /// Insertion mode (`After`, `Before`, `AfterParallel`, `BeforeParallel`, or `Append`).
    pub insert_mode: PickerTargetMode,
}

/// Active element drag-and-drop preview rendered on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementDragPreview {
    /// Element ID being dragged.
    pub source_id: String,
    /// Kind of the dragged element.
    pub source_kind: ElementKind,
    /// Current pointer position in screen coordinates.
    pub pointer_pos: Pos2,
    /// Resolved drop target element ID and insertion position.
    pub drop_target: Option<(String, RelativePosition)>,
}

/// Rendering options for [`paint_circuit_canvas`].
#[derive(Clone, Debug, PartialEq)]
pub struct CanvasRenderOptions {
    /// Light or dark theme.
    pub theme_mode: ThemeMode,
    /// Per-kind colour mode or monochrome stroke.
    pub color_mode: SymbolColorMode,
    /// Show formatted parameter values instead of element IDs.
    pub show_params: bool,
    /// Show element labels beneath symbols.
    pub show_labels: bool,
    /// Draw the infinite world-space grid.
    pub show_grid: bool,
    /// Grid spacing and margin.
    pub grid_options: InfiniteGridOptions,
    /// Wire routing style between ports.
    pub connection_style: ConnectionStyle,
    /// Base stroke width in world pixels.
    pub stroke_width: f64,
    /// Base label font size in world pixels.
    pub font_size: f64,
    /// Currently hovered element ID (e.g., `"R1"`).
    pub hovered_element_id: Option<String>,
    /// Optional dashed interaction overlays.
    pub overlays: Vec<InteractionOverlay>,
    /// Optional active element drag preview.
    pub drag_preview: Option<ElementDragPreview>,
    /// Whether the canvas responds to pointer clicks/drags.
    pub interactive: bool,
}

impl Default for CanvasRenderOptions {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Light,
            color_mode: SymbolColorMode::Multicolor,
            show_params: false,
            show_labels: true,
            show_grid: true,
            grid_options: InfiniteGridOptions::default(),
            connection_style: ConnectionStyle::Curved,
            stroke_width: SYMBOL_STROKE_WIDTH,
            font_size: 12.0,
            hovered_element_id: None,
            overlays: Vec::new(),
            drag_preview: None,
            interactive: true,
        }
    }
}

/// Result of painting and hit-testing the circuit canvas for one frame.
#[derive(Clone, Debug)]
pub struct CanvasOutput {
    /// Allocation / interaction response for the canvas rect.
    pub response: Response,
    /// Screen-space rectangle of the canvas.
    pub canvas_rect: Rect,
    /// Element ID currently under the pointer, if any.
    pub hovered_element: Option<String>,
    /// Element ID primary-clicked this frame, if any.
    pub clicked_element: Option<String>,
    /// Element ID double-clicked this frame, if any.
    pub double_clicked_element: Option<String>,
    /// Element ID secondary-clicked (right-click) this frame, if any.
    pub secondary_clicked_element: Option<String>,
    /// Connection currently under the pointer (when no element is hovered), if any.
    pub hovered_connection: Option<ConnectionHover>,
    /// Connection midpoint `+` primary-clicked this frame, if any.
    pub clicked_connection: Option<ConnectionHover>,
}

/// Convert a world coordinate into screen coordinates inside `canvas_rect`.
#[inline]
pub fn world_to_screen(canvas_rect: Rect, viewport: ViewportState, wx: f64, wy: f64) -> Pos2 {
    let sx = canvas_rect.min.x + ((wx + viewport.pan_x) * viewport.zoom) as f32;
    let sy = canvas_rect.min.y + ((wy + viewport.pan_y) * viewport.zoom) as f32;
    pos2(sx, sy)
}

/// Convert a screen position inside `canvas_rect` into world coordinates.
#[inline]
pub fn screen_to_world(canvas_rect: Rect, viewport: ViewportState, screen: Pos2) -> (f64, f64) {
    let zoom = viewport.zoom.max(0.01);
    let wx = f64::from(screen.x - canvas_rect.min.x) / zoom - viewport.pan_x;
    let wy = f64::from(screen.y - canvas_rect.min.y) / zoom - viewport.pan_y;
    (wx, wy)
}

/// Hit-test an element node in `editor` at `pointer_pos` (screen coordinates).
pub fn hit_test_element(editor: &CircuitEditor, canvas_rect: Rect, pointer_pos: Pos2) -> Option<String> {
    if !canvas_rect.contains(pointer_pos) {
        return None;
    }
    let graph = build_layout(editor.ast());
    let viewport = editor.viewport();
    let (wx, wy) = screen_to_world(canvas_rect, viewport, pointer_pos);
    // Match the SVG hit rect: `x="-4" y="-4" width="w+8" height="h+22"`.
    for node in graph.nodes() {
        let Some(name) = node.element_name() else {
            continue;
        };
        let left = node.visual_x - 4.0;
        let top = node.visual_y - 4.0;
        let right = node.visual_x + node.width + 4.0;
        let bottom = node.visual_y + node.height + 18.0;
        if wx >= left && wx <= right && wy >= top && wy <= bottom {
            return Some(name);
        }
    }
    None
}

/// Paint the circuit canvas into the available space of `ui`.
pub fn paint_circuit_canvas(ui: &mut egui::Ui, editor: &CircuitEditor, options: &CanvasRenderOptions) -> CanvasOutput {
    let desired = ui.available_size_before_wrap().max(vec2(1.0, 1.0));
    let sense = if options.interactive {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (canvas_rect, response) = ui.allocate_exact_size(desired, sense);
    let palette = UiPalette::for_mode(options.theme_mode);
    let painter = ui.painter_at(canvas_rect);

    painter.rect_filled(canvas_rect, CornerRadius::ZERO, palette.bg);

    let viewport = editor.viewport();
    let zoom = viewport.zoom as f32;

    if options.show_grid {
        paint_infinite_grid(&painter, canvas_rect, viewport, &palette, options.grid_options);
    }

    let graph = build_layout(editor.ast());
    let invalid_ids = collect_invalid_element_ids(editor.ast(), None);
    let selected_ids: HashSet<&str> = editor
        .store()
        .selection
        .selected_node_ids
        .iter()
        .map(String::as_str)
        .collect();
    let stroke_width = options.stroke_width as f32;

    paint_connections(
        &painter,
        canvas_rect,
        viewport,
        &graph,
        options.connection_style,
        palette.stroke,
        stroke_width,
        options.interactive,
    );

    for node in graph.nodes() {
        paint_node(
            &painter,
            canvas_rect,
            viewport,
            zoom,
            node,
            &graph,
            options,
            &palette,
            &selected_ids,
            &invalid_ids,
        );
    }

    for overlay in &options.overlays {
        paint_overlay(&painter, canvas_rect, viewport, overlay, &palette);
    }

    let pointer = response.hover_pos().or_else(|| response.interact_pointer_pos());
    let hovered_element = pointer.and_then(|pos| hit_test_element(editor, canvas_rect, pos));
    let hovered_connection = if options.interactive && options.drag_preview.is_none() && hovered_element.is_none() {
        pointer.and_then(|pos| hit_test_connection(&graph, canvas_rect, viewport, options.connection_style, pos))
    } else {
        None
    };

    if let Some(conn) = &hovered_connection {
        paint_connection_plus(&painter, conn.midpoint, &palette);
    }

    if let Some(drag) = &options.drag_preview {
        paint_drag_preview(&painter, &graph, canvas_rect, viewport, drag, options, &palette);
    }

    let clicked_element = if response.clicked() {
        response
            .interact_pointer_pos()
            .and_then(|pos| hit_test_element(editor, canvas_rect, pos))
    } else {
        None
    };
    let clicked_connection = if response.clicked() && clicked_element.is_none() {
        response
            .interact_pointer_pos()
            .and_then(|pos| hit_test_connection(&graph, canvas_rect, viewport, options.connection_style, pos))
    } else {
        None
    };
    let double_clicked_element = if response.double_clicked() {
        response
            .interact_pointer_pos()
            .and_then(|pos| hit_test_element(editor, canvas_rect, pos))
    } else {
        None
    };
    let secondary_clicked_element = if response.secondary_clicked() {
        response
            .interact_pointer_pos()
            .and_then(|pos| hit_test_element(editor, canvas_rect, pos))
    } else {
        None
    };

    CanvasOutput {
        response,
        canvas_rect,
        hovered_element,
        clicked_element,
        double_clicked_element,
        secondary_clicked_element,
        hovered_connection,
        clicked_connection,
    }
}

/// Compute the drop target `(target_element_id, position)` for dragging `source_id` to `pointer_pos`.
pub fn drop_target_at_pointer(
    editor: &CircuitEditor,
    canvas_rect: Rect,
    source_id: &str,
    pointer_pos: Pos2,
) -> Option<(String, RelativePosition)> {
    if !canvas_rect.contains(pointer_pos) {
        return None;
    }
    let graph = build_layout(editor.ast());
    let viewport = editor.viewport();
    let zoom = viewport.zoom as f32;

    let mut best: Option<(f32, String, Rect)> = None;
    for node in graph.nodes() {
        let Some(name) = node.element_name() else {
            continue;
        };
        if name == source_id {
            continue;
        }
        let tl = world_to_screen(canvas_rect, viewport, node.visual_x, node.visual_y);
        let rect = Rect::from_min_size(tl, vec2((node.width as f32) * zoom, (node.height as f32) * zoom));
        let dist = rect.distance_to_pos(pointer_pos);
        if dist <= 64.0 && best.as_ref().is_none_or(|(bd, _, _)| dist < *bd) {
            best = Some((dist, name, rect));
        }
    }

    let (_, target_id, rect) = best?;
    let rel_x = (pointer_pos.x - rect.min.x) / rect.width().max(1.0);
    let dy = (pointer_pos.y - rect.center().y).abs();
    let pos = if dy > rect.height() * 0.45 {
        RelativePosition::Parallel
    } else if rel_x < 0.35 {
        RelativePosition::Before
    } else if rel_x > 0.65 {
        RelativePosition::After
    } else {
        RelativePosition::Parallel
    };
    Some((target_id, pos))
}

fn junction_degrees(graph: &EditableGraph, junction_id: &str) -> (usize, usize) {
    let in_left = graph.connections.iter().filter(|c| c.to_node_id == junction_id).count();
    let out_right = graph
        .connections
        .iter()
        .filter(|c| c.from_node_id == junction_id)
        .count();
    (in_left, out_right)
}

fn collect_branch_elements(graph: &EditableGraph, start_junction: &str, forward: bool) -> Vec<String> {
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

fn hit_test_connection(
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
            (None, None) => (None, Vec::new(), PickerTargetMode::Append),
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

fn wire_distance_and_midpoint(p0: Pos2, p3: Pos2, style: ConnectionStyle, pt: Pos2) -> (f32, Pos2) {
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

fn dist_point_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn paint_connection_plus(painter: &Painter, center: Pos2, palette: &UiPalette) {
    painter.circle_filled(center, 9.0, palette.accent);
    painter.circle_stroke(center, 9.0, Stroke::new(1.5, palette.surface));
    painter.line_segment(
        [pos2(center.x - 4.0, center.y), pos2(center.x + 4.0, center.y)],
        Stroke::new(2.0, Color32::WHITE),
    );
    painter.line_segment(
        [pos2(center.x, center.y - 4.0), pos2(center.x, center.y + 4.0)],
        Stroke::new(2.0, Color32::WHITE),
    );
}

fn paint_drag_preview(
    painter: &Painter,
    graph: &EditableGraph,
    canvas_rect: Rect,
    viewport: ViewportState,
    drag: &ElementDragPreview,
    options: &CanvasRenderOptions,
    palette: &UiPalette,
) {
    let zoom = viewport.zoom as f32;
    if let Some((target_id, rel)) = &drag.drop_target
        && let Some(node) = graph
            .nodes()
            .iter()
            .find(|n| n.element_name().as_deref() == Some(target_id.as_str()))
    {
        let tl = world_to_screen(canvas_rect, viewport, node.visual_x, node.visual_y);
        let rect = Rect::from_min_size(tl, vec2((node.width as f32) * zoom, (node.height as f32) * zoom));
        match rel {
            RelativePosition::Before => {
                painter.line_segment(
                    [
                        pos2(rect.min.x - 6.0, rect.min.y - 4.0),
                        pos2(rect.min.x - 6.0, rect.max.y + 4.0),
                    ],
                    Stroke::new(3.0, palette.accent),
                );
            }
            RelativePosition::After => {
                painter.line_segment(
                    [
                        pos2(rect.max.x + 6.0, rect.min.y - 4.0),
                        pos2(rect.max.x + 6.0, rect.max.y + 4.0),
                    ],
                    Stroke::new(3.0, palette.accent),
                );
            }
            RelativePosition::Parallel => {
                painter.rect_stroke(
                    rect.expand(4.0),
                    CornerRadius::same(6),
                    Stroke::new(2.0, palette.accent),
                    StrokeKind::Outside,
                );
            }
        }
    }

    let ghost_rect = Rect::from_center_size(drag.pointer_pos, vec2(64.0, 32.0));
    let color = palette.symbol_color(drag.source_kind, options.theme_mode, options.color_mode);
    let ghost_bg = Color32::from_rgba_unmultiplied(palette.surface.r(), palette.surface.g(), palette.surface.b(), 210);
    painter.rect_filled(ghost_rect, CornerRadius::same(6), ghost_bg);
    painter.rect_stroke(
        ghost_rect,
        CornerRadius::same(6),
        Stroke::new(1.5, palette.accent),
        StrokeKind::Outside,
    );
    paint_element_symbol(painter, ghost_rect, drag.source_kind, color, 1.8, 10.0);
}

fn paint_infinite_grid(
    painter: &Painter,
    canvas_rect: Rect,
    viewport: ViewportState,
    palette: &UiPalette,
    options: InfiniteGridOptions,
) {
    let step = options.step.max(1.0);
    let margin = options.margin.unwrap_or(step * 2.0);
    let [left, top, right, bottom] = visible_world(
        f64::from(canvas_rect.width()),
        f64::from(canvas_rect.height()),
        viewport.pan_x,
        viewport.pan_y,
        viewport.zoom.max(0.01),
        margin,
    );
    let grid_color = Color32::from_rgba_unmultiplied(palette.border.r(), palette.border.g(), palette.border.b(), 128);
    let stroke = Stroke::new(1.0, grid_color);

    let mut x = (left / step).floor() * step;
    let mut guard = 0usize;
    while x <= right && guard < 1000 {
        let p0 = world_to_screen(canvas_rect, viewport, x, top);
        let p1 = world_to_screen(canvas_rect, viewport, x, bottom);
        painter.line_segment([p0, p1], stroke);
        x += step;
        guard += 1;
    }

    let mut y = (top / step).floor() * step;
    guard = 0;
    while y <= bottom && guard < 1000 {
        let p0 = world_to_screen(canvas_rect, viewport, left, y);
        let p1 = world_to_screen(canvas_rect, viewport, right, y);
        painter.line_segment([p0, p1], stroke);
        y += step;
        guard += 1;
    }

    let origin = world_to_screen(canvas_rect, viewport, 0.0, 0.0);
    let origin_color = Color32::from_rgba_unmultiplied(palette.grid.r(), palette.grid.g(), palette.grid.b(), 153);
    painter.circle_filled(origin, (2.0 * viewport.zoom as f32).max(1.5), origin_color);
}

#[allow(clippy::too_many_arguments)]
fn paint_connections(
    painter: &Painter,
    canvas_rect: Rect,
    viewport: ViewportState,
    graph: &EditableGraph,
    style: ConnectionStyle,
    color: Color32,
    stroke_width: f32,
    draw_open_stubs: bool,
) {
    let stroke = Stroke::new((stroke_width * viewport.zoom as f32).max(1.0), color);
    if draw_open_stubs {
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
            let hub = graph.junction_hub(node);
            if in_left == 0 && out_right >= 2 {
                let p0 = world_to_screen(canvas_rect, viewport, hub.x - 24.0, hub.y);
                let p1 = world_to_screen(canvas_rect, viewport, hub.x, hub.y);
                painter.line_segment([p0, p1], stroke);
            } else if out_right == 0 && in_left >= 2 {
                let p0 = world_to_screen(canvas_rect, viewport, hub.x, hub.y);
                let p1 = world_to_screen(canvas_rect, viewport, hub.x + 24.0, hub.y);
                painter.line_segment([p0, p1], stroke);
            }
        }
    }
    for conn in &graph.connections {
        let Some((from, to)) = connection_endpoints(conn, graph) else {
            continue;
        };
        let p0 = world_to_screen(canvas_rect, viewport, from.x, from.y);
        let p3 = world_to_screen(canvas_rect, viewport, to.x, to.y);
        if (to.y - from.y).abs() < 2.0 {
            painter.line_segment([p0, p3], stroke);
            continue;
        }
        let mid_x = (from.x + to.x) / 2.0;
        match style {
            ConnectionStyle::Orthogonal => {
                let p1 = world_to_screen(canvas_rect, viewport, mid_x, from.y);
                let p2 = world_to_screen(canvas_rect, viewport, mid_x, to.y);
                painter.add(egui::Shape::line(vec![p0, p1, p2, p3], stroke));
            }
            ConnectionStyle::Curved => {
                let c1 = world_to_screen(canvas_rect, viewport, mid_x, from.y);
                let c2 = world_to_screen(canvas_rect, viewport, mid_x, to.y);
                painter.add(CubicBezierShape::from_points_stroke(
                    [p0, c1, c2, p3],
                    false,
                    Color32::TRANSPARENT,
                    stroke,
                ));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_node(
    painter: &Painter,
    canvas_rect: Rect,
    viewport: ViewportState,
    zoom: f32,
    node: &GraphNode,
    graph: &EditableGraph,
    options: &CanvasRenderOptions,
    palette: &UiPalette,
    selected_ids: &HashSet<&str>,
    invalid_ids: &HashSet<String>,
) {
    let is_junction = match node.circuit() {
        None => true,
        Some(CircuitNode::Parallel { children }) => children.is_empty(),
        Some(_) => false,
    };
    if is_junction {
        let hub = graph.junction_hub(node);
        let center = world_to_screen(canvas_rect, viewport, hub.x, hub.y);
        paint_junction_dot(painter, center, zoom, palette.stroke);
        return;
    }

    let top_left = world_to_screen(canvas_rect, viewport, node.visual_x, node.visual_y);
    let size = Vec2::new((node.width as f32) * zoom, (node.height as f32) * zoom);
    let node_rect = Rect::from_min_size(top_left, size);

    let elem_name = node.element_name();
    let is_selected = selected_ids.contains(node.node_id.as_str());
    let is_hovered = elem_name
        .as_deref()
        .is_some_and(|name| options.hovered_element_id.as_deref() == Some(name));
    let is_invalid = elem_name.as_deref().is_some_and(|name| invalid_ids.contains(name));

    if is_invalid || is_selected || is_hovered {
        let halo_rect = node_rect.expand(2.0 * zoom);
        let (halo_color, halo_width) = if is_invalid {
            (palette.error, (options.stroke_width as f32) * 2.0)
        } else if is_selected {
            (palette.accent, (options.stroke_width as f32) * 2.0)
        } else {
            (palette.accent, (options.stroke_width as f32) * 1.25)
        };
        painter.rect_stroke(
            halo_rect,
            CornerRadius::same((6.0 * zoom).round().clamp(2.0, 12.0) as u8),
            Stroke::new(halo_width, halo_color),
            StrokeKind::Middle,
        );
    }

    let sw = options.stroke_width as f32;
    let fs = options.font_size as f32;
    match node.circuit() {
        Some(CircuitNode::Element(element)) => {
            let color = palette.symbol_color(element.kind, options.theme_mode, options.color_mode);
            paint_element_symbol(painter, node_rect, element.kind, color, sw, fs);
        }
        Some(CircuitNode::Parallel { .. }) => {
            paint_parallel_symbol(painter, node_rect, palette.stroke, palette.text, sw);
        }
        Some(CircuitNode::Series { .. }) => {
            paint_series_symbol(painter, node_rect, palette.stroke, palette.text, sw);
        }
        None => {}
    }

    if options.show_labels
        && let Some(element) = node.circuit().and_then(CircuitNode::as_element)
    {
        let param_label = if options.show_params {
            element
                .params
                .as_ref()
                .filter(|p| !p.is_empty())
                .map(|p| format_param_label(element, p))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let label_text = if param_label.is_empty() {
            element.name()
        } else {
            param_label
        };
        if !label_text.is_empty() {
            let label_pos = pos2(node_rect.center().x, node_rect.max.y + 4.0 * zoom);
            painter.text(
                label_pos,
                Align2::CENTER_TOP,
                label_text,
                FontId::monospace((fs * zoom).max(7.0)),
                palette.text,
            );
        }
    }
}

fn paint_overlay(
    painter: &Painter,
    canvas_rect: Rect,
    viewport: ViewportState,
    overlay: &InteractionOverlay,
    palette: &UiPalette,
) {
    let min = world_to_screen(canvas_rect, viewport, overlay.x, overlay.y);
    let max = world_to_screen(
        canvas_rect,
        viewport,
        overlay.x + overlay.width,
        overlay.y + overlay.height,
    );
    let rect = Rect::from_min_max(min, max);
    let base = match overlay.kind {
        OverlayKind::Error => palette.error,
        OverlayKind::Warning => palette.warn,
        OverlayKind::Focus | OverlayKind::Hover | OverlayKind::Selected => palette.accent,
    };
    let color = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 180);
    painter.rect_stroke(rect, CornerRadius::same(2), Stroke::new(2.0, color), StrokeKind::Middle);
}
