//! Graph → SVG text, byte-identical to the reference renderer.

use std::collections::HashSet;

use super::symbols::{build_parallel_symbol, build_series_symbol, build_svg_element_symbol};
use super::theme::{
    RenderTheme, SymbolColorMode, ThemeCssOptions, ThemeMode, build_preview_theme_css, build_theme_css,
};
use crate::domain::{CircuitNode, Connection, EditableGraph, GraphNode, Point, param_short_label};
use crate::js::number_to_string as n;
use crate::layout::build_layout;
use crate::parser::{invalid_parameter_reason, parse_boukamp, resolve_circuit_params};

/// Wire routing between elements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConnectionStyle {
    /// Cubic curves (the editor default).
    #[default]
    Curved,
    /// Horizontal–vertical–horizontal segments.
    Orthogonal,
}

/// An SVG `width` or `height` attribute value.
#[derive(Clone, Debug, PartialEq)]
pub enum SvgLength {
    /// A number of user units.
    Number(f64),
    /// Any CSS length such as `100%`; empty and `auto` are omitted.
    Text(String),
}

impl SvgLength {
    fn attr(name: &str, value: Option<&SvgLength>) -> String {
        match value {
            None => String::new(),
            Some(SvgLength::Number(v)) => format!(" {name}=\"{}\"", n(*v)),
            Some(SvgLength::Text(t)) if t.is_empty() || t == "auto" => String::new(),
            Some(SvgLength::Text(t)) => format!(" {name}=\"{t}\""),
        }
    }

    fn percent() -> Self {
        SvgLength::Text("100%".to_owned())
    }
}

impl From<f64> for SvgLength {
    fn from(value: f64) -> Self {
        SvgLength::Number(value)
    }
}

impl From<&str> for SvgLength {
    fn from(value: &str) -> Self {
        SvgLength::Text(value.to_owned())
    }
}

/// Options of [`render_circuit`].
#[derive(Clone, Debug, PartialEq)]
pub struct SvgRenderOptions {
    /// Theme; `None` is [`RenderTheme::default_theme`].
    pub theme: Option<RenderTheme>,
    /// Static render: no selection chrome, transparent background.
    pub preview: bool,
    /// Wire routing.
    pub connection_style: ConnectionStyle,
    /// Accepted for compatibility; the static renderer draws no grid.
    pub show_grid: bool,
    /// Draw element labels.
    pub show_labels: bool,
    /// Label elements with their parameter values instead of their names.
    pub show_params: bool,
    /// Graph node ids drawn as selected.
    pub selected_node_ids: HashSet<String>,
    /// Element names (`R0`) drawn as invalid.
    pub invalid_element_ids: HashSet<String>,
    /// Root `width`; `None` is `100%`.
    pub width: Option<SvgLength>,
    /// Root `height`; `None` is `100%` in the editor and omitted in a preview.
    pub height: Option<SvgLength>,
    /// Root `viewBox`.
    pub view_box: Option<String>,
}

impl Default for SvgRenderOptions {
    fn default() -> Self {
        SvgRenderOptions {
            theme: None,
            preview: false,
            connection_style: ConnectionStyle::Curved,
            show_grid: false,
            show_labels: true,
            show_params: false,
            selected_node_ids: HashSet::new(),
            invalid_element_ids: HashSet::new(),
            width: None,
            height: None,
            view_box: None,
        }
    }
}

/// The wire and node markup, before wrapping.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CircuitLayers {
    /// Wires.
    pub connections: String,
    /// Nodes.
    pub nodes: String,
}

/// The path between two ports: straight when level, otherwise a curve or an elbow.
pub fn connection_path(from: Point, to: Point, style: ConnectionStyle) -> String {
    if (to.y - from.y).abs() < 2.0 {
        return format!("M {} {} L {} {}", n(from.x), n(from.y), n(to.x), n(to.y));
    }
    let mid = n((from.x + to.x) / 2.0);
    match style {
        ConnectionStyle::Orthogonal => format!(
            "M {} {} L {mid} {} L {mid} {} L {} {}",
            n(from.x),
            n(from.y),
            n(from.y),
            n(to.y),
            n(to.x),
            n(to.y)
        ),
        ConnectionStyle::Curved => format!(
            "M {} {} C {mid} {} {mid} {} {} {}",
            n(from.x),
            n(from.y),
            n(from.y),
            n(to.y),
            n(to.x),
            n(to.y)
        ),
    }
}

/// The end points of a wire, or `None` when a node or port is missing.
pub fn connection_endpoints(conn: &Connection, graph: &EditableGraph) -> Option<(Point, Point)> {
    let from = graph.node(&conn.from_node_id)?.port(&conn.from_port_id)?;
    let to = graph.node(&conn.to_node_id)?.port(&conn.to_port_id)?;
    Some((Point { x: from.x, y: from.y }, Point { x: to.x, y: to.y }))
}

/// Whether a node draws as a junction dot (a junction, or an empty parallel group).
pub(crate) fn draws_as_junction(node: &GraphNode) -> bool {
    match node.circuit() {
        None => true,
        Some(CircuitNode::Parallel { children }) => children.is_empty(),
        Some(_) => false,
    }
}

pub(crate) fn inner_symbol(node: &GraphNode, theme: &RenderTheme) -> String {
    match node.circuit() {
        Some(CircuitNode::Element(element)) => build_svg_element_symbol(element.kind, theme),
        Some(CircuitNode::Parallel { .. }) => build_parallel_symbol(theme),
        Some(CircuitNode::Series { .. }) => build_series_symbol(theme),
        None => String::new(),
    }
}

pub(crate) fn element_attrs(node: &GraphNode) -> (String, String, String) {
    match node.circuit().and_then(CircuitNode::as_element) {
        Some(element) => {
            let label = element.name();
            (
                format!(" data-element-id=\"{label}\""),
                format!(" data-kind=\"{}\"", element.kind.code()),
                label,
            )
        }
        None => (String::new(), String::new(), String::new()),
    }
}

/// `R=50,τ=0.001`: parameter values with their short labels.
pub fn format_param_label(element: &crate::domain::CircuitElement, params: &[f64]) -> String {
    params
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{}={}", param_short_label(element.kind, i), n(*v)))
        .collect::<Vec<_>>()
        .join(",")
}

struct NodeFlags {
    selected: bool,
    invalid: bool,
    show_params: bool,
    preview: bool,
    show_labels: bool,
}

fn build_node(node: &GraphNode, graph: &EditableGraph, theme: &RenderTheme, flags: &NodeFlags) -> String {
    let (x, y, w, h) = (node.visual_x, node.visual_y, node.width, node.height);
    if draws_as_junction(node) {
        let hub = graph.junction_hub(node);
        return format!(
            "<g id=\"{id}\" class=\"circuit-junction\" data-node-id=\"{id}\">\n      <circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"{}\" />\n    </g>",
            n(hub.x),
            n(hub.y),
            theme.colors.stroke,
            id = node.node_id
        );
    }
    let inner = inner_symbol(node, theme);
    let (element_attr, kind_attr, label) = element_attrs(node);
    let error_class = if flags.invalid { " node-error" } else { "" };
    let param_label = match node.circuit().and_then(CircuitNode::as_element) {
        Some(element) if flags.show_params => element
            .params
            .as_ref()
            .filter(|p| !p.is_empty())
            .map(|p| format_param_label(element, p))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let label_text = if !flags.show_labels {
        String::new()
    } else if param_label.is_empty() {
        label
    } else {
        param_label
    };
    let label_markup = if label_text.is_empty() {
        String::new()
    } else {
        format!(
            "<text class=\"node-label\" x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"{}\" font-family=\"{}\" fill=\"{}\">{label_text}</text>",
            n(w / 2.0),
            n(h + 14.0),
            n(theme.font_size),
            theme.font_family,
            theme.colors.text
        )
    };
    let head = format!(
        "\n    <g id=\"{id}\" transform=\"translate({}, {})\" class=\"circuit-node{error_class}\" data-node-id=\"{id}\"{element_attr}{kind_attr}>",
        n(x),
        n(y),
        id = node.node_id
    );
    let symbol = format!(
        "\n      <svg width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n        {inner}\n      </svg>\n      {label_markup}\n    </g>\n  ",
        n(w),
        n(h),
        n(theme.element_width),
        n(theme.element_height)
    );
    if flags.preview {
        return format!("{head}{symbol}");
    }
    let selection_stroke = if flags.invalid {
        theme.colors.error.as_str()
    } else if flags.selected {
        theme.colors.highlight.as_str()
    } else {
        "transparent"
    };
    let selection_width = if flags.selected || flags.invalid {
        theme.stroke_width * 2.0
    } else {
        0.0
    };
    format!(
        "{head}\n      <rect class=\"node-hit\" x=\"-4\" y=\"-4\" width=\"{}\" height=\"{}\" fill=\"transparent\" />\n      <rect class=\"node-bg\" x=\"-2\" y=\"-2\" width=\"{}\" height=\"{}\"\n        fill=\"none\" stroke=\"{selection_stroke}\" stroke-width=\"{}\"\n        rx=\"6\" vector-effect=\"non-scaling-stroke\" />{symbol}",
        n(w + 8.0),
        n(h + 22.0),
        n(w + 4.0),
        n(h + 4.0),
        n(selection_width)
    )
}

fn build_connection(conn: &Connection, graph: &EditableGraph, theme: &RenderTheme, style: ConnectionStyle) -> String {
    let Some((from, to)) = connection_endpoints(conn, graph) else {
        return String::new();
    };
    format!(
        "<path d=\"{}\" stroke=\"var(--ce-stroke, {})\" stroke-width=\"{}\" fill=\"none\" class=\"circuit-connection\" vector-effect=\"non-scaling-stroke\" data-from=\"{}\" data-to=\"{}\" />",
        connection_path(from, to, style),
        theme.colors.stroke,
        n(theme.stroke_width),
        conn.from_node_id,
        conn.to_node_id
    )
}

/// The wire and node markup of a graph (`buildCircuitLayers`).
pub fn build_circuit_layers(graph: &EditableGraph, options: &SvgRenderOptions) -> CircuitLayers {
    let default_theme = RenderTheme::default_theme();
    let theme = options.theme.as_ref().unwrap_or(&default_theme);
    let nodes: String = graph
        .nodes()
        .iter()
        .map(|node| {
            let invalid = node
                .element_name()
                .is_some_and(|name| options.invalid_element_ids.contains(&name));
            let flags = NodeFlags {
                selected: options.selected_node_ids.contains(&node.node_id),
                invalid,
                show_params: options.show_params,
                preview: options.preview,
                show_labels: options.show_labels,
            };
            build_node(node, graph, theme, &flags)
        })
        .collect();
    let connections: String = graph
        .connections
        .iter()
        .map(|conn| build_connection(conn, graph, theme, options.connection_style))
        .collect();
    CircuitLayers { connections, nodes }
}

/// The editor or preview SVG of a graph (`renderCircuit`).
pub fn render_circuit(graph: &EditableGraph, options: &SvgRenderOptions) -> String {
    let default_theme = RenderTheme::default_theme();
    let theme = options.theme.as_ref().unwrap_or(&default_theme);
    let width = options.width.clone().unwrap_or_else(SvgLength::percent);
    let height = match (&options.height, options.preview) {
        (Some(h), _) => Some(h.clone()),
        (None, true) => None,
        (None, false) => Some(SvgLength::percent()),
    };
    let view_box = options
        .view_box
        .as_ref()
        .map(|vb| format!(" viewBox=\"{vb}\""))
        .unwrap_or_default();
    let size = format!(
        "{}{}",
        SvgLength::attr("width", Some(&width)),
        SvgLength::attr("height", height.as_ref())
    );
    let layers = build_circuit_layers(graph, options);
    if options.preview {
        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"{size}{view_box} class=\"circuit-preview\" overflow=\"visible\" fill=\"none\">\n  <g id=\"content-layer\">\n    <g id=\"connections\">{}</g>\n    <g id=\"nodes\">{}</g>\n  </g>\n</svg>",
            layers.connections, layers.nodes
        );
    }
    let hl = &theme.colors.highlight;
    let sw = n(theme.stroke_width);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"{size}{view_box} class=\"circuit-editor\" overflow=\"visible\">\n  <style>\n    .circuit-node {{ cursor: pointer; }}\n    .circuit-node:hover .node-bg {{ stroke: {hl}; stroke-width: calc(var(--ce-stroke-width, {sw}) * 1.25); }}\n    .circuit-connection {{ transition: stroke 0.15s; }}\n    .circuit-connection:hover {{ stroke: {hl}; stroke-width: calc(var(--ce-stroke-width, {sw}) * 1.25); }}\n    .circuit-junction {{ pointer-events: none; }}\n    .node-error .node-bg {{ stroke: {}; stroke-width: calc(var(--ce-stroke-width, {sw}) * 1.25); }}\n  </style>\n  <g id=\"viewport\">\n    <g id=\"content-layer\">\n      <g id=\"connections\">{}</g>\n      <g id=\"nodes\">{}</g>\n    </g>\n  </g>\n</svg>",
        theme.colors.error, layers.connections, layers.nodes
    )
}

/// `renderCircuit` sized to a viewport unless the options set a size (`extractSvgString`).
pub fn extract_svg_string(
    graph: &EditableGraph,
    viewport: &crate::domain::ViewportState,
    options: &SvgRenderOptions,
) -> String {
    let mut options = options.clone();
    options.width = options.width.or(Some(SvgLength::Number(viewport.width)));
    options.height = options.height.or(Some(SvgLength::Number(viewport.height)));
    render_circuit(graph, &options)
}

/// Element names with missing or out-of-range parameters (`collectInvalidElementIds`).
pub fn collect_invalid_element_ids(ast: &CircuitNode, external: Option<&[f64]>) -> HashSet<String> {
    let mut invalid: HashSet<String> = resolve_circuit_params(ast, external)
        .missing()
        .iter()
        .map(|m| format!("{}{}", m.kind.code(), m.id))
        .collect();
    for element in ast.elements() {
        if let Some(params) = &element.params
            && invalid_parameter_reason(element.kind, params).is_some()
        {
            invalid.insert(element.name());
        }
    }
    invalid
}

/// Lays out a DSL string and renders it fitted to its content (`renderDslToSvg`).
/// Returns `None` when the DSL does not parse.
pub fn render_dsl_to_svg(dsl: &str, options: &SvgRenderOptions) -> Option<String> {
    let ast = parse_boukamp(dsl).ok()?;
    let graph = build_layout(&ast);
    let default_theme = RenderTheme::default_theme();
    let theme = options.theme.as_ref().unwrap_or(&default_theme);
    let label_pad = if options.show_labels {
        theme.font_size + 8.0
    } else {
        0.0
    };
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for node in graph.nodes() {
        let pad = if options.show_labels && node.element_name().is_some() {
            label_pad
        } else {
            0.0
        };
        min_x = min_x.min(node.visual_x);
        min_y = min_y.min(node.visual_y);
        max_x = max_x.max(node.visual_x + node.width);
        max_y = max_y.max(node.visual_y + node.height + pad);
    }
    if graph.is_empty() {
        (min_x, min_y, max_x, max_y) = (0.0, 0.0, 100.0, 100.0);
    }
    let padding = if options.preview { 16.0 } else { 10.0 };
    let view_box = format!(
        "{} {} {} {}",
        n(min_x - padding),
        n(min_y - padding),
        n((max_x - min_x) + padding * 2.0),
        n((max_y - min_y) + padding * 2.0)
    );
    let mut options = options.clone();
    options.view_box = Some(view_box);
    Some(render_circuit(&graph, &options))
}

/// Options of [`render_dsl_preview_svg`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DslPreviewOptions {
    /// Theme; `None` takes the theme of `theme_mode`.
    pub theme: Option<RenderTheme>,
    /// Light (default) or dark.
    pub theme_mode: ThemeMode,
    /// Per-kind colours (default) or one colour.
    pub color_mode: SymbolColorMode,
    /// Wire routing.
    pub connection_style: ConnectionStyle,
    /// Accepted for compatibility; no grid is drawn.
    pub show_grid: bool,
    /// Hide labels when `Some(false)`.
    pub show_labels: Option<bool>,
    /// Label with parameter values.
    pub show_params: bool,
    /// Root width; `None` is `100%`.
    pub width: Option<SvgLength>,
    /// Ignored, as in the reference library: previews size by width only.
    pub height: Option<SvgLength>,
}

/// A standalone themed SVG of a DSL string (`renderDslPreviewSvg`); `None` when it does
/// not parse.
pub fn render_dsl_preview_svg(dsl: &str, options: &DslPreviewOptions) -> Option<String> {
    let theme = options
        .theme
        .clone()
        .unwrap_or_else(|| RenderTheme::for_mode(options.theme_mode));
    let svg = render_dsl_to_svg(
        dsl,
        &SvgRenderOptions {
            theme: Some(theme.clone()),
            preview: true,
            connection_style: options.connection_style,
            show_grid: options.show_grid,
            show_labels: options.show_labels.unwrap_or(true),
            show_params: options.show_params,
            width: Some(options.width.clone().unwrap_or_else(SvgLength::percent)),
            ..SvgRenderOptions::default()
        },
    )?;
    Some(export_preview_svg_with_styles(
        &svg,
        &theme,
        ThemeCssOptions {
            color_mode: options.color_mode,
            theme_mode: options.theme_mode,
        },
    ))
}

/// Inserts a `<style>` block before the first `</svg>`.
///
/// The first `</svg>` closes the first node's nested symbol, so the block lands inside
/// it; this matches the reference output byte for byte and browsers apply it the same.
fn insert_style(svg: &str, css: &str) -> String {
    svg.replacen("</svg>", &format!("<style>{css}</style></svg>"), 1)
}

/// Embeds the editor CSS (`exportSvgWithStyles`).
pub fn export_svg_with_styles(svg: &str, theme: &RenderTheme, options: ThemeCssOptions) -> String {
    insert_style(svg, &build_theme_css(theme, options))
}

/// Embeds the preview CSS (`exportPreviewSvgWithStyles`).
pub fn export_preview_svg_with_styles(svg: &str, theme: &RenderTheme, options: ThemeCssOptions) -> String {
    insert_style(svg, &build_preview_theme_css(theme, options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_goes_before_the_first_closing_svg() {
        let out = insert_style("<svg><svg></svg></svg>", "x");
        assert_eq!(out, "<svg><svg><style>x</style></svg></svg>");
    }
}
