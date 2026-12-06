//! AST edits used by the editor (`commands-builder.ts`).
//!
//! Elements are addressed by name (`R0`). Every edit returns a new AST; group nodes on the
//! path are rebuilt with [`CircuitNode::series`] and [`CircuitNode::parallel`], so a group
//! left with one child collapses into that child.

use serde::{Deserialize, Serialize};

use crate::domain::{CircuitElement, CircuitNode, ElementKind};
use crate::parser::assign_param_offsets;

fn is_named(node: &CircuitNode, name: &str) -> bool {
    node.as_element().is_some_and(|e| e.name() == name)
}

fn contains(node: &CircuitNode, name: &str) -> bool {
    match node {
        CircuitNode::Element(e) => e.name() == name,
        _ => node.children().iter().any(|c| contains(c, name)),
    }
}

fn rebuild(node: &CircuitNode, children: Vec<CircuitNode>) -> CircuitNode {
    match node {
        CircuitNode::Parallel { .. } => CircuitNode::parallel(children),
        _ => CircuitNode::series(children),
    }
}

/// The default element `R0` used when an edit would leave nothing.
fn fallback() -> CircuitNode {
    CircuitNode::element(ElementKind::Resistor, 0, 0)
}

/// Inserts into a series at `position` (clamped), or wraps a non-series root with the
/// element before (position 0) or after it.
pub fn insert_element_into_series(ast: &CircuitNode, element: CircuitNode, position: i64) -> CircuitNode {
    if let CircuitNode::Series { children } = ast {
        let mut children = children.clone();
        let at = usize::try_from(position.max(0)).unwrap_or(0).min(children.len());
        children.insert(at, element);
        return CircuitNode::series(children);
    }
    if position == 0 {
        CircuitNode::series(vec![element, ast.clone()])
    } else {
        CircuitNode::series(vec![ast.clone(), element])
    }
}

/// Adds the element as a new branch of a parallel root, or wraps the root in `p(root, element)`.
pub fn insert_element_into_parallel(ast: &CircuitNode, element: CircuitNode) -> CircuitNode {
    if let CircuitNode::Parallel { children } = ast {
        let mut children = children.clone();
        children.push(element);
        return CircuitNode::parallel(children);
    }
    CircuitNode::parallel(vec![ast.clone(), element])
}

/// Replaces every element named `name` with `transform(element)` (`transformNode`).
fn transform(ast: &CircuitNode, name: &str, f: &mut impl FnMut(&CircuitNode) -> CircuitNode) -> CircuitNode {
    match ast {
        CircuitNode::Element(_) if is_named(ast, name) => f(ast),
        CircuitNode::Element(_) => ast.clone(),
        _ => {
            let children = ast.children().iter().map(|c| transform(c, name, f)).collect();
            rebuild(ast, children)
        }
    }
}

/// Wraps the target in `p(target, element)`.
pub fn wrap_in_parallel(ast: &CircuitNode, target: &str, element: CircuitNode) -> CircuitNode {
    transform(ast, target, &mut |node| {
        CircuitNode::parallel(vec![node.clone(), element.clone()])
    })
}

/// Wraps the target in a series with the element after (or before) it.
pub fn wrap_in_series(ast: &CircuitNode, target: &str, element: CircuitNode, after: bool) -> CircuitNode {
    transform(ast, target, &mut |node| {
        if after {
            CircuitNode::series(vec![node.clone(), element.clone()])
        } else {
            CircuitNode::series(vec![element.clone(), node.clone()])
        }
    })
}

/// Same as [`wrap_in_parallel`] (`addParallelToTarget`).
pub fn add_parallel_to_target(ast: &CircuitNode, target: &str, element: CircuitNode) -> CircuitNode {
    wrap_in_parallel(ast, target, element)
}

/// Removes every element named `target` at any depth. Deleting the last element leaves `R0`.
pub fn delete_element_recursive(ast: &CircuitNode, target: &str) -> CircuitNode {
    match ast {
        CircuitNode::Element(_) if is_named(ast, target) => fallback(),
        CircuitNode::Element(_) => ast.clone(),
        _ => {
            let mut filtered: Vec<CircuitNode> = ast
                .children()
                .iter()
                .filter(|c| !is_named(c, target))
                .map(|c| match c {
                    CircuitNode::Element(_) => c.clone(),
                    _ => delete_element_recursive(c, target),
                })
                .collect();
            match filtered.len() {
                0 => fallback(),
                1 => filtered.pop().unwrap_or_else(fallback),
                _ => rebuild(ast, filtered),
            }
        }
    }
}

/// `convertSeriesToParallel`. The reference only transforms element matches, so this
/// rebuilds the path to `target` and never converts a group.
pub fn convert_series_to_parallel(ast: &CircuitNode, target: &str) -> CircuitNode {
    transform(ast, target, &mut |node| match node {
        CircuitNode::Series { children } => CircuitNode::parallel(children.clone()),
        other => other.clone(),
    })
}

/// `convertParallelToSeries`; see [`convert_series_to_parallel`].
pub fn convert_parallel_to_series(ast: &CircuitNode, target: &str) -> CircuitNode {
    transform(ast, target, &mut |node| match node {
        CircuitNode::Parallel { children } => CircuitNode::series(children.clone()),
        other => other.clone(),
    })
}

/// One more than the highest id of `kind`, or 0.
pub fn generate_next_element_id(ast: &CircuitNode, kind: ElementKind) -> u64 {
    ast.elements()
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.id + 1)
        .max()
        .unwrap_or(0)
}

/// One past the highest parameter index in use.
pub fn compute_next_param_offset(ast: &CircuitNode) -> usize {
    ast.elements()
        .iter()
        .map(|e| e.param_offset + e.kind.n_params())
        .max()
        .unwrap_or(0)
}

/// The first element named `name`, depth first.
pub fn find_node_by_id<'a>(ast: &'a CircuitNode, name: &str) -> Option<&'a CircuitElement> {
    ast.elements().into_iter().find(|e| e.name() == name)
}

/// Number of elements.
pub fn count_elements(ast: &CircuitNode) -> usize {
    ast.elements().len()
}

/// Whether the circuit has an element.
pub fn is_circuit_valid(ast: &CircuitNode) -> bool {
    count_elements(ast) > 0
}

/// Element names in parse order (`["R0", "C1"]`).
pub fn collect_element_ids(ast: &CircuitNode) -> Vec<String> {
    ast.elements().iter().map(|e| e.name()).collect()
}

fn default_param_value(kind: ElementKind, index: usize) -> f64 {
    match (kind, index) {
        (ElementKind::Capacitor, 0) => 1e-5,
        (ElementKind::Inductor, 0) => 1e-3,
        (_, 0) => 100.0,
        (_, 1) => 0.5,
        _ => 1.0,
    }
}

/// Default values for a newly inserted element.
pub fn default_params_for_kind(kind: ElementKind) -> Vec<f64> {
    (0..kind.n_params()).map(|i| default_param_value(kind, i)).collect()
}

fn is_kind_id_taken(ast: &CircuitNode, kind: ElementKind, id: u64, exclude: &str) -> bool {
    ast.elements()
        .iter()
        .any(|e| e.name() != exclude && e.kind == kind && e.id == id)
}

/// Changes an element's kind. The element remembers its id per kind, collisions take
/// the next free id, and parameters carry over where finite (defaults elsewhere).
/// Returns the new AST (offsets reassigned) and the element's new name.
pub fn change_element_kind(ast: &CircuitNode, target: &str, new_kind: ElementKind) -> (CircuitNode, String) {
    let mut new_name = target.to_owned();
    let updated = transform(ast, target, &mut |node| {
        let CircuitNode::Element(element) = node else {
            return node.clone();
        };
        let mut element = element.clone();
        element.remember_kind_id(element.kind, element.id);
        let preferred = element.kind_id(new_kind).unwrap_or(element.id);
        let mut resolved = preferred;
        if is_kind_id_taken(ast, new_kind, preferred, target) {
            resolved = generate_next_element_id(ast, new_kind);
            while is_kind_id_taken(ast, new_kind, resolved, target) {
                resolved += 1;
            }
        }
        element.remember_kind_id(new_kind, resolved);
        let old = element.params.clone().unwrap_or_default();
        element.params = Some(
            (0..new_kind.n_params())
                .map(|i| match old.get(i) {
                    Some(v) if v.is_finite() => *v,
                    _ => default_param_value(new_kind, i),
                })
                .collect(),
        );
        element.kind = new_kind;
        element.id = resolved;
        new_name = element.name();
        CircuitNode::Element(element)
    });
    (assign_param_offsets(&updated), new_name)
}

fn insert_relative(ast: &CircuitNode, target: &str, element: &CircuitNode, after: bool) -> CircuitNode {
    if is_named(ast, target) {
        return if after {
            CircuitNode::series(vec![ast.clone(), element.clone()])
        } else {
            CircuitNode::series(vec![element.clone(), ast.clone()])
        };
    }
    match ast {
        CircuitNode::Series { children } => {
            let Some(idx) = children.iter().position(|c| match c {
                CircuitNode::Element(_) => is_named(c, target),
                _ => contains(c, target),
            }) else {
                return ast.clone();
            };
            let mut out = children.clone();
            if children.get(idx).is_some_and(|c| is_named(c, target)) {
                out.insert(if after { idx + 1 } else { idx }, element.clone());
            } else if let Some(slot) = out.get_mut(idx) {
                *slot = insert_relative(slot, target, element, after);
            }
            CircuitNode::series(out)
        }
        CircuitNode::Parallel { children } => CircuitNode::parallel(
            children
                .iter()
                .map(|c| {
                    if contains(c, target) {
                        insert_relative(c, target, element, after)
                    } else {
                        c.clone()
                    }
                })
                .collect(),
        ),
        CircuitNode::Element(_) => ast.clone(),
    }
}

/// Inserts the element after the target in its series (`insertAfterTarget`).
pub fn insert_after_target(ast: &CircuitNode, target: &str, element: CircuitNode) -> CircuitNode {
    insert_relative(ast, target, &element, true)
}

/// Inserts the element before the target in its series (`insertBeforeTarget`).
pub fn insert_before_target(ast: &CircuitNode, target: &str, element: CircuitNode) -> CircuitNode {
    insert_relative(ast, target, &element, false)
}

fn move_in_series(ast: &CircuitNode, target: &str, direction: i64) -> CircuitNode {
    match ast {
        CircuitNode::Series { children } => {
            if let Some(idx) = children.iter().position(|c| is_named(c, target)) {
                let new_idx = i64::try_from(idx).unwrap_or(0) + direction;
                return match usize::try_from(new_idx) {
                    Ok(j) if j < children.len() => {
                        let mut out = children.clone();
                        out.swap(idx, j);
                        CircuitNode::series(out)
                    }
                    _ => ast.clone(),
                };
            }
            CircuitNode::series(
                children
                    .iter()
                    .map(|c| {
                        if contains(c, target) {
                            move_in_series(c, target, direction)
                        } else {
                            c.clone()
                        }
                    })
                    .collect(),
            )
        }
        CircuitNode::Parallel { children } => CircuitNode::parallel(
            children
                .iter()
                .map(|c| {
                    if contains(c, target) {
                        move_in_series(c, target, direction)
                    } else {
                        c.clone()
                    }
                })
                .collect(),
        ),
        CircuitNode::Element(_) => ast.clone(),
    }
}

/// Swaps the target with its previous sibling in its series.
pub fn move_element_left(ast: &CircuitNode, target: &str) -> CircuitNode {
    move_in_series(ast, target, -1)
}

/// Swaps the target with its next sibling in its series.
pub fn move_element_right(ast: &CircuitNode, target: &str) -> CircuitNode {
    move_in_series(ast, target, 1)
}

/// Where an element sits in its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParentType {
    /// The element is the whole circuit (or was not found).
    Root,
    /// Inside a series.
    Series,
    /// Inside a parallel group.
    Parallel,
}

/// An element's position among its siblings (`ParentContext`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParentContext {
    /// Parent kind.
    pub parent_type: ParentType,
    /// Index among the siblings.
    pub index: usize,
    /// Number of siblings including the element.
    pub sibling_count: usize,
    /// Whether it can move left in a series.
    pub can_move_left: bool,
    /// Whether it can move right in a series.
    pub can_move_right: bool,
}

impl ParentContext {
    const ROOT: ParentContext = ParentContext {
        parent_type: ParentType::Root,
        index: 0,
        sibling_count: 1,
        can_move_left: false,
        can_move_right: false,
    };
}

/// The position of an element in its parent (`getElementContext`).
pub fn get_element_context(ast: &CircuitNode, target: &str) -> ParentContext {
    let parent_type = match ast {
        CircuitNode::Element(_) => return ParentContext::ROOT,
        CircuitNode::Series { .. } => ParentType::Series,
        CircuitNode::Parallel { .. } => ParentType::Parallel,
    };
    let children = ast.children();
    for (i, child) in children.iter().enumerate() {
        if is_named(child, target) {
            let series = parent_type == ParentType::Series;
            return ParentContext {
                parent_type,
                index: i,
                sibling_count: children.len(),
                can_move_left: series && i > 0,
                can_move_right: series && i + 1 < children.len(),
            };
        }
        if contains(child, target) {
            return get_element_context(child, target);
        }
    }
    ParentContext::ROOT
}

fn contains_all(node: &CircuitNode, members: &[String]) -> bool {
    !members.is_empty() && members.iter().all(|m| contains(node, m))
}

fn insert_adj_inner(node: &CircuitNode, members: &[String], element: &CircuitNode, after: bool) -> (CircuitNode, bool) {
    match node {
        CircuitNode::Element(_) => (node.clone(), false),
        CircuitNode::Series { children } => {
            let mut out = Vec::with_capacity(children.len() + 1);
            let mut handled = false;
            for child in children {
                if !handled && contains_all(child, members) {
                    let (updated, done) = insert_adj_inner(child, members, element, after);
                    if done {
                        out.push(updated);
                    } else if matches!(child, CircuitNode::Parallel { .. }) {
                        if after {
                            out.push(updated);
                            out.push(element.clone());
                        } else {
                            out.push(element.clone());
                            out.push(updated);
                        }
                    } else {
                        out.push(updated);
                    }
                    handled = true;
                } else {
                    out.push(child.clone());
                }
            }
            (CircuitNode::series(out), handled)
        }
        CircuitNode::Parallel { children } => {
            let mut out = Vec::with_capacity(children.len());
            let mut handled = false;
            for child in children {
                if !handled && contains_all(child, members) {
                    let (updated, done) = insert_adj_inner(child, members, element, after);
                    out.push(updated);
                    handled = done;
                } else {
                    out.push(child.clone());
                }
            }
            if handled {
                (CircuitNode::parallel(out), true)
            } else if contains_all(node, members) {
                let wrapped = if after {
                    CircuitNode::series(vec![node.clone(), element.clone()])
                } else {
                    CircuitNode::series(vec![element.clone(), node.clone()])
                };
                (wrapped, true)
            } else {
                (node.clone(), false)
            }
        }
    }
}

/// Inserts `element` in series immediately before (`after = false`) or after (`after = true`)
/// the innermost parallel group containing all `branch_members`.
pub fn insert_adjacent_to_parallel(
    ast: &CircuitNode,
    branch_members: &[String],
    element: CircuitNode,
    after: bool,
) -> CircuitNode {
    let (next, _) = insert_adj_inner(ast, branch_members, &element, after);
    assign_param_offsets(&next)
}
