//! Validation issues and diagnostics.

use serde::{Deserialize, Serialize};

/// Error or warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Blocks simulation or export.
    Error,
    /// Advisory.
    Warning,
}

/// What an issue is about. The serialized names match the reference library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IssueKind {
    /// An element id appears more than once.
    DuplicateId,
    /// An element code is not known.
    UnknownCode,
    /// Parentheses do not balance.
    MismatchedParens,
    /// The circuit has no elements.
    EmptyCircuit,
    /// A parallel group has no branches.
    EmptyParallel,
    /// A series group has no children.
    EmptySeries,
    /// A parallel group has a single branch.
    SingleBranchParallel,
    /// An element is not connected.
    DanglingElement,
    /// The number of parameters is wrong.
    ParameterCount,
    /// Parameters have no value.
    MissingParams,
    /// Parameter values are outside their physical range.
    InvalidParameters,
    /// A syntax error (the kebab-case name of the enum).
    SyntaxError,
    /// A syntax error as the parser adapter reports it (`syntax`).
    Syntax,
    /// No element conducts at DC.
    NoDcPath,
    /// Conflicting reactive elements.
    ConflictingReactive,
    /// Only reactive or diffusion elements.
    PurelyReactive,
    /// A Warburg element in parallel with an inductor.
    WarburgInductorParallel,
    /// The circuit is a single element.
    SingleElementCircuit,
}

/// One validation finding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    /// Error or warning (`type` in JSON).
    #[serde(rename = "type")]
    pub severity: Severity,
    /// What the issue is about.
    pub kind: IssueKind,
    /// Human-readable message.
    pub message: String,
    /// Offset in the DSL, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<usize>,
    /// The element code, for element issues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_kind: Option<String>,
    /// The element id, for element issues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_id: Option<u64>,
    /// Structural path such as `root.series[1].parallel[0]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl ValidationIssue {
    /// An error with only a kind and a message.
    pub fn error(kind: IssueKind, message: impl Into<String>) -> Self {
        ValidationIssue {
            severity: Severity::Error,
            kind,
            message: message.into(),
            position: None,
            element_kind: None,
            element_id: None,
            path: None,
        }
    }

    /// A warning with only a kind and a message.
    pub fn warning(kind: IssueKind, message: impl Into<String>) -> Self {
        ValidationIssue {
            severity: Severity::Warning,
            ..ValidationIssue::error(kind, message)
        }
    }

    /// Whether this is an error.
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// `formatIssue`: `✖ [kind] at path: message`.
    pub fn format(&self) -> String {
        let prefix = if self.is_error() { "✖" } else { "⚠" };
        let path = self.path.as_ref().map(|path| format!(" at {path}")).unwrap_or_default();
        let kind = serde_json::to_value(self.kind)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default();
        format!("{prefix} [{kind}]{path}: {}", self.message)
    }
}

/// The issues of one validation run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationResult {
    /// All issues in discovery order.
    pub issues: Vec<ValidationIssue>,
    /// Whether any issue is an error.
    pub has_errors: bool,
    /// Whether any issue is a warning.
    pub has_warnings: bool,
}

impl ValidationResult {
    /// A result from its issues, with the flags derived.
    pub fn from_issues(issues: Vec<ValidationIssue>) -> Self {
        let has_errors = issues.iter().any(|issue| issue.severity == Severity::Error);
        let has_warnings = issues.iter().any(|issue| issue.severity == Severity::Warning);
        ValidationResult {
            issues,
            has_errors,
            has_warnings,
        }
    }

    /// Concatenates several results.
    pub fn merge(results: impl IntoIterator<Item = ValidationResult>) -> Self {
        ValidationResult::from_issues(results.into_iter().flat_map(|result| result.issues).collect())
    }
}

/// An error issue anchored to a range of the DSL.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// Process-unique id (`diag-N`).
    pub id: String,
    /// The issue.
    pub issue: ValidationIssue,
    /// The element name (`R0`), when the issue names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    /// First offset.
    pub start_offset: usize,
    /// One past the last offset.
    pub end_offset: usize,
}

/// Only the errors.
pub fn filter_errors(diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.issue.severity == Severity::Error)
        .cloned()
        .collect()
}

/// Only the warnings.
pub fn filter_warnings(diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.issue.severity == Severity::Warning)
        .cloned()
        .collect()
}
