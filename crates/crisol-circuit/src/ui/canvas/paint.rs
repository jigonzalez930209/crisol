//! Painters for the circuit canvas: grid, wires, nodes, overlays and drag previews.

use super::*;

pub(super) fn paint_connection_plus(painter: &Painter, center: Pos2, palette: &UiPalette) {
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

pub(super) fn paint_drag_preview(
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

pub(super) fn paint_infinite_grid(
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
pub(super) fn paint_connections(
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
pub(super) fn paint_node(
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

pub(super) fn paint_overlay(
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
