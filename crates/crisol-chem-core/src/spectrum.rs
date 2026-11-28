//! Spectra linked to atoms: NMR, IR, MS, and UV/Vis.

use serde::{Deserialize, Serialize};

use crate::id::AtomId;

/// The kind of spectrum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SpectrumKind {
    /// Nuclear magnetic resonance.
    Nmr,
    /// Infrared.
    Ir,
    /// Mass spectrometry.
    Ms,
    /// UV/visible.
    UvVis,
}

/// One peak and its optional structural assignment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpectrumPeak {
    /// Position in the spectrum's native unit (ppm, cm⁻¹, m/z, or nm).
    pub position: f64,
    /// Relative intensity.
    pub intensity: f64,
    /// Atom this peak belongs to.
    pub atom: Option<AtomId>,
    /// Assignment label, such as `C=O` or `M+H`.
    pub assignment: Option<String>,
}

/// A spectrum linked to a structure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Spectrum {
    /// Spectrum kind.
    pub kind: SpectrumKind,
    /// Display units.
    pub units: String,
    /// Peaks.
    #[serde(default)]
    pub peaks: Vec<SpectrumPeak>,
}

impl Spectrum {
    /// An empty spectrum.
    pub fn new(kind: SpectrumKind, units: impl Into<String>) -> Self {
        Self {
            kind,
            units: units.into(),
            peaks: Vec::new(),
        }
    }

    /// Add a peak.
    pub fn push(&mut self, peak: SpectrumPeak) {
        self.peaks.push(peak);
    }

    /// Peaks assigned to `atom`.
    pub fn assigned_to(&self, atom: AtomId) -> Vec<&SpectrumPeak> {
        self.peaks.iter().filter(|peak| peak.atom == Some(atom)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_can_be_assigned_to_atoms() {
        let mut spectrum = Spectrum::new(SpectrumKind::Nmr, "ppm");
        let atom = AtomId::new(0, 0);
        spectrum.push(SpectrumPeak {
            position: 7.26,
            intensity: 1.0,
            atom: Some(atom),
            assignment: Some("CHCl3".to_owned()),
        });
        assert_eq!(spectrum.assigned_to(atom).len(), 1);
        assert_eq!(spectrum.assigned_to(AtomId::new(1, 0)).len(), 0);
    }
}
