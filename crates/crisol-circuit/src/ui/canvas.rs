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
    ThemeMode, collect_invalid_element_ids, connection_endpoints, format_param_label,
};

mod paint;
use paint::*;

mod hit;
use hit::*;

mod bounds;
pub use bounds::drawn_bounds;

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
    // `select` keeps the element apart from the node selection of the store.
    let selected_ids: HashSet<&str> = editor
        .store()
        .selection
        .selected_node_ids
        .iter()
        .map(String::as_str)
        .chain(editor.selected_id())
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

    let labels = bounds::labels(&graph, options.show_params, options.interactive);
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
            labels.get(node.node_id.as_str()).map(String::as_str),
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
