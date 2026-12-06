//! Parameter resolution: DSL values, then editor values, then an external vector.

use serde::{Deserialize, Serialize};

use super::registry::ElementRegistry;
use crate::domain::{CircuitElement, CircuitNode, ElementKind, param_short_label};

/// Where a resolved value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParamSource {
    /// Inline in the DSL.
    Dsl,
    /// Set in the visual editor.
    Ast,
    /// The caller's vector.
    External,
}

/// An element with unresolved parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingElementParams {
    /// Element kind.
    pub kind: ElementKind,
    /// Element id.
    pub id: u64,
    /// Parameter offset.
    pub param_offset: usize,
    /// Short labels of the missing parameters.
    pub missing_labels: Vec<String>,
}

/// The flat vector with sources, or the elements that are missing values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ResolveParamsResult {
    /// Every value resolved.
    Resolved {
        /// Always true.
        ok: bool,
        /// The flat vector.
        params: Vec<f64>,
        /// The source of each value.
        sources: Vec<ParamSource>,
    },
    /// Some values missing.
    Missing {
        /// Always false.
        ok: bool,
        /// The incomplete elements.
        missing: Vec<MissingElementParams>,
    },
}

impl ResolveParamsResult {
    /// Whether every value resolved.
    pub fn is_ok(&self) -> bool {
        matches!(self, ResolveParamsResult::Resolved { .. })
    }

    /// The incomplete elements (empty when resolved).
    pub fn missing(&self) -> &[MissingElementParams] {
        match self {
            ResolveParamsResult::Missing { missing, .. } => missing,
            ResolveParamsResult::Resolved { .. } => &[],
        }
    }
}

fn slot_value(element: &CircuitElement, index: usize, external: Option<&[f64]>) -> Option<(f64, ParamSource)> {
    let finite = |v: Option<f64>| v.filter(|v| v.is_finite());
    if let Some(v) = finite(element.embedded.as_ref().and_then(|e| e.get(index).copied().flatten())) {
        return Some((v, ParamSource::Dsl));
    }
    if let Some(v) = finite(element.params.as_ref().and_then(|p| p.get(index).copied())) {
        return Some((v, ParamSource::Ast));
    }
    finite(external.and_then(|e| e.get(element.param_offset + index).copied())).map(|v| (v, ParamSource::External))
}

/// Resolves the flat parameter vector (`resolveCircuitParams`).
pub fn resolve_circuit_params(ast: &CircuitNode, external: Option<&[f64]>) -> ResolveParamsResult {
    let total = ElementRegistry::from_circuit(ast).total_params();
    let mut params = vec![f64::NAN; total];
    let mut sources = vec![ParamSource::External; total];
    let mut missing = Vec::new();
    for element in ast.elements() {
        let mut labels = Vec::new();
        for i in 0..element.kind.n_params() {
            match slot_value(element, i, external) {
                Some((value, source)) => {
                    let global = element.param_offset + i;
                    if let Some(slot) = params.get_mut(global) {
                        *slot = value;
                    }
                    if let Some(slot) = sources.get_mut(global) {
                        *slot = source;
                    }
                }
                None => labels.push(param_short_label(element.kind, i)),
            }
        }
        if !labels.is_empty() {
            missing.push(MissingElementParams {
                kind: element.kind,
                id: element.id,
                param_offset: element.param_offset,
                missing_labels: labels,
            });
        }
    }
    if missing.is_empty() {
        ResolveParamsResult::Resolved {
            ok: true,
            params,
            sources,
        }
    } else {
        ResolveParamsResult::Missing { ok: false, missing }
    }
}

/// `R1: missing R; Q2: missing Q₀, n`.
pub fn format_missing_params(missing: &[MissingElementParams]) -> String {
    missing
        .iter()
        .map(|m| format!("{}{}: missing {}", m.kind.code(), m.id, m.missing_labels.join(", ")))
        .collect::<Vec<_>>()
        .join("; ")
}
