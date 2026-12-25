//! SI unit prefixes and full dynamic-range parameter formatting for EIS elements.

use crate::domain::ElementKind;

/// Standard SI metric prefix with symbol and multiplier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SiPrefix {
    /// Giga (`G`, `1e9`).
    Giga,
    /// Mega (`M`, `1e6`).
    Mega,
    /// Kilo (`k`, `1e3`).
    Kilo,
    /// Base unit (`""`, `1`).
    #[default]
    Base,
    /// Milli (`m`, `1e-3`).
    Milli,
    /// Micro (`µ`, `1e-6`).
    Micro,
    /// Nano (`n`, `1e-9`).
    Nano,
    /// Pico (`p`, `1e-12`).
    Pico,
    /// Femto (`f`, `1e-15`).
    Femto,
}

impl SiPrefix {
    /// Prefix symbol (`"M"`, `"k"`, `""`, `"m"`, `"µ"`, `"n"`, `"p"`, `"f"`).
    pub const fn symbol(self) -> &'static str {
        match self {
            SiPrefix::Giga => "G",
            SiPrefix::Mega => "M",
            SiPrefix::Kilo => "k",
            SiPrefix::Base => "",
            SiPrefix::Milli => "m",
            SiPrefix::Micro => "µ",
            SiPrefix::Nano => "n",
            SiPrefix::Pico => "p",
            SiPrefix::Femto => "f",
        }
    }

    /// Numeric multiplier relative to the base SI unit.
    pub const fn factor(self) -> f64 {
        match self {
            SiPrefix::Giga => 1e9,
            SiPrefix::Mega => 1e6,
            SiPrefix::Kilo => 1e3,
            SiPrefix::Base => 1.0,
            SiPrefix::Milli => 1e-3,
            SiPrefix::Micro => 1e-6,
            SiPrefix::Nano => 1e-9,
            SiPrefix::Pico => 1e-12,
            SiPrefix::Femto => 1e-15,
        }
    }

    /// Combined prefix + base unit label (e.g., `"MΩ"`, `"µF"`, `"fF"`).
    pub fn label(self, base_unit: &str) -> String {
        if base_unit.is_empty() {
            self.symbol().to_owned()
        } else {
            format!("{}{base_unit}", self.symbol())
        }
    }
}

/// Base unit and allowed SI prefixes for a single element parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamUnitSpec {
    /// Base unit string (e.g., `"Ω"`, `"F"`, `"H"`, `""`).
    pub base_unit: &'static str,
    /// Allowed prefixes ordered from largest to smallest.
    pub prefixes: &'static [SiPrefix],
}

const RES_PREFIXES: [SiPrefix; 6] = [
    SiPrefix::Giga,
    SiPrefix::Mega,
    SiPrefix::Kilo,
    SiPrefix::Base,
    SiPrefix::Milli,
    SiPrefix::Micro,
];
const CAP_PREFIXES: [SiPrefix; 6] = [
    SiPrefix::Base,
    SiPrefix::Milli,
    SiPrefix::Micro,
    SiPrefix::Nano,
    SiPrefix::Pico,
    SiPrefix::Femto,
];
const IND_PREFIXES: [SiPrefix; 5] = [
    SiPrefix::Base,
    SiPrefix::Milli,
    SiPrefix::Micro,
    SiPrefix::Nano,
    SiPrefix::Pico,
];
const WARBURG_PREFIXES: [SiPrefix; 5] = [
    SiPrefix::Mega,
    SiPrefix::Kilo,
    SiPrefix::Base,
    SiPrefix::Milli,
    SiPrefix::Micro,
];
const SMALL_PREFIXES: [SiPrefix; 4] = [SiPrefix::Base, SiPrefix::Milli, SiPrefix::Micro, SiPrefix::Nano];
const RATE_PREFIXES: [SiPrefix; 4] = [SiPrefix::Kilo, SiPrefix::Base, SiPrefix::Milli, SiPrefix::Micro];
const TIME_PREFIXES: [SiPrefix; 5] = [
    SiPrefix::Base,
    SiPrefix::Milli,
    SiPrefix::Micro,
    SiPrefix::Nano,
    SiPrefix::Pico,
];
const DIMENSIONLESS: [SiPrefix; 1] = [SiPrefix::Base];

/// Unit specification for parameter `param_idx` of `kind`.
pub fn param_unit_spec(kind: ElementKind, param_idx: usize) -> ParamUnitSpec {
    match (kind, param_idx) {
        (ElementKind::Resistor, 0) | (ElementKind::ColeCole | ElementKind::HavriliakNegami, 0) => ParamUnitSpec {
            base_unit: "Ω",
            prefixes: &RES_PREFIXES,
        },
        (ElementKind::Capacitor, 0) => ParamUnitSpec {
            base_unit: "F",
            prefixes: &CAP_PREFIXES,
        },
        (ElementKind::Inductor, 0) => ParamUnitSpec {
            base_unit: "H",
            prefixes: &IND_PREFIXES,
        },
        (ElementKind::Cpe, 0) => ParamUnitSpec {
            base_unit: "S*s^n",
            prefixes: &IND_PREFIXES,
        },
        (ElementKind::WarburgInfinite, 0) => ParamUnitSpec {
            base_unit: "Ω*s^-0.5",
            prefixes: &WARBURG_PREFIXES,
        },
        (ElementKind::WarburgShort | ElementKind::WarburgOpen, 0) => ParamUnitSpec {
            base_unit: "S*s^0.5",
            prefixes: &SMALL_PREFIXES,
        },
        (ElementKind::WarburgShort | ElementKind::WarburgOpen, 1) => ParamUnitSpec {
            base_unit: "s^0.5",
            prefixes: &[SiPrefix::Base, SiPrefix::Milli, SiPrefix::Micro],
        },
        (ElementKind::Gerischer, 0) => ParamUnitSpec {
            base_unit: "S*s^0.5",
            prefixes: &SMALL_PREFIXES,
        },
        (ElementKind::Gerischer, 1) => ParamUnitSpec {
            base_unit: "s^-1",
            prefixes: &RATE_PREFIXES,
        },
        (ElementKind::ParallelDiffusionWarburg, 0 | 1) => ParamUnitSpec {
            base_unit: "cm^2/s",
            prefixes: &IND_PREFIXES,
        },
        (ElementKind::ParallelDiffusionWarburg, 3) => ParamUnitSpec {
            base_unit: "mol/cm^3",
            prefixes: &SMALL_PREFIXES,
        },
        (ElementKind::ColeCole | ElementKind::HavriliakNegami, 1) => ParamUnitSpec {
            base_unit: "s",
            prefixes: &TIME_PREFIXES,
        },
        _ => ParamUnitSpec {
            base_unit: "",
            prefixes: &DIMENSIONLESS,
        },
    }
}

/// Split a base SI `value` into `(scaled_mantissa, prefix)` using the closest prefix in `spec`.
pub fn split_value_and_prefix(value: f64, spec: &ParamUnitSpec) -> (f64, SiPrefix) {
    if !value.is_finite() || value == 0.0 || spec.prefixes.len() <= 1 {
        let prefix = spec.prefixes.first().copied().unwrap_or(SiPrefix::Base);
        let fallback = if spec.prefixes.contains(&SiPrefix::Base) {
            SiPrefix::Base
        } else {
            prefix
        };
        return (value / fallback.factor(), fallback);
    }

    let abs = value.abs();
    // Pick the first (largest) prefix whose factor is <= abs * 1.000_001 so mantissa >= 1.
    for &prefix in spec.prefixes {
        if abs >= prefix.factor() * (1.0 - 1e-9) {
            return (value / prefix.factor(), prefix);
        }
    }

    let smallest = spec.prefixes.last().copied().unwrap_or(SiPrefix::Base);
    (value / smallest.factor(), smallest)
}

/// A scaled value as a person would write it: `1e-5` in micro units is `10`, and not the
/// `10.000000000000002` that the division leaves.
pub fn mantissa_text(scaled: f64) -> String {
    let rounded = format!("{scaled:.12e}").parse().unwrap_or(scaled);
    crate::js::number_to_string(rounded)
}

/// Recombine a scaled mantissa and [`SiPrefix`] into the base SI value.
pub fn combine_value_and_prefix(scaled: f64, prefix: SiPrefix) -> f64 {
    scaled * prefix.factor()
}

/// Format `value` with its automatically chosen SI prefix and base unit.
pub fn format_param_with_unit(value: f64, spec: &ParamUnitSpec) -> String {
    let (scaled, prefix) = split_value_and_prefix(value, spec);
    let unit = prefix.label(spec.base_unit);
    let num = crate::js::number_to_string(round_sig(scaled, 6));
    if unit.is_empty() { num } else { format!("{num} {unit}") }
}

fn round_sig(value: f64, digits: u32) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let scale = 10_f64.powi(digits as i32 - 1 - value.abs().log10().floor() as i32);
    (value * scale).round() / scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_combines_resistor_and_capacitor_dynamic_ranges() {
        let r_spec = param_unit_spec(ElementKind::Resistor, 0);
        let (v, p) = split_value_and_prefix(1e6, &r_spec);
        assert_eq!(p, SiPrefix::Mega);
        assert!((v - 1.0).abs() < 1e-9);
        assert_eq!(p.label(r_spec.base_unit), "MΩ");
        assert!((combine_value_and_prefix(v, p) - 1e6).abs() < 1e-3);

        let (v_micro, p_micro) = split_value_and_prefix(1e-6, &r_spec);
        assert_eq!(p_micro, SiPrefix::Micro);
        assert!((v_micro - 1.0).abs() < 1e-9);
        assert_eq!(p_micro.label(r_spec.base_unit), "µΩ");

        let c_spec = param_unit_spec(ElementKind::Capacitor, 0);
        let (vf, pf) = split_value_and_prefix(1e-15, &c_spec);
        assert_eq!(pf, SiPrefix::Femto);
        assert!((vf - 1.0).abs() < 1e-9);
        assert_eq!(pf.label(c_spec.base_unit), "fF");

        let (vu, pu) = split_value_and_prefix(1e-5, &c_spec);
        assert_eq!(mantissa_text(vu), "10");
        assert_eq!(pu, SiPrefix::Micro);
        assert!((vu - 10.0).abs() < 1e-9);
        assert_eq!(pu.label(c_spec.base_unit), "µF");

        let (vb, pb) = split_value_and_prefix(1.0, &c_spec);
        assert_eq!(pb, SiPrefix::Base);
        assert!((vb - 1.0).abs() < 1e-9);
        assert_eq!(pb.label(c_spec.base_unit), "F");
    }
}
