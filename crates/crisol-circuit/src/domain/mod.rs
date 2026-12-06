//! The circuit model: AST, element catalog, validation issues, graph, and storage.

pub mod circuit;
pub mod document;
pub mod graph;
pub mod persistence;
pub mod validation;

pub use circuit::{CircuitElement, CircuitNode, ElementKind, ElementKindDef, ParamDef, Span, UnknownElementCode};
pub use document::{CircuitGridRow, ViewMode, ViewportState};
pub use graph::{Bounds, Connection, EditableGraph, GraphNode, NodeContent, Point, Port, PortSide};
pub use persistence::{
    CircuitMetadata, SerializedCircuit, SerializedCircuitNode, circuit_from_json, circuit_to_json, deserialize_circuit,
    serialize_circuit,
};
pub use validation::{
    Diagnostic, IssueKind, Severity, ValidationIssue, ValidationResult, filter_errors, filter_warnings,
};

/// The short label of parameter `index` of `kind` (`Q₀`), or `p{index}` past the end.
pub fn param_short_label(kind: ElementKind, index: usize) -> String {
    kind.def()
        .params
        .get(index)
        .map(|def| def.short.to_owned())
        .unwrap_or_else(|| format!("p{index}"))
}

/// The full title of parameter `index` of `kind`, or `Parameter {index + 1}` past the end.
pub fn param_title(kind: ElementKind, index: usize) -> String {
    kind.def()
        .params
        .get(index)
        .map(|def| def.title.to_owned())
        .unwrap_or_else(|| format!("Parameter {}", index + 1))
}

/// Escapes `&`, `"`, and `<` for an HTML attribute (`escapeHtmlAttr`).
pub fn escape_html_attr(value: &str) -> String {
    value.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}
