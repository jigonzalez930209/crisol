//! The Boukamp DSL: lexer, parser, serializer, validation, and diagnostics.

pub mod adapter;
pub mod diagnostics;
pub mod lexer;
pub mod parse;
pub mod physical;
pub mod registry;
pub mod resolve;
pub mod serializer;
pub mod validate;

pub use adapter::{CircuitParserAdapter, ParseFailure, ParseOutput, StrictOptions};
pub use diagnostics::{
    AstDiagnostics, LintDiagnostic, LintResult, build_ast_diagnostics, issues_to_diagnostics, lint_dsl_document,
    lint_editor_ast, lint_parse_errors, missing_to_issues,
};
pub use lexer::{DslError, DslErrorKind, Token, TokenType, tokenize};
pub use parse::parse_boukamp;
pub use physical::{element_kind_physical_bounds, invalid_parameter_reason};
pub use registry::{ElementRegistry, RegistryEntry, assign_param_offsets, parameter_count};
pub use resolve::{
    MissingElementParams, ParamSource, ResolveParamsResult, format_missing_params, resolve_circuit_params,
};
pub use serializer::{ParamFormat, SerializeOptions, format_param_value, serialize, serialize_with};
pub use validate::{
    ValidateMode, ValidateOptions, apply_strict_mode, validate, validate_parameter_values, validate_with,
};
