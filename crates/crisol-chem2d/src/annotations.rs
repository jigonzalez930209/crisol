//! Reaction arrows, condition boxes, polymer brackets, and chemical text.

use serde::{Deserialize, Serialize};

use crate::label::{Script, marked_runs};

/// The kind of reaction or mechanism arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ArrowKind {
    /// A forward reaction.
    Reaction,
    /// An equilibrium, two harpoons.
    Equilibrium,
    /// A resonance arrow, with a head at each end.
    Resonance,
    /// A retrosynthesis arrow, a double line with an open head.
    Retrosynthesis,
    /// A failed reaction, crossed out.
    Failed,
    /// A one-electron fishhook, with half a head.
    FishhookOne,
    /// A two-electron curved arrow, with a whole head.
    FishhookTwo,
}

/// A reaction or mechanism arrow in data coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReactionArrow {
    /// Arrow kind.
    pub kind: ArrowKind,
    /// Start point.
    pub start: [f64; 2],
    /// End point.
    pub end: [f64; 2],
    /// How far the middle of a curved arrow is pulled aside, in ångström: the arrow passes
    /// at half this distance from the straight line.
    pub bend: f64,
}

impl ReactionArrow {
    /// A straight arrow.
    pub fn new(kind: ArrowKind, start: [f64; 2], end: [f64; 2]) -> Self {
        Self {
            kind,
            start,
            end,
            bend: 0.0,
        }
    }

    /// A curved fishhook arrow.
    pub fn fishhook(kind: ArrowKind, start: [f64; 2], end: [f64; 2], bend: f64) -> Self {
        Self { kind, start, end, bend }
    }
}

/// A reaction conditions box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConditionBox {
    /// Top-left corner in data coordinates.
    pub position: [f64; 2],
    /// Lines; `_2` and `^2` render as sub/superscripts.
    pub lines: Vec<String>,
    /// Least width in Angstrom; longer lines widen the box.
    pub width: f64,
}

impl ConditionBox {
    /// A box with one line.
    pub fn line(position: [f64; 2], text: impl Into<String>) -> Self {
        Self {
            position,
            lines: vec![text.into()],
            width: 4.0,
        }
    }
}

/// A polymer repeat bracket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolymerBracket {
    /// Left end in data coordinates.
    pub start: [f64; 2],
    /// Right end in data coordinates.
    pub end: [f64; 2],
    /// Repeat count label, usually `n`.
    pub subscript: String,
}

/// One annotation drawn over the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "annotation", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Annotation {
    /// A reaction or mechanism arrow.
    Arrow(ReactionArrow),
    /// A conditions box.
    Conditions(ConditionBox),
    /// A polymer bracket.
    Polymer(PolymerBracket),
}

/// One semantic reaction scheme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReactionScheme {
    /// Reactant atom ids.
    pub reactants: Vec<crisol_chem_core::AtomId>,
    /// Conditions box.
    pub conditions: ConditionBox,
    /// Product atom ids.
    pub products: Vec<crisol_chem_core::AtomId>,
}

/// Convert `H_2O`, `SO_4^2-`, and `C^+` to Unicode sub/superscripts.
pub fn format_chemical_text(text: &str) -> String {
    marked_runs(text)
        .iter()
        .map(|run| match run.script {
            Script::Normal => run.text.clone(),
            Script::Sub => map_script(&run.text, false),
            Script::Super => map_script(&run.text, true),
        })
        .collect()
}

fn map_script(number: &str, superscript: bool) -> String {
    number
        .chars()
        .map(|character| match (character, superscript) {
            ('0', false) => '₀',
            ('1', false) => '₁',
            ('2', false) => '₂',
            ('3', false) => '₃',
            ('4', false) => '₄',
            ('5', false) => '₅',
            ('6', false) => '₆',
            ('7', false) => '₇',
            ('8', false) => '₈',
            ('9', false) => '₉',
            ('+', false) => '₊',
            ('-' | '−', false) => '₋',
            ('0', true) => '⁰',
            ('1', true) => '¹',
            ('2', true) => '²',
            ('3', true) => '³',
            ('4', true) => '⁴',
            ('5', true) => '⁵',
            ('6', true) => '⁶',
            ('7', true) => '⁷',
            ('8', true) => '⁸',
            ('9', true) => '⁹',
            ('+', true) => '⁺',
            ('-' | '−', true) => '⁻',
            _ => character,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemical_text_formats_subscripts_and_superscripts() {
        assert_eq!(format_chemical_text("H_2O"), "H₂O");
        assert_eq!(format_chemical_text("SO_4^2-"), "SO₄²⁻");
        assert_eq!(format_chemical_text("C^+"), "C⁺");
    }

    #[test]
    fn arrows_and_conditions_round_trip_through_serde() {
        let annotation = Annotation::Arrow(ReactionArrow::new(ArrowKind::Equilibrium, [0.0, 0.0], [3.0, 0.0]));
        let json = serde_json::to_string(&annotation).expect("serialize");
        let restored: Annotation = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, annotation);

        let conditions = Annotation::Conditions(ConditionBox::line([0.0, 1.0], "H_2O, 25 ^oC"));
        let json = serde_json::to_string(&conditions).expect("serialize");
        let restored: Annotation = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, conditions);
    }

    #[test]
    fn a_subscript_does_not_swallow_the_bond_after_it() {
        assert_eq!(format_chemical_text("CH_3-CH_3"), "CH₃-CH₃");
        assert_eq!(format_chemical_text("SO_4^2-"), "SO₄²⁻");
        assert_eq!(format_chemical_text("Fe^3+"), "Fe³⁺");
        assert_eq!(format_chemical_text("H_2O"), "H₂O");
    }
}
