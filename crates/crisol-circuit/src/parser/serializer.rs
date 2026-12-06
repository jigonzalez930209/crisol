//! AST → DSL text.

use crate::domain::{CircuitElement, CircuitNode};
use crate::js;

/// How inline parameters are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ParamFormat {
    /// Canonical `{...}`.
    #[default]
    Brace,
    /// Legacy `[...]`.
    Bracket,
}

/// Serializer options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SerializeOptions {
    /// Write inline parameter values.
    pub show_params: bool,
    /// Brace or bracket.
    pub param_format: ParamFormat,
}

impl SerializeOptions {
    /// Parameters on, in braces.
    pub fn with_params() -> Self {
        SerializeOptions {
            show_params: true,
            param_format: ParamFormat::Brace,
        }
    }
}

/// A parameter slot: never set, set empty, or a value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    Unset,
    Empty,
    Value(f64),
}

/// `formatParamValue`: exponential with four decimals for very large or small values.
pub fn format_param_value(value: f64) -> String {
    let abs = value.abs();
    if abs >= 1e4 || (abs > 0.0 && abs < 1e-3) {
        // `toExponential(4).replace(/e\+?0*/, 'e')`
        let text = js::to_exponential(value, 4);
        return match text.split_once('e') {
            Some((mantissa, exponent)) => {
                let exponent = exponent.strip_prefix('+').unwrap_or(exponent);
                format!("{mantissa}e{}", exponent.trim_start_matches('0'))
            }
            None => text,
        };
    }
    js::number_to_string(value)
}

fn element_slots(element: &CircuitElement) -> Vec<Slot> {
    let n = element.kind.n_params();
    let mut out = vec![Slot::Unset; n];
    if let Some(embedded) = &element.embedded {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = match embedded.get(i).copied().flatten() {
                Some(v) => Slot::Value(v),
                None => Slot::Empty,
            };
        }
    }
    if let Some(params) = &element.params {
        for (i, slot) in out.iter_mut().enumerate() {
            if let Some(&v) = params.get(i)
                && v.is_finite()
            {
                *slot = Slot::Value(v);
            }
        }
    }
    out
}

fn format_params(slots: &[Slot], format: ParamFormat) -> String {
    let inner: Vec<String> = slots
        .iter()
        .map(|slot| match slot {
            Slot::Value(v) if v.is_finite() => format_param_value(*v),
            _ => String::new(),
        })
        .collect();
    let inner = inner.join(",");
    match format {
        ParamFormat::Bracket => format!("[{inner}]"),
        ParamFormat::Brace => format!("{{{inner}}}"),
    }
}

/// The DSL for an AST without parameters (`serialize(ast)`).
pub fn serialize(ast: &CircuitNode) -> String {
    serialize_with(ast, SerializeOptions::default())
}

/// The DSL for an AST.
pub fn serialize_with(ast: &CircuitNode, options: SerializeOptions) -> String {
    match ast {
        CircuitNode::Element(element) => {
            let mut text = element.name();
            if options.show_params {
                let slots = element_slots(element);
                let any = slots
                    .iter()
                    .any(|slot| matches!(slot, Slot::Value(v) if v.is_finite()) || *slot == Slot::Empty);
                if any {
                    text.push_str(&format_params(&slots, options.param_format));
                }
            }
            text
        }
        CircuitNode::Series { children } => match children.as_slice() {
            [] => String::new(),
            [only] => serialize_with(only, options),
            _ => children
                .iter()
                .map(|c| serialize_with(c, options))
                .collect::<Vec<_>>()
                .join("-"),
        },
        CircuitNode::Parallel { children } => match children.as_slice() {
            [] => String::new(),
            [only] => serialize_with(only, options),
            _ => {
                let inner: Vec<String> = children.iter().map(|c| serialize_with(c, options)).collect();
                format!("p({})", inner.join(","))
            }
        },
    }
}
