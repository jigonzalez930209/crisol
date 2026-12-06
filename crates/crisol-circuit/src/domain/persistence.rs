//! The versioned JSON form (`circuitToJson` / `circuitFromJson`).

use serde::{Deserialize, Serialize};

use super::circuit::{CircuitElement, CircuitNode, ElementKind};
use crate::parser::serialize;

/// Optional metadata stored with a circuit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CircuitMetadata {
    /// Display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Author.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Creation time, milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<f64>,
    /// Modification time, milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<f64>,
}

/// A topology-only AST node (no parameters or spans).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerializedCircuitNode {
    /// `element`, `series`, or `parallel`.
    #[serde(rename = "type")]
    pub node_type: String,
    /// Element code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Element id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    /// Parameter offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param_offset: Option<usize>,
    /// Group children.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<SerializedCircuitNode>>,
}

/// The stored form of a circuit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SerializedCircuit {
    /// Format version (1).
    #[serde(default)]
    pub version: u32,
    /// The DSL without parameters.
    #[serde(default)]
    pub dsl: String,
    /// The topology.
    #[serde(default)]
    pub ast: Option<SerializedCircuitNode>,
    /// Optional metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<CircuitMetadata>,
}

/// Builds the stored form.
pub fn serialize_circuit(ast: &CircuitNode, metadata: Option<CircuitMetadata>) -> SerializedCircuit {
    SerializedCircuit {
        version: 1,
        dsl: serialize(ast),
        ast: Some(serialize_node(ast)),
        metadata,
    }
}

fn serialize_node(node: &CircuitNode) -> SerializedCircuitNode {
    match node {
        CircuitNode::Element(element) => SerializedCircuitNode {
            node_type: "element".to_owned(),
            kind: Some(element.kind.code().to_owned()),
            id: Some(element.id),
            param_offset: Some(element.param_offset),
            children: None,
        },
        CircuitNode::Series { children } | CircuitNode::Parallel { children } => SerializedCircuitNode {
            node_type: node.type_name().to_owned(),
            kind: None,
            id: None,
            param_offset: None,
            children: Some(children.iter().map(serialize_node).collect()),
        },
    }
}

/// Rebuilds the AST from the stored form, or `None` when it has no topology.
///
/// An element with an unknown or missing code makes the whole circuit `None`; the
/// reference library would carry the bad code on as an untyped string.
pub fn deserialize_circuit(data: &SerializedCircuit) -> Option<CircuitNode> {
    data.ast.as_ref().and_then(deserialize_node)
}

fn deserialize_node(node: &SerializedCircuitNode) -> Option<CircuitNode> {
    let children = || -> Option<Vec<CircuitNode>> { node.children.iter().flatten().map(deserialize_node).collect() };
    match node.node_type.as_str() {
        "element" => {
            let kind = ElementKind::from_code(node.kind.as_deref()?)?;
            Some(CircuitNode::Element(CircuitElement::new(
                kind,
                node.id.unwrap_or(0),
                node.param_offset.unwrap_or(0),
            )))
        }
        "series" => Some(CircuitNode::Series { children: children()? }),
        "parallel" => Some(CircuitNode::Parallel { children: children()? }),
        _ => Some(CircuitNode::element(ElementKind::Resistor, 0, 0)),
    }
}

/// The JSON text, compact or indented by two spaces.
pub fn circuit_to_json(ast: &CircuitNode, pretty: bool) -> String {
    let data = serialize_circuit(ast, None);
    let text = if pretty {
        serde_json::to_string_pretty(&data)
    } else {
        serde_json::to_string(&data)
    };
    text.unwrap_or_default()
}

/// Parses the JSON text, or `None` when it is not a stored circuit.
pub fn circuit_from_json(json: &str) -> Option<CircuitNode> {
    let data: SerializedCircuit = serde_json::from_str(json).ok()?;
    deserialize_circuit(&data)
}
