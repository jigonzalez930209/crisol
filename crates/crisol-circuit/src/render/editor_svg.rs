//! The editor snapshot renderer with handles and overlays (`renderCircuitEx`), the
//! world-space grid layer, and the editor shell.

use std::collections::HashSet;

use super::svg::{
    ConnectionStyle, connection_endpoints, connection_path, draws_as_junction, element_attrs, inner_symbol,
};
use super::theme::{RenderTheme, ThemeMode};
use crate::domain::{EditableGraph, GraphNode, ViewportState};
use crate::js::number_to_string as n;

/// What an overlay marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverlayKind {
    /// Pointer over.
    Hover,
    /// Selected.
    Selected,
    /// Error.
    Error,
    /// Warning.
    Warning,
    /// Keyboard focus.
    Focus,
}

impl OverlayKind {
    fn name(self) -> &'static str {
        match self {
            OverlayKind::Hover => "hover",
            OverlayKind::Selected => "selected",
            OverlayKind::Error => "error",
            OverlayKind::Warning => "warning",
            OverlayKind::Focus => "focus",
        }
    }
}

/// A dashed rectangle drawn over the circuit.
#[derive(Clone, Debug, PartialEq)]
pub struct InteractionOverlay {
    /// What it marks.
    pub kind: OverlayKind,
    /// The node it belongs to.
    pub node_id: String,
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// Options of [`render_circuit_ex`].
#[derive(Clone, Debug, PartialEq)]
pub struct RenderOptions {
    /// Explicit theme, used when `theme_mode` is `None`.
    pub theme: Option<RenderTheme>,
    /// Takes precedence over `theme`.
    pub theme_mode: Option<ThemeMode>,
    /// Accepted for compatibility; this renderer draws no grid.
    pub show_grid: bool,
    /// Accepted for compatibility; element names are always drawn.
    pub show_labels: bool,
    /// Draw the four handles on selected and focused nodes.
    pub show_handles: bool,
    /// Selected node ids.
    pub selected_node_ids: HashSet<String>,
    /// Focused node id.
    pub focused_node_id: Option<String>,
    /// Overlay layer; `None` omits the layer.
    pub overlays: Option<Vec<InteractionOverlay>>,
    /// Root width.
    pub width: f64,
    /// Root height.
    pub height: f64,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions {
            theme: None,
            theme_mode: None,
            show_grid: false,
            show_labels: true,
            show_handles: false,
            selected_node_ids: HashSet::new(),
            focused_node_id: None,
            overlays: None,
            width: 800.0,
            height: 600.0,
        }
    }
}

fn handle_rect(x: f64, y: f64, size: f64, theme: &RenderTheme) -> String {
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" rx=\"2\" class=\"resize-handle\"/>",
        n(x - size / 2.0),
        n(y - size / 2.0),
        n(size),
        n(size),
        theme.colors.highlight,
        theme.colors.fill
    )
}

fn node_markup(
    node: &GraphNode,
    graph: &EditableGraph,
    theme: &RenderTheme,
    selected: bool,
    focused: bool,
    show_handles: bool,
) -> String {
    let (x, y, w, h) = (node.visual_x, node.visual_y, node.width, node.height);
    if draws_as_junction(node) {
        let hub = graph.junction_hub(node);
        return format!(
            "<g id=\"node-{id}\" class=\"circuit-junction\" data-node-id=\"{id}\">\n      <circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"{}\" />\n    </g>",
            n(hub.x),
            n(hub.y),
            theme.colors.stroke,
            id = node.node_id
        );
    }
    let inner = inner_symbol(node, theme);
    let (element_attr, kind_attr, label) = element_attrs(node);
    let selection_color = if selected {
        theme.colors.highlight.as_str()
    } else {
        "transparent"
    };
    let selection_width = if selected { theme.stroke_width * 2.0 } else { 0.0 };
    let mut handles = String::new();
    if show_handles && (selected || focused) {
        let (cx, cy) = (w / 2.0, h / 2.0);
        for (hx, hy) in [(0.0, cy), (w, cy), (cx, 0.0), (cx, h)] {
            handles.push_str(&handle_rect(hx, hy, 8.0, theme));
        }
    }
    let label_markup = if label.is_empty() {
        String::new()
    } else {
        format!(
            "<text class=\"node-label\" x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"{}\" font-family=\"{}\" fill=\"{}\">{label}</text>",
            n(w / 2.0),
            n(h + 14.0),
            n(theme.font_size),
            theme.font_family,
            theme.colors.text
        )
    };
    let markup = format!(
        "\n    <g id=\"node-{id}\" class=\"circuit-node{}{}\" data-node-id=\"{id}\"{element_attr}{kind_attr} transform=\"translate({}, {})\">\n      <rect class=\"node-bg\" x=\"-2\" y=\"-2\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{selection_color}\" stroke-width=\"{}\" rx=\"6\" vector-effect=\"non-scaling-stroke\"/>\n      <svg class=\"node-symbol\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n        {inner}\n      </svg>\n      {label_markup}\n      {handles}\n    </g>\n  ",
        if selected { " selected" } else { "" },
        if focused { " focused" } else { "" },
        n(x),
        n(y),
        n(w + 4.0),
        n(h + 4.0),
        n(selection_width),
        n(w),
        n(h),
        n(theme.element_width),
        n(theme.element_height),
        id = node.node_id
    );
    crate::js::trim(&markup).to_owned()
}

fn overlay_markup(overlay: &InteractionOverlay, theme: &RenderTheme) -> String {
    let (color, dash) = match overlay.kind {
        OverlayKind::Error => (&theme.colors.error, "6,3"),
        OverlayKind::Warning => (&theme.colors.warning, "5,2"),
        OverlayKind::Focus => (&theme.colors.highlight, "3,2"),
        OverlayKind::Hover | OverlayKind::Selected => (&theme.colors.highlight, "4,2"),
    };
    format!(
        "<rect class=\"overlay-{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-dasharray=\"{dash}\" rx=\"2\" opacity=\"0.7\"/>",
        overlay.kind.name(),
        n(overlay.x),
        n(overlay.y),
        n(overlay.width),
        n(overlay.height)
    )
}

/// The editor snapshot (`renderCircuitEx`). Wires are always curved.
pub fn render_circuit_ex(graph: &EditableGraph, options: &RenderOptions) -> String {
    let theme = match (options.theme_mode, &options.theme) {
        (Some(mode), _) => RenderTheme::for_mode(mode),
        (None, Some(theme)) => theme.clone(),
        (None, None) => RenderTheme::default_theme(),
    };
    let nodes: String = graph
        .nodes()
        .iter()
        .map(|node| {
            node_markup(
                node,
                graph,
                &theme,
                options.selected_node_ids.contains(&node.node_id),
                options.focused_node_id.as_deref() == Some(node.node_id.as_str()),
                options.show_handles,
            )
        })
        .collect();
    let connections: String = graph
        .connections
        .iter()
        .filter_map(|conn| {
            let (from, to) = connection_endpoints(conn, graph)?;
            Some(format!(
                "<path class=\"circuit-connection\" d=\"{}\" stroke=\"var(--ce-stroke, {})\" stroke-width=\"{}\" fill=\"none\" vector-effect=\"non-scaling-stroke\" data-from=\"{}\" data-to=\"{}\"/>",
                connection_path(from, to, ConnectionStyle::Curved),
                theme.colors.stroke,
                n(theme.stroke_width),
                conn.from_node_id,
                conn.to_node_id
            ))
        })
        .collect();
    let overlays = options
        .overlays
        .as_ref()
        .map(|list| {
            let inner: String = list.iter().map(|o| overlay_markup(o, &theme)).collect();
            format!("<g id=\"overlays\" class=\"layer-overlays\">{inner}</g>")
        })
        .unwrap_or_default();
    let hl = &theme.colors.highlight;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" class=\"circuit-editor\" width=\"{}\" height=\"{}\" overflow=\"visible\">\n  <defs>\n    <style>\n      .circuit-node {{ cursor: pointer; }}\n      .circuit-node:hover .node-bg {{ stroke: {hl}; stroke-width: 2; }}\n      .circuit-node.selected .node-bg {{ stroke: {hl}; stroke-width: {}; }}\n      .circuit-node .resize-handle {{ cursor: nwse-resize; }}\n      .circuit-node .resize-handle:hover {{ fill: {hl}; }}\n      .circuit-connection {{ transition: stroke 0.15s; }}\n      .circuit-connection:hover {{ stroke: {hl}; stroke-width: 2; }}\n      .circuit-junction {{ pointer-events: none; }}\n    </style>\n  </defs>\n  <g id=\"connections\" class=\"layer-connections\">{connections}</g>\n  <g id=\"nodes\" class=\"layer-nodes\">{nodes}</g>\n  {overlays}\n</svg>",
        n(options.width),
        n(options.height),
        n(theme.stroke_width * 2.0)
    )
}

/// A snapshot without grid or handles, sized to the viewport unless the options set a
/// size (`extractSvgSnapshot`).
pub fn extract_svg_snapshot(graph: &EditableGraph, viewport: &ViewportState, options: Option<RenderOptions>) -> String {
    let options = options.unwrap_or(RenderOptions {
        width: viewport.width,
        height: viewport.height,
        ..RenderOptions::default()
    });
    render_circuit_ex(graph, &options)
}

/// Grid spacing options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfiniteGridOptions {
    /// World-space grid step.
    pub step: f64,
    /// Extra world margin around the visible area; `None` is two steps.
    pub margin: Option<f64>,
}

impl Default for InfiniteGridOptions {
    fn default() -> Self {
        InfiniteGridOptions {
            step: 20.0,
            margin: None,
        }
    }
}

/// The world bounds a viewport shows, with a margin: `(left, top, right, bottom)`.
pub fn visible_world(width: f64, height: f64, pan_x: f64, pan_y: f64, zoom: f64, margin: f64) -> [f64; 4] {
    [
        (-pan_x) / zoom - margin,
        (-pan_y) / zoom - margin,
        (width - pan_x) / zoom + margin,
        (height - pan_y) / zoom + margin,
    ]
}

/// Grid lines in world coordinates covering the visible viewport (`buildInfiniteGridLayer`).
pub fn build_infinite_grid_layer(
    viewport: &ViewportState,
    theme: &RenderTheme,
    options: InfiniteGridOptions,
) -> String {
    let step = options.step;
    let margin = options.margin.unwrap_or(step * 2.0);
    let [left, top, right, bottom] = visible_world(
        viewport.width,
        viewport.height,
        viewport.pan_x,
        viewport.pan_y,
        viewport.zoom,
        margin,
    );
    let grid = &theme.colors.grid;
    let mut lines = String::new();
    let mut x = (left / step).floor() * step;
    while x <= right {
        lines.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{grid}\" stroke-width=\"0.5\" vector-effect=\"non-scaling-stroke\" opacity=\"0.45\"/>",
            n(x),
            n(top),
            n(x),
            n(bottom)
        ));
        x += step;
    }
    let mut y = (top / step).floor() * step;
    while y <= bottom {
        lines.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{grid}\" stroke-width=\"0.5\" vector-effect=\"non-scaling-stroke\" opacity=\"0.45\"/>",
            n(left),
            n(y),
            n(right),
            n(y)
        ));
        y += step;
    }
    lines.push_str(&format!(
        "<circle cx=\"0\" cy=\"0\" r=\"2\" fill=\"{grid}\" opacity=\"0.6\"/>"
    ));
    format!("<g id=\"grid-layer\" class=\"layer-grid\" pointer-events=\"none\">{lines}</g>")
}

/// The empty layered editor SVG (`buildEditorSvgShell`).
pub fn build_editor_svg_shell(width: f64, height: f64, theme: &RenderTheme) -> String {
    let c = &theme.colors;
    let sw = n(theme.stroke_width);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" class=\"circuit-editor-root\" overflow=\"visible\">\n  <style>\n    .circuit-node {{ cursor: pointer; }}\n    .circuit-node:hover .node-bg {{ stroke: {hl}; stroke-width: calc(var(--ce-stroke-width, {sw}) * 1.25); }}\n    .circuit-connection {{ transition: stroke 0.15s; }}\n    .circuit-connection:hover {{ stroke: {hl}; stroke-width: calc(var(--ce-stroke-width, {sw}) * 1.25); }}\n    .circuit-junction {{ pointer-events: none; }}\n    .node-error .node-bg {{ stroke: {err}; stroke-width: calc(var(--ce-stroke-width, {sw}) * 1.25); }}\n    .param-edit-input {{ font: 10px monospace; border: 1px solid {hl}; border-radius: 2px; padding: 1px 3px; width: 100%; box-sizing: border-box; background: {fill}; color: {text}; }}\n    .param-edit-input.invalid {{ border-color: {err}; }}\n  </style>\n  <g id=\"viewport\">\n    <g id=\"grid-layer\"></g>\n    <g id=\"content-layer\">\n      <g id=\"connections\"></g>\n      <g id=\"nodes\"></g>\n    </g>\n    <g id=\"overlay-layer\"></g>\n    <g id=\"param-edit-layer\"></g>\n  </g>\n</svg>",
        n(width),
        n(height),
        hl = c.highlight,
        err = c.error,
        fill = c.fill,
        text = c.text,
    )
}
