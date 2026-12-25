//! A Boukamp DSL circuit editor for crisol.
//!
//! `crisol-circuit` is the Rust port of the velo-circuit TypeScript library: the same
//! DSL, validation, layout, symbols, and SVG output, byte for byte, for the equivalent
//! circuits used in electrochemical impedance spectroscopy (EIS).
//!
//! - [`domain`]: the AST, the eleven element kinds, validation issues, graph, and storage.
//! - [`parser`]: lexer, parser, serializer, validation, parameter resolution, and lint.
//! - [`layout`]: places a circuit on the canvas.
//! - [`render`]: symbols, themes, and the static and editor SVG renderers.
//! - [`export`]: download helpers.
//!
//! ```
//! use crisol_circuit::{parse_boukamp, serialize_with, SerializeOptions};
//!
//! let ast = parse_boukamp("R0{50}-p(R1{200},Q1{5e-5,0.82})").expect("valid DSL");
//! assert_eq!(serialize_with(&ast, SerializeOptions::with_params()), "R0{50}-p(R1{200},Q1{5.0000e-5,0.82})");
//! ```
//!
//! The crate versions independently of the crisol UI line.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod domain;
pub mod dsl_editor;
pub mod editor;
pub mod export;
pub mod grid;
pub mod js;
pub mod layout;
pub mod parser;
pub mod render;
#[cfg(feature = "egui")]
pub mod ui;
pub mod units;

pub use domain::{CircuitElement, CircuitNode, EditableGraph, ElementKind, ValidationIssue, ValidationResult};
pub use export::{
    DownloadCircuitSvgOptions, build_download_circuit_svg, sanitize_dsl_filename, serialize_ast_for_export,
    standalone_svg,
};
pub use layout::{LayoutBounds, LayoutOptions, build_layout, build_layout_with, compute_bounds};
pub use parser::{
    DslError, ParamFormat, SerializeOptions, ValidateOptions, lint_dsl_document, parse_boukamp, serialize,
    serialize_with, validate, validate_with,
};
pub use render::{
    DslPreviewOptions, RenderTheme, SvgRenderOptions, ThemeMode, render_circuit, render_dsl_preview_svg,
    render_dsl_to_svg,
};

/// The version of the velo-circuit release this crate reproduces.
pub const REFERENCE_VERSION: &str = "1.3.0";
