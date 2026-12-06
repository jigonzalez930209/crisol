//! Circuit validation, aligned with velo-spectroz-circuits.

use std::collections::HashMap;

use super::physical::invalid_parameter_reason;
use super::registry::ElementRegistry;
use crate::domain::{CircuitNode, ElementKind, IssueKind, Severity, ValidationIssue, ValidationResult};

/// How much to check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ValidateMode {
    /// Every check, for simulation and export.
    #[default]
    Full,
    /// Skips the topology scans (DC path, reactive conflicts) while typing.
    Editor,
}

/// Validation options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ValidateOptions {
    /// Promote warnings to errors.
    pub strict: bool,
    /// Full or editor checks.
    pub mode: ValidateMode,
}

impl ValidateOptions {
    /// Strict, full checks.
    pub fn strict() -> Self {
        ValidateOptions {
            strict: true,
            mode: ValidateMode::Full,
        }
    }

    /// Lenient editor checks.
    pub fn editor() -> Self {
        ValidateOptions {
            strict: false,
            mode: ValidateMode::Editor,
        }
    }
}

/// Validates a circuit with the default options.
pub fn validate(ast: &CircuitNode) -> ValidationResult {
    validate_with(ast, ValidateOptions::default())
}

/// Validates structure, ids, parameters and, in full mode, topology.
pub fn validate_with(ast: &CircuitNode, options: ValidateOptions) -> ValidationResult {
    let mut issues = Vec::new();
    let element_count = ast.elements().len();
    if element_count == 0 {
        issues.push(ValidationIssue::error(
            IssueKind::EmptyCircuit,
            "Circuit has no elements. Add at least one element (R, C, L, Q, W, Ws, Wo, G, Pdw, CC, HN).",
        ));
        return build_result(issues, options.strict);
    }
    if element_count == 1 && matches!(ast, CircuitNode::Element(_)) {
        issues.push(ValidationIssue::warning(
            IssueKind::SingleElementCircuit,
            "Circuit consists of a single element. Consider adding more elements for a meaningful circuit.",
        ));
    }
    validate_structure(ast, &mut issues, "root");
    validate_duplicate_ids(ast, &mut issues);
    validate_element_parameters(ast, &mut issues);
    if options.mode != ValidateMode::Editor {
        validate_dc_path(ast, &mut issues);
        validate_conflicting_reactive(ast, &mut issues);
    }
    build_result(issues, options.strict)
}

/// Validates the circuit plus a flat parameter vector against the physical ranges.
pub fn validate_parameter_values(ast: &CircuitNode, params: &[f64], options: ValidateOptions) -> ValidationResult {
    let registry = ElementRegistry::from_circuit(ast);
    let mut issues = validate_with(ast, options).issues;
    if params.len() != registry.total_params() {
        issues.push(ValidationIssue::error(
            IssueKind::ParameterCount,
            format!(
                "Parameter count mismatch: expected {}, found {}.",
                registry.total_params(),
                params.len()
            ),
        ));
        return build_result(issues, options.strict);
    }
    for entry in registry.entries() {
        let slice = params
            .get(entry.param_offset..entry.param_offset + entry.n_params)
            .unwrap_or(&[]);
        if let Some(reason) = invalid_parameter_reason(entry.kind, slice) {
            issues.push(ValidationIssue {
                element_kind: Some(entry.kind.code().to_owned()),
                element_id: Some(entry.id),
                ..ValidationIssue::error(
                    IssueKind::InvalidParameters,
                    format!(
                        "Invalid parameters for {} ({}{}): {reason}.",
                        entry.kind.label(),
                        entry.kind.code(),
                        entry.id
                    ),
                )
            });
        }
    }
    build_result(issues, options.strict)
}

/// Promotes every warning to an error.
pub fn apply_strict_mode(result: &ValidationResult) -> ValidationResult {
    build_result(result.issues.clone(), true)
}

fn validate_structure(node: &CircuitNode, issues: &mut Vec<ValidationIssue>, path: &str) {
    match node {
        CircuitNode::Element(_) => {}
        CircuitNode::Series { children } => {
            if children.is_empty() {
                issues.push(ValidationIssue {
                    path: Some(path.to_owned()),
                    ..ValidationIssue::error(
                        IssueKind::EmptySeries,
                        format!("Empty series group at {path}. Series must contain at least one element."),
                    )
                });
                return;
            }
            for (i, child) in children.iter().enumerate() {
                validate_structure(child, issues, &format!("{path}.series[{i}]"));
            }
        }
        CircuitNode::Parallel { children } => {
            if children.is_empty() {
                issues.push(ValidationIssue {
                    path: Some(path.to_owned()),
                    ..ValidationIssue::error(
                        IssueKind::EmptyParallel,
                        format!("Empty parallel group at {path}. Parallel must contain at least 2 branches."),
                    )
                });
                return;
            }
            if children.len() == 1 {
                issues.push(ValidationIssue {
                    path: Some(path.to_owned()),
                    ..ValidationIssue::error(
                        IssueKind::SingleBranchParallel,
                        format!("Parallel group at {path} has only 1 branch. Parallel requires at least 2 branches."),
                    )
                });
            }
            for (i, child) in children.iter().enumerate() {
                validate_structure(child, issues, &format!("{path}.parallel[{i}]"));
            }
        }
    }
}

fn validate_element_parameters(ast: &CircuitNode, issues: &mut Vec<ValidationIssue>) {
    for element in ast.elements() {
        let Some(params) = &element.params else { continue };
        let expected = element.kind.n_params();
        let tag = |issue: ValidationIssue| ValidationIssue {
            element_kind: Some(element.kind.code().to_owned()),
            element_id: Some(element.id),
            ..issue
        };
        if params.len() != expected {
            issues.push(tag(ValidationIssue::error(
                IssueKind::ParameterCount,
                format!(
                    "Element {} expects {expected} parameter(s), found {}.",
                    element.name(),
                    params.len()
                ),
            )));
            continue;
        }
        if let Some(reason) = invalid_parameter_reason(element.kind, params) {
            issues.push(tag(ValidationIssue::error(
                IssueKind::InvalidParameters,
                format!("Invalid parameters for {}: {reason}.", element.kind.label()),
            )));
        }
    }
}

fn validate_duplicate_ids(ast: &CircuitNode, issues: &mut Vec<ValidationIssue>) {
    let mut seen: HashMap<(ElementKind, u64), usize> = HashMap::new();
    for element in ast.elements() {
        let count = seen.entry((element.kind, element.id)).or_default();
        *count += 1;
        if *count == 2 {
            issues.push(ValidationIssue {
                element_kind: Some(element.kind.code().to_owned()),
                element_id: Some(element.id),
                ..ValidationIssue::error(
                    IssueKind::DuplicateId,
                    format!(
                        "Element {} appears more than once. Each element must have a unique identifier.",
                        element.name()
                    ),
                )
            });
        }
    }
}

fn validate_dc_path(ast: &CircuitNode, issues: &mut Vec<ValidationIssue>) {
    let elements = ast.elements();
    let has_resistive = elements.iter().any(|e| e.kind.is_resistive());
    let has_reactive = elements.iter().any(|e| !e.kind.is_resistive());
    if !has_resistive && has_reactive {
        issues.push(ValidationIssue::warning(
            IssueKind::NoDcPath,
            "Circuit has no DC path (R, W, Ws, Wo, CC, or HN). This circuit may be unphysical at DC (ω→0).",
        ));
        issues.push(ValidationIssue::warning(
            IssueKind::PurelyReactive,
            "Circuit contains only reactive or diffusion elements. Consider adding a resistor for physical validity.",
        ));
    }
}

fn validate_conflicting_reactive(ast: &CircuitNode, issues: &mut Vec<ValidationIssue>) {
    ast.traverse(&mut |node, _| {
        let CircuitNode::Parallel { children } = node else {
            return;
        };
        let kinds: Vec<ElementKind> = children.iter().filter_map(|c| c.as_element().map(|e| e.kind)).collect();
        let has_warburg = kinds.iter().any(|k| {
            matches!(
                k,
                ElementKind::WarburgInfinite
                    | ElementKind::WarburgShort
                    | ElementKind::WarburgOpen
                    | ElementKind::ParallelDiffusionWarburg
            )
        });
        if has_warburg && kinds.contains(&ElementKind::Inductor) {
            issues.push(ValidationIssue::warning(
                IssueKind::WarburgInductorParallel,
                "Warburg element in parallel with inductor may produce non-physical impedance behavior.",
            ));
        }
    });
}

fn build_result(issues: Vec<ValidationIssue>, strict: bool) -> ValidationResult {
    let issues = if strict {
        issues
            .into_iter()
            .map(|issue| match issue.severity {
                Severity::Warning => ValidationIssue {
                    position: issue.position,
                    path: issue.path,
                    ..ValidationIssue::error(IssueKind::InvalidParameters, issue.message)
                },
                Severity::Error => issue,
            })
            .collect()
    } else {
        issues
    };
    ValidationResult::from_issues(issues)
}
