//! The parser adapter the editor talks to (`createAdapter`).

use super::diagnostics::build_ast_diagnostics;
use super::lexer::DslError;
use super::parse::parse_boukamp;
use super::registry::ElementRegistry;
use super::serializer::{ParamFormat, SerializeOptions, serialize_with};
use super::validate::{ValidateOptions, validate_parameter_values, validate_with};
use crate::domain::{CircuitNode, Diagnostic, IssueKind, ValidationIssue, ValidationResult};

/// Strictness switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StrictOptions {
    /// Promote warnings to errors.
    pub strict: bool,
    /// Reject parameter edits outside the physical range.
    pub block_invalid_set_value: bool,
    /// Validate parameters on every edit.
    pub validate_params_on_edit: bool,
}

impl Default for StrictOptions {
    fn default() -> Self {
        StrictOptions {
            strict: false,
            block_invalid_set_value: false,
            validate_params_on_edit: true,
        }
    }
}

/// A successful parse.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseOutput {
    /// The circuit.
    pub ast: CircuitNode,
    /// The input text.
    pub dsl: String,
    /// Validation plus missing parameters.
    pub diagnostics: ValidationResult,
    /// The error issues anchored to ranges.
    pub editor_diagnostics: Vec<Diagnostic>,
}

/// A failed parse with its single syntax issue.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseFailure {
    /// The lex or parse error.
    pub error: DslError,
    /// One `syntax` error at the error position.
    pub diagnostics: ValidationResult,
}

/// Parses, serializes, and validates with shared options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CircuitParserAdapter {
    options: StrictOptions,
}

impl CircuitParserAdapter {
    /// An adapter with these options.
    pub fn new(options: StrictOptions) -> Self {
        CircuitParserAdapter { options }
    }

    /// The current options.
    pub fn options(&self) -> StrictOptions {
        self.options
    }

    /// Replaces the options.
    pub fn set_options(&mut self, options: StrictOptions) {
        self.options = options;
    }

    /// Parses and diagnoses a DSL string.
    pub fn parse(&self, dsl: &str) -> Result<ParseOutput, ParseFailure> {
        match parse_boukamp(dsl) {
            Err(error) => {
                let issue = ValidationIssue {
                    position: Some(error.position),
                    ..ValidationIssue::error(IssueKind::Syntax, error.message.clone())
                };
                Err(ParseFailure {
                    error,
                    diagnostics: ValidationResult {
                        issues: vec![issue],
                        has_errors: true,
                        has_warnings: false,
                    },
                })
            }
            Ok(ast) => {
                let built = build_ast_diagnostics(&ast, None);
                Ok(ParseOutput {
                    diagnostics: built.result(),
                    editor_diagnostics: built.diagnostics,
                    ast,
                    dsl: dsl.to_owned(),
                })
            }
        }
    }

    /// Serializes with braces.
    pub fn serialize(&self, ast: &CircuitNode, show_params: bool) -> String {
        serialize_with(
            ast,
            SerializeOptions {
                show_params,
                param_format: ParamFormat::Brace,
            },
        )
    }

    /// Validates, including the editor's parameter values when any element has them.
    pub fn validate(&self, ast: &CircuitNode) -> ValidationResult {
        let options = ValidateOptions {
            strict: self.options.strict,
            ..ValidateOptions::default()
        };
        let flat = ElementRegistry::from_circuit(ast).flat_param_vector(ast);
        if flat.is_empty() {
            validate_with(ast, options)
        } else {
            validate_parameter_values(ast, &flat, options)
        }
    }
}
