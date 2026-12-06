//! Structured equation-chip model built from [`CircuitNode`] (`dsl-equation-editor.ts`).

use crate::domain::{CircuitNode, ElementKind};

/// A single visual chip in the equation-chip DSL editor.
#[derive(Clone, Debug, PartialEq)]
pub enum EquationChip {
    /// Circuit element chip with its ID, kind, and parameter values.
    Element {
        /// Element name (e.g., `"R0"`).
        id: String,
        /// Element kind.
        kind: ElementKind,
        /// Parameter values (empty if unspecified).
        params: Vec<f64>,
    },
    /// Series operator (`—`).
    SeriesOp,
    /// Parallel group opening (`p(`).
    ParallelOpen,
    /// Parallel branch separator (`,`).
    ParallelComma,
    /// Parallel group closing (`)`).
    ParallelClose,
}

/// Flatten a [`CircuitNode`] AST into a linear sequence of [`EquationChip`]s.
pub fn build_equation_chips(ast: &CircuitNode) -> Vec<EquationChip> {
    let mut chips = Vec::new();
    collect_chips(ast, &mut chips);
    chips
}

fn collect_chips(node: &CircuitNode, out: &mut Vec<EquationChip>) {
    match node {
        CircuitNode::Element(elem) => {
            out.push(EquationChip::Element {
                id: elem.name(),
                kind: elem.kind,
                params: elem.params.clone().unwrap_or_default(),
            });
        }
        CircuitNode::Series { children } => {
            for (idx, child) in children.iter().enumerate() {
                if idx > 0 {
                    out.push(EquationChip::SeriesOp);
                }
                collect_chips(child, out);
            }
        }
        CircuitNode::Parallel { children } => {
            out.push(EquationChip::ParallelOpen);
            for (idx, child) in children.iter().enumerate() {
                if idx > 0 {
                    out.push(EquationChip::ParallelComma);
                }
                collect_chips(child, out);
            }
            out.push(EquationChip::ParallelClose);
        }
    }
}
