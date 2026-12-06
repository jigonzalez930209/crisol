//! Diagnostics anchored to DSL ranges, and the editor lint passes.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use super::lexer::DslError;
use super::parse::parse_boukamp;
use super::resolve::{MissingElementParams, resolve_circuit_params};
use super::validate::{ValidateOptions, validate, validate_with};
use crate::domain::{CircuitNode, Diagnostic, IssueKind, Span, ValidationIssue, ValidationResult};
use crate::js;

static DIAG_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_diag_id() -> String {
    format!("diag-{}", DIAG_COUNTER.fetch_add(1, Ordering::Relaxed) + 1)
}

/// One `missing-params` error per incomplete element.
pub fn missing_to_issues(missing: &[MissingElementParams]) -> Vec<ValidationIssue> {
    missing
        .iter()
        .map(|m| ValidationIssue {
            element_kind: Some(m.kind.code().to_owned()),
            element_id: Some(m.id),
            ..ValidationIssue::error(
                IssueKind::MissingParams,
                format!("{}{}: missing {}", m.kind.code(), m.id, m.missing_labels.join(", ")),
            )
        })
        .collect()
}

/// The span of the last element named `name` (such as `R0`).
fn find_element_span(ast: &CircuitNode, name: &str) -> Option<Span> {
    ast.elements()
        .into_iter()
        .filter(|e| e.name() == name)
        .filter_map(|e| e.span)
        .next_back()
}

/// Anchors the error issues to DSL ranges; warnings are dropped.
pub fn issues_to_diagnostics(ast: &CircuitNode, issues: &[ValidationIssue]) -> Vec<Diagnostic> {
    issues
        .iter()
        .filter(|issue| issue.is_error())
        .map(|issue| {
            let mut start = issue.position.unwrap_or(0);
            let mut end = start + 1;
            let mut node_id = None;
            if let (Some(kind), Some(id)) = (&issue.element_kind, issue.element_id) {
                let name = format!("{kind}{id}");
                if let Some(span) = find_element_span(ast, &name) {
                    start = span.start;
                    end = span.end;
                }
                node_id = Some(name);
            }
            Diagnostic {
                id: next_diag_id(),
                issue: issue.clone(),
                node_id,
                start_offset: start,
                end_offset: end,
            }
        })
        .collect()
}

/// Validation plus missing parameters, with diagnostics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AstDiagnostics {
    /// All issues.
    pub issues: Vec<ValidationIssue>,
    /// The error issues anchored to ranges.
    pub diagnostics: Vec<Diagnostic>,
    /// Whether any issue is an error.
    pub has_errors: bool,
    /// Whether any issue is a warning.
    pub has_warnings: bool,
}

impl AstDiagnostics {
    /// The issues as a validation result.
    pub fn result(&self) -> ValidationResult {
        ValidationResult::from_issues(self.issues.clone())
    }
}

/// Full validation plus missing-parameter errors (`buildAstDiagnostics`).
pub fn build_ast_diagnostics(ast: &CircuitNode, external: Option<&[f64]>) -> AstDiagnostics {
    let mut issues = validate(ast).issues;
    issues.extend(missing_to_issues(resolve_circuit_params(ast, external).missing()));
    let diagnostics = issues_to_diagnostics(ast, &issues);
    let result = ValidationResult::from_issues(issues);
    AstDiagnostics {
        issues: result.issues,
        diagnostics,
        has_errors: result.has_errors,
        has_warnings: result.has_warnings,
    }
}

/// An error range for the DSL editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LintDiagnostic {
    /// First offset (UTF-16 code units).
    pub from: usize,
    /// One past the last offset.
    pub to: usize,
    /// Always `error`.
    pub severity: String,
    /// Message.
    pub message: String,
}

/// The parse and the lint diagnostics of one document snapshot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LintResult {
    /// `None` for blank text.
    pub parse: Option<Result<CircuitNode, DslError>>,
    /// Diagnostics.
    pub diagnostics: Vec<LintDiagnostic>,
}

/// Fast path: lex and parse errors only.
pub fn lint_parse_errors(text: &str) -> LintResult {
    if js::trim(text).is_empty() {
        return LintResult {
            parse: None,
            diagnostics: Vec::new(),
        };
    }
    match parse_boukamp(text) {
        Err(error) => {
            let from = error.position;
            let diagnostic = LintDiagnostic {
                from,
                to: (from + 1).min(js::utf16_len(text)),
                severity: "error".to_owned(),
                message: error.message.clone(),
            };
            LintResult {
                parse: Some(Err(error)),
                diagnostics: vec![diagnostic],
            }
        }
        Ok(ast) => LintResult {
            parse: Some(Ok(ast)),
            diagnostics: Vec::new(),
        },
    }
}

/// Cold path: missing parameters and light structural checks (no topology scans).
pub fn lint_editor_ast(ast: &CircuitNode) -> Vec<LintDiagnostic> {
    let mut issues = validate_with(ast, ValidateOptions::editor()).issues;
    issues.extend(missing_to_issues(resolve_circuit_params(ast, None).missing()));
    issues_to_diagnostics(ast, &issues)
        .into_iter()
        .map(|d| LintDiagnostic {
            from: d.start_offset,
            to: d.end_offset.max(d.start_offset + 1),
            severity: "error".to_owned(),
            message: d.issue.message,
        })
        .collect()
}

/// The lint the DSL editor shows (`lintDslDocument`): parse errors only.
///
/// The reference library meant to add [`lint_editor_ast`] for a successful parse, but its
/// guard (`'type' in parse`) is also true for every AST, so the editor only ever reports
/// lex and parse errors. This keeps that observable behaviour; call [`lint_editor_ast`]
/// for missing-parameter and structure errors.
pub fn lint_dsl_document(text: &str) -> LintResult {
    lint_parse_errors(text)
}
