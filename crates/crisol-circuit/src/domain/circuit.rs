//! The circuit AST and the element catalog.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The eleven Boukamp element kinds, in catalog order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ElementKind {
    /// `R`, resistor.
    Resistor,
    /// `C`, capacitor.
    Capacitor,
    /// `L`, inductor.
    Inductor,
    /// `Q`, constant phase element.
    Cpe,
    /// `W`, semi-infinite Warburg.
    WarburgInfinite,
    /// `Ws`, finite transmissive Warburg.
    WarburgShort,
    /// `Wo`, finite reflective Warburg.
    WarburgOpen,
    /// `G`, Gerischer.
    Gerischer,
    /// `Pdw`, parallel diffusion Warburg.
    ParallelDiffusionWarburg,
    /// `CC`, Cole-Cole.
    ColeCole,
    /// `HN`, Havriliak-Negami.
    HavriliakNegami,
}

/// One parameter of an element kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamDef {
    /// Compact label for menus and on-canvas values (at most two characters, Greek when needed).
    pub short: &'static str,
    /// Full description for tooltips and property titles.
    pub title: &'static str,
}

/// The catalog entry of an element kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementKindDef {
    /// The DSL code, such as `Ws`.
    pub code: &'static str,
    /// Human-readable name.
    pub label: &'static str,
    /// Parameter definitions, one per parameter.
    pub params: &'static [ParamDef],
}

impl ElementKindDef {
    /// Number of parameters.
    pub const fn n_params(&self) -> usize {
        self.params.len()
    }
}

const fn p(short: &'static str, title: &'static str) -> ParamDef {
    ParamDef { short, title }
}

const Y0: ParamDef = p("Y₀", "Y₀ — admittance scale (S·s½)");
const B: ParamDef = p("B", "B — time scale (s½)");
const R_OHM: ParamDef = p("R", "R — resistance (Ω)");
const TAU: ParamDef = p("τ", "τ — relaxation time (s)");

static RESISTOR_DEF: ElementKindDef = ElementKindDef {
    code: "R",
    label: "Resistor",
    params: &[R_OHM],
};

static CAPACITOR_DEF: ElementKindDef = ElementKindDef {
    code: "C",
    label: "Capacitor",
    params: &[p("C", "C — capacitance (F)")],
};

static INDUCTOR_DEF: ElementKindDef = ElementKindDef {
    code: "L",
    label: "Inductor",
    params: &[p("L", "L — inductance (H)")],
};

static CPE_DEF: ElementKindDef = ElementKindDef {
    code: "Q",
    label: "CPE",
    params: &[p("Q₀", "Q₀ — CPE magnitude (S·sⁿ)"), p("n", "n — CPE exponent")],
};

static WARBURG_INFINITE_DEF: ElementKindDef = ElementKindDef {
    code: "W",
    label: "Warburg (infinite)",
    params: &[p("σ", "σ — Warburg coefficient (Ω·s⁻½)")],
};

static WARBURG_SHORT_DEF: ElementKindDef = ElementKindDef {
    code: "Ws",
    label: "Warburg (short)",
    params: &[Y0, B],
};

static WARBURG_OPEN_DEF: ElementKindDef = ElementKindDef {
    code: "Wo",
    label: "Warburg (open)",
    params: &[Y0, B],
};

static GERISCHER_DEF: ElementKindDef = ElementKindDef {
    code: "G",
    label: "Gerischer",
    params: &[Y0, p("K", "K — reaction rate (s⁻¹)")],
};

static PARALLEL_DIFFUSION_WARBURG_DEF: ElementKindDef = ElementKindDef {
    code: "Pdw",
    label: "Parallel Diffusion Warburg",
    params: &[
        p("D1", "D1 — diffusion coefficient (cm²/s)"),
        p("D2", "D2 — diffusion coefficient (cm²/s)"),
        p("θ", "θ — branch fraction"),
        p("Λ", "Λ — molar concentration (mol/cm³)"),
    ],
};

static COLE_COLE_DEF: ElementKindDef = ElementKindDef {
    code: "CC",
    label: "Cole-Cole",
    params: &[R_OHM, TAU, p("α", "α — dispersion exponent")],
};

static HAVRILIAK_NEGAMI_DEF: ElementKindDef = ElementKindDef {
    code: "HN",
    label: "Havriliak-Negami",
    params: &[
        R_OHM,
        TAU,
        p("α", "α — asymmetric broadening exponent"),
        p("β", "β — symmetric broadening exponent"),
    ],
};

impl ElementKind {
    /// Every kind, in catalog order.
    pub const ALL: [ElementKind; 11] = [
        ElementKind::Resistor,
        ElementKind::Capacitor,
        ElementKind::Inductor,
        ElementKind::Cpe,
        ElementKind::WarburgInfinite,
        ElementKind::WarburgShort,
        ElementKind::WarburgOpen,
        ElementKind::Gerischer,
        ElementKind::ParallelDiffusionWarburg,
        ElementKind::ColeCole,
        ElementKind::HavriliakNegami,
    ];

    /// The DSL code.
    pub fn code(self) -> &'static str {
        self.def().code
    }

    /// Human-readable name.
    pub fn label(self) -> &'static str {
        self.def().label
    }

    /// Number of parameters.
    pub fn n_params(self) -> usize {
        self.def().n_params()
    }

    /// The catalog entry.
    pub fn def(self) -> &'static ElementKindDef {
        match self {
            ElementKind::Resistor => &RESISTOR_DEF,
            ElementKind::Capacitor => &CAPACITOR_DEF,
            ElementKind::Inductor => &INDUCTOR_DEF,
            ElementKind::Cpe => &CPE_DEF,
            ElementKind::WarburgInfinite => &WARBURG_INFINITE_DEF,
            ElementKind::WarburgShort => &WARBURG_SHORT_DEF,
            ElementKind::WarburgOpen => &WARBURG_OPEN_DEF,
            ElementKind::Gerischer => &GERISCHER_DEF,
            ElementKind::ParallelDiffusionWarburg => &PARALLEL_DIFFUSION_WARBURG_DEF,
            ElementKind::ColeCole => &COLE_COLE_DEF,
            ElementKind::HavriliakNegami => &HAVRILIAK_NEGAMI_DEF,
        }
    }

    /// The kind for a DSL code, or `None`.
    pub fn from_code(code: &str) -> Option<ElementKind> {
        ElementKind::ALL.into_iter().find(|kind| kind.code() == code)
    }

    /// Whether the kind conducts at DC in the validator's sense (R, W, Ws, Wo, CC, HN).
    pub const fn is_resistive(self) -> bool {
        matches!(
            self,
            ElementKind::Resistor
                | ElementKind::WarburgInfinite
                | ElementKind::WarburgShort
                | ElementKind::WarburgOpen
                | ElementKind::ColeCole
                | ElementKind::HavriliakNegami
        )
    }
}

impl fmt::Display for ElementKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// An unknown element code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownElementCode(pub String);

impl fmt::Display for UnknownElementCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unknown element code: {}", self.0)
    }
}

impl std::error::Error for UnknownElementCode {}

impl FromStr for ElementKind {
    type Err = UnknownElementCode;

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        ElementKind::from_code(code).ok_or_else(|| UnknownElementCode(code.to_owned()))
    }
}

impl Serialize for ElementKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for ElementKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = String::deserialize(deserializer)?;
        ElementKind::from_code(&code).ok_or_else(|| serde::de::Error::custom(UnknownElementCode(code)))
    }
}

/// A source span in the DSL, in UTF-16 code units of the trimmed input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// First offset.
    pub start: usize,
    /// One past the last offset.
    pub end: usize,
}

/// A leaf of the circuit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CircuitElement {
    /// Element kind.
    pub kind: ElementKind,
    /// The numeric id after the code (`R12` has id 12).
    pub id: u64,
    /// Index of the element's first parameter in the flat parameter vector.
    pub param_offset: usize,
    /// Parameter values set by the visual editor, or filled from the DSL (`NaN` marks a gap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Vec<f64>>,
    /// Values parsed from inline `{...}` or `[...]`; `None` marks an empty slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded: Option<Vec<Option<f64>>>,
    /// Source span in the DSL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// The id this element had under other kinds, so switching kinds back restores it.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "kind_ids_serde")]
    pub kind_ids: Option<Vec<(ElementKind, u64)>>,
}

impl CircuitElement {
    /// A new element without parameters.
    pub fn new(kind: ElementKind, id: u64, param_offset: usize) -> Self {
        CircuitElement {
            kind,
            id,
            param_offset,
            params: None,
            embedded: None,
            span: None,
            kind_ids: None,
        }
    }

    /// The element's name, such as `R0`.
    pub fn name(&self) -> String {
        format!("{}{}", self.kind.code(), self.id)
    }
}

/// A circuit: an element, or a series or parallel group of sub-circuits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum CircuitNode {
    /// A single element.
    Element(CircuitElement),
    /// Children connected end to end (`a-b-c`).
    Series {
        /// Sub-circuits, left to right.
        children: Vec<CircuitNode>,
    },
    /// Children connected side by side (`p(a,b)`).
    Parallel {
        /// Branches, top to bottom.
        children: Vec<CircuitNode>,
    },
}

impl CircuitNode {
    /// A bare element node.
    pub fn element(kind: ElementKind, id: u64, param_offset: usize) -> Self {
        CircuitNode::Element(CircuitElement::new(kind, id, param_offset))
    }

    /// A series group; a single child is returned unwrapped.
    pub fn series(mut children: Vec<CircuitNode>) -> Self {
        if children.len() == 1
            && let Some(only) = children.pop()
        {
            return only;
        }
        CircuitNode::Series { children }
    }

    /// A parallel group; a single child is returned unwrapped.
    pub fn parallel(mut children: Vec<CircuitNode>) -> Self {
        if children.len() == 1
            && let Some(only) = children.pop()
        {
            return only;
        }
        CircuitNode::Parallel { children }
    }

    /// The children of a group, or an empty slice for an element.
    pub fn children(&self) -> &[CircuitNode] {
        match self {
            CircuitNode::Element(_) => &[],
            CircuitNode::Series { children } | CircuitNode::Parallel { children } => children,
        }
    }

    /// The element, if this is a leaf.
    pub fn as_element(&self) -> Option<&CircuitElement> {
        match self {
            CircuitNode::Element(element) => Some(element),
            _ => None,
        }
    }

    /// The `type` tag used by the JSON form: `element`, `series`, or `parallel`.
    pub fn type_name(&self) -> &'static str {
        match self {
            CircuitNode::Element(_) => "element",
            CircuitNode::Series { .. } => "series",
            CircuitNode::Parallel { .. } => "parallel",
        }
    }

    /// Visits every node depth-first, parents before children, with its depth.
    pub fn traverse<'a>(&'a self, visitor: &mut impl FnMut(&'a CircuitNode, usize)) {
        fn walk<'a>(node: &'a CircuitNode, depth: usize, visitor: &mut impl FnMut(&'a CircuitNode, usize)) {
            visitor(node, depth);
            for child in node.children() {
                walk(child, depth + 1, visitor);
            }
        }
        walk(self, 0, visitor);
    }

    /// Every element in parse order.
    pub fn elements(&self) -> Vec<&CircuitElement> {
        let mut out = Vec::new();
        self.traverse(&mut |node, _| {
            if let CircuitNode::Element(element) = node {
                out.push(element);
            }
        });
        out
    }

    /// One past the highest parameter index used by any element (`nodeParameterCount`).
    pub fn parameter_extent(&self) -> usize {
        match self {
            CircuitNode::Element(element) => element.param_offset + element.kind.n_params(),
            CircuitNode::Series { children } | CircuitNode::Parallel { children } => {
                children.iter().map(CircuitNode::parameter_extent).max().unwrap_or(0)
            }
        }
    }
}

/// `kindIds` is a JSON object keyed by element code, in insertion order.
mod kind_ids_serde {
    use serde::de::{MapAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserializer, Serializer};

    use super::ElementKind;

    #[allow(clippy::ref_option)]
    pub fn serialize<S: Serializer>(value: &Option<Vec<(ElementKind, u64)>>, serializer: S) -> Result<S::Ok, S::Error> {
        let entries = value.as_deref().unwrap_or(&[]);
        let mut map = serializer.serialize_map(Some(entries.len()))?;
        for (kind, id) in entries {
            map.serialize_entry(kind.code(), id)?;
        }
        map.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Vec<(ElementKind, u64)>>, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Option<Vec<(ElementKind, u64)>>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a map from element code to id")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some((kind, id)) = access.next_entry::<ElementKind, u64>()? {
                    out.push((kind, id));
                }
                Ok(Some(out))
            }
        }
        deserializer.deserialize_map(Entries)
    }
}

impl CircuitElement {
    /// Records `id` for `kind`, keeping the first position of an existing entry (as a
    /// JavaScript object does).
    pub fn remember_kind_id(&mut self, kind: ElementKind, id: u64) {
        let entries = self.kind_ids.get_or_insert_with(Vec::new);
        match entries.iter_mut().find(|(k, _)| *k == kind) {
            Some(entry) => entry.1 = id,
            None => entries.push((kind, id)),
        }
    }

    /// The id remembered for `kind`.
    pub fn kind_id(&self, kind: ElementKind) -> Option<u64> {
        self.kind_ids
            .as_ref()?
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, id)| *id)
    }
}
