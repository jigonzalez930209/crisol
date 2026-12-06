//! Physical parameter ranges, mirroring velo-spectroz.

use crate::domain::ElementKind;

fn at(params: &[f64], i: usize) -> f64 {
    // A missing value compares false with everything, like `undefined` in JavaScript.
    params.get(i).copied().unwrap_or(f64::NAN)
}

/// Why a kind's parameters are not physical, or `None` when they are
/// (`invalidParameterReason`).
pub fn invalid_parameter_reason(kind: ElementKind, params: &[f64]) -> Option<&'static str> {
    if params.iter().any(|v| !v.is_finite()) {
        return Some("all parameters must be finite");
    }
    let p = |i| at(params, i);
    let (ok, reason) = match kind {
        ElementKind::Resistor => (p(0) > 0.0, "R must be > 0"),
        ElementKind::Capacitor => (p(0) > 0.0, "C must be > 0"),
        ElementKind::Inductor => (p(0) > 0.0, "L must be > 0"),
        ElementKind::WarburgInfinite => (p(0) > 0.0, "sigma must be > 0"),
        ElementKind::Cpe => (p(0) > 0.0 && p(1) > 0.0 && p(1) <= 1.0, "Q0 must be > 0 and 0 < n <= 1"),
        ElementKind::WarburgShort | ElementKind::WarburgOpen | ElementKind::Gerischer => {
            (params.iter().all(|&v| v > 0.0), "all element parameters must be > 0")
        }
        ElementKind::ParallelDiffusionWarburg => (
            p(0) > 0.0 && p(1) > 0.0 && p(3) > 0.0 && p(2) > 0.0 && p(2) < 1.0,
            "D1,D2,Lambda must be > 0 and 0 < theta < 1",
        ),
        ElementKind::ColeCole => (
            p(0) > 0.0 && p(1) > 0.0 && p(2) >= 0.3 && p(2) <= 1.0,
            "R,tau must be > 0 and 0.3 <= alpha <= 1.0",
        ),
        ElementKind::HavriliakNegami => (
            p(0) > 0.0 && p(1) > 0.0 && p(2) >= 0.3 && p(2) <= 1.0 && p(3) >= 0.0 && p(3) <= 1.0,
            "R,tau must be > 0, 0.3 <= alpha <= 1.0, 0 <= beta <= 1.0",
        ),
    };
    if ok { None } else { Some(reason) }
}

/// Fitting bounds `[min, max]` for each parameter of a kind (`elementKindPhysicalBounds`).
pub fn element_kind_physical_bounds(kind: ElementKind) -> Vec<[f64; 2]> {
    let pos = [1e-15, 1e15];
    let cpe_n = [1e-12, 1.0 - 1e-9];
    let cc_alpha = [0.3, 1.0];
    let hn_beta = [0.0, 1.0];
    let pdw_theta = [1e-6, 1.0 - 1e-6];
    match kind {
        ElementKind::Resistor | ElementKind::Capacitor | ElementKind::Inductor | ElementKind::WarburgInfinite => {
            vec![pos]
        }
        ElementKind::Cpe => vec![pos, cpe_n],
        ElementKind::WarburgShort | ElementKind::WarburgOpen | ElementKind::Gerischer => vec![pos, pos],
        ElementKind::ColeCole => vec![pos, pos, cc_alpha],
        ElementKind::HavriliakNegami => vec![pos, pos, cc_alpha, hn_beta],
        ElementKind::ParallelDiffusionWarburg => vec![[1e-15, 1e-5], [1e-15, 1e-5], pdw_theta, pos],
    }
}
