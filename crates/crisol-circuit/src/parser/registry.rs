//! The flat parameter vector: element offsets and names.

use serde::{Deserialize, Serialize};

use crate::domain::{CircuitNode, ElementKind, param_short_label};

/// One element's slice of the flat parameter vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    /// Element kind.
    pub kind: ElementKind,
    /// Element id.
    pub id: u64,
    /// First index in the vector.
    pub param_offset: usize,
    /// Number of parameters.
    pub n_params: usize,
}

/// Elements sorted by parameter offset (`ElementRegistry`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementRegistry {
    entries: Vec<RegistryEntry>,
}

impl ElementRegistry {
    /// The registry of a circuit.
    pub fn from_circuit(circuit: &CircuitNode) -> Self {
        let mut entries: Vec<RegistryEntry> = circuit
            .elements()
            .into_iter()
            .map(|element| RegistryEntry {
                kind: element.kind,
                id: element.id,
                param_offset: element.param_offset,
                n_params: element.kind.n_params(),
            })
            .collect();
        // Stable, like `Array.prototype.sort`.
        entries.sort_by_key(|entry| entry.param_offset);
        ElementRegistry { entries }
    }

    /// Entries in offset order.
    pub fn entries(&self) -> &[RegistryEntry] {
        &self.entries
    }

    /// Length of the flat vector: the last entry's offset plus its parameter count.
    pub fn total_params(&self) -> usize {
        self.entries.last().map_or(0, |last| last.param_offset + last.n_params)
    }

    /// Names such as `R0_R`, `Q1_Q₀`, `Q1_n`.
    pub fn param_names(&self) -> Vec<String> {
        self.entries
            .iter()
            .flat_map(|entry| {
                (0..entry.n_params)
                    .map(move |i| format!("{}{}_{}", entry.kind.code(), entry.id, param_short_label(entry.kind, i)))
            })
            .collect()
    }

    /// Every element's `params`, concatenated in parse order (elements without
    /// parameters are skipped).
    pub fn flat_param_vector(&self, ast: &CircuitNode) -> Vec<f64> {
        ast.elements()
            .into_iter()
            .filter_map(|e| e.params.as_ref())
            .flatten()
            .copied()
            .collect()
    }
}

/// Reassigns cumulative parameter offsets in parse order (depth first, left to right).
pub fn assign_param_offsets(ast: &CircuitNode) -> CircuitNode {
    fn walk(node: &CircuitNode, next: &mut usize) -> CircuitNode {
        match node {
            CircuitNode::Element(element) => {
                let mut element = element.clone();
                element.param_offset = *next;
                *next += element.kind.n_params();
                CircuitNode::Element(element)
            }
            CircuitNode::Series { children } => CircuitNode::Series {
                children: children.iter().map(|c| walk(c, next)).collect(),
            },
            CircuitNode::Parallel { children } => CircuitNode::Parallel {
                children: children.iter().map(|c| walk(c, next)).collect(),
            },
        }
    }
    walk(ast, &mut 0)
}

/// Length of the flat parameter vector.
pub fn parameter_count(ast: &CircuitNode) -> usize {
    ElementRegistry::from_circuit(ast).total_params()
}
