//! What a circuit covers when drawn: symbols, their selection frame, and labels.

use std::collections::HashMap;

use super::*;
use crate::domain::CircuitElement;
use crate::layout::LayoutBounds;

/// The text under a symbol: its name, or its parameter values.
fn label_text(element: &CircuitElement, show_params: bool) -> String {
    element
        .params
        .as_ref()
        .filter(|params| show_params && !params.is_empty())
        .map_or_else(|| element.name(), |params| format_param_label(element, params))
}

/// The size of a character of a label, and the height of a line.
const CHARACTER: f64 = 12.0 * 0.6;
const LINE: f64 = 14.0;

/// The label of every element, by node.
///
/// Parameter values that would run into the label of a neighbour go one to a line, where
/// nothing lies below, when `wrap` is set. The reference library lets them overlap.
pub(super) fn labels(graph: &EditableGraph, show_params: bool, wrap: bool) -> HashMap<&str, String> {
    let elements = graph
        .nodes()
        .iter()
        .filter_map(|node| Some((node, label_text(node.circuit()?.as_element()?, show_params))))
        .collect::<Vec<_>>();
    let half = |text: &str| text.lines().map(|line| line.chars().count()).max().unwrap_or(0) as f64 * CHARACTER / 2.0;
    let middle = |node: &GraphNode| node.visual_x + node.width / 2.0;
    let bottom = |node: &GraphNode| node.visual_y + node.height;
    elements
        .iter()
        .map(|(node, text)| {
            let collides = elements.iter().any(|(other, beside)| {
                other.node_id != node.node_id
                    && (bottom(other) - bottom(node)).abs() < LINE
                    && (middle(other) - middle(node)).abs() < half(text) + half(beside) + CHARACTER / 2.0
            });
            let lines = text.replace(',', "\n");
            let end = bottom(node) + 4.0 + LINE * lines.lines().count() as f64;
            let covered = elements.iter().any(|(other, _)| {
                other.visual_y >= bottom(node)
                    && other.visual_y < end
                    && (middle(other) - middle(node)).abs() < half(&lines) + other.width / 2.0
            });
            let label = if wrap && collides && !covered {
                lines
            } else {
                text.clone()
            };
            (node.node_id.as_str(), label)
        })
        .collect()
}

/// The bounds of a drawn circuit, to fit it in a view.
///
/// Unlike [`compute_bounds`](crate::layout::compute_bounds), it counts the labels, which
/// with parameter values are often wider than the symbols.
pub fn drawn_bounds(graph: &EditableGraph, show_params: bool) -> LayoutBounds {
    // On one line each: the margin of a fitted view has room for a few more.
    let labels = labels(graph, show_params, false);
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for node in graph.nodes() {
        let Some(label) = labels.get(node.node_id.as_str()) else {
            // A junction is a dot of radius 3.
            let hub = graph.junction_hub(node);
            min_x = min_x.min(hub.x - 3.0);
            max_x = max_x.max(hub.x + 3.0);
            min_y = min_y.min(hub.y - 3.0);
            max_y = max_y.max(hub.y + 3.0);
            continue;
        };
        // The frame of the SVG: 4 around, and 18 below for the label.
        let characters = label.lines().map(|line| line.chars().count()).max().unwrap_or(0) as f64;
        let side = ((characters * CHARACTER - node.width) / 2.0).max(4.0);
        min_x = min_x.min(node.visual_x - side);
        max_x = max_x.max(node.visual_x + node.width + side);
        min_y = min_y.min(node.visual_y - 4.0);
        max_y = max_y.max(node.visual_y + node.height + 18.0);
    }
    if graph.is_empty() {
        (min_x, min_y, max_x, max_y) = (0.0, 0.0, 100.0, 100.0);
    }
    LayoutBounds {
        width: max_x - min_x,
        height: max_y - min_y,
        min_x,
        min_y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_labels_of_neighbours_do_not_run_into_each_other() {
        for (dsl, wrapped) in [
            ("R0{10}-R1{100}-C1{1e-5}", false),
            (
                "R0{10}-Q1{0.0000123,0.9123}-Wo1{12345,0.0001234}-Q2{0.0000345,0.8123}",
                true,
            ),
            (
                "p(R1{1234.5}-Wo1{12345,0.0001234}-Q1{0.0000123,0.9123},Q2{0.0000123,0.9123}-HN2{10,1e-3,0.8,0.9})-R3{5}",
                true,
            ),
        ] {
            let ast = crate::parser::parse_boukamp(dsl).expect("a circuit");
            let graph = crate::layout::build_layout(&ast);
            let labels = labels(&graph, true, true);
            assert_eq!(labels.values().any(|label| label.contains('\n')), wrapped, "{dsl}");
            let boxes = graph.nodes().iter().filter_map(|node| {
                let label = labels.get(node.node_id.as_str())?;
                let width = label.lines().map(str::len).max()? as f64 * CHARACTER;
                let center = node.visual_x + node.width / 2.0;
                Some((node.visual_y + node.height, center - width / 2.0, center + width / 2.0))
            });
            let boxes = boxes.collect::<Vec<_>>();
            for (index, a) in boxes.iter().enumerate() {
                for b in boxes.iter().skip(index + 1) {
                    let apart = (a.0 - b.0).abs() > LINE || a.2 <= b.1 || b.2 <= a.1;
                    assert!(apart, "{dsl}: {a:?} {b:?} {labels:?}");
                }
            }
        }
    }
}
