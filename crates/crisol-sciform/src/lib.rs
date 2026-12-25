//! 3D coordinates for Crisol molecules, computed by `sci-form`.
//!
//! [`SciForm::embed`] turns a connectivity (a 2D drawing, a SMILES) into a 3D conformer;
//! [`SciFormBridge::optimize`] relaxes a structure that is already three-dimensional.
//! Both keep the ids of the atoms they were given and append the missing hydrogens.
//! Embedding also keeps the chirality and the cis or trans the drawing states.

#![doc = include_str!("../README.md")]

mod stereo;

use crisol_chem_core::{AtomId, BridgeError, Element, Molecule, SciFormBridge, to_smiles_with_order};

pub use crisol_chem_core::add_hydrogens;
use sci_form_core::graph::Molecule as Graph;
use sci_form_ff::forcefield::builder::build_uff_force_field;
use sci_form_ff::optimization::bfgs::RustBfgsEngine;

/// Space left between fragments that are not bonded to each other, in ångström.
const FRAGMENT_GAP: f64 = 2.0;

/// The `sci-form` engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SciForm {
    /// Seed of the random embedding: the same seed gives the same conformer.
    pub seed: u64,
    /// Iteration limit of the geometry optimization.
    pub max_iterations: usize,
}

impl Default for SciForm {
    fn default() -> Self {
        Self {
            seed: 42,
            max_iterations: 500,
        }
    }
}

impl SciForm {
    /// Give `molecule` 3D coordinates, ignoring the ones it has, and add its hydrogens.
    ///
    /// # Errors
    /// When an element is unknown or `sci-form` cannot embed the structure.
    pub fn embed(&self, molecule: &Molecule) -> Result<Molecule, BridgeError> {
        check(molecule)?;
        let mut shaped = molecule.clone();
        add_hydrogens(&mut shaped);
        let centers = stereo::centers(molecule);
        let ring_bonds = stereo::ring_bonds(molecule);
        let mut offset = 0.0;
        // The engine reads the drawing itself: its wedges give the chirality, which
        // hydrogens placed in the drawing plane would blur.
        for fragment in fragments(molecule) {
            let (mut graph, ids) = graph_of(&fragment, &shaped)?;
            let own_bonds = stereo::forget_bond_stereo(&mut graph, &ids, &ring_bonds);
            let own = centers
                .iter()
                .filter(|center| ids.contains(&center.atom))
                .collect::<Vec<_>>();
            let points = self.place(&mut graph, &ids, &mut shaped, &own, &own_bonds)?;
            if !own_bonds.iter().all(|bond| bond.is_kept(&shaped)) {
                return Err(BridgeError::Failed(
                    "the cis or trans of a double bond in a ring could not be kept".to_owned(),
                ));
            }
            // Fragments are embedded one by one, so they are set side by side.
            let low = points.iter().map(|point| point[0]).fold(f64::INFINITY, f64::min);
            let high = points.iter().map(|point| point[0]).fold(f64::NEG_INFINITY, f64::max);
            for id in &ids {
                if let Some(atom) = shaped.atom_mut(*id) {
                    atom.position[0] += offset - low;
                }
            }
            offset += high - low + FRAGMENT_GAP;
        }
        stereo::turn_double_bonds(molecule, &mut shaped);
        if !stereo::kept(&shaped, &centers) {
            return Err(BridgeError::Failed(
                "the chirality of the drawing could not be kept".to_owned(),
            ));
        }
        Ok(shaped)
    }

    /// Embed one fragment into the atoms `ids` of `shaped`, retrying while a centre has
    /// the wrong hand or a double bond of a ring the wrong sides, and return the positions.
    fn place(
        &self,
        graph: &mut Graph,
        ids: &[AtomId],
        shaped: &mut Molecule,
        centers: &[&stereo::Center],
        ring_bonds: &[&stereo::RingBond],
    ) -> Result<Vec<[f64; 3]>, BridgeError> {
        /// A flipped tag settles on the second try; the third is slack.
        const ATTEMPTS: usize = 3;
        for attempt in 1.. {
            let coordinates =
                sci_form_conformer::conformer::generate_3d_conformer(graph, self.seed).map_err(BridgeError::Failed)?;
            let points = (0..ids.len())
                .map(|row| [0, 1, 2].map(|axis| f64::from(coordinates[(row, axis)])))
                .collect::<Vec<_>>();
            for (id, point) in ids.iter().zip(&points) {
                if let Some(atom) = shaped.atom_mut(*id) {
                    atom.position = *point;
                }
            }
            let turned = stereo::retag(graph, ids, shaped, centers);
            if !(stereo::retag_bonds(graph, ids, shaped, ring_bonds) || turned) || attempt == ATTEMPTS {
                return Ok(points);
            }
        }
        unreachable!("the loop returns on its last attempt")
    }
}

impl SciFormBridge for SciForm {
    fn optimize(&self, molecule: &Molecule) -> Result<Molecule, BridgeError> {
        check(molecule)?;
        let mut shaped = molecule.clone();
        add_hydrogens(&mut shaped);
        for fragment in fragments(&shaped) {
            // A lone atom has no geometry to relax.
            if fragment.atoms.len() < 2 {
                continue;
            }
            let (graph, ids) = graph_of(&fragment, &fragment)?;
            let mut coordinates = ids
                .iter()
                .filter_map(|id| fragment.atom(*id))
                .flat_map(|atom| atom.position)
                .collect::<Vec<_>>();
            let force_field = build_uff_force_field(&graph);
            let engine = RustBfgsEngine {
                iter_limit_max: self.max_iterations,
                ..RustBfgsEngine::default()
            };
            let (energy, _) = engine.execute_minimization(&mut coordinates, |point, gradient| {
                force_field.compute_system_energy_and_gradients(point, gradient)
            });
            if !energy.is_finite() || coordinates.iter().any(|value| !value.is_finite()) {
                return Err(BridgeError::Failed("the optimization diverged".to_owned()));
            }
            for (id, point) in ids.iter().zip(coordinates.chunks_exact(3)) {
                if let Some(atom) = shaped.atom_mut(*id) {
                    atom.position = [point[0], point[1], point[2]];
                }
            }
        }
        Ok(shaped)
    }

    fn conformers(&self, molecule: &Molecule, count: usize) -> Result<Vec<Molecule>, BridgeError> {
        (0..count)
            .map(|index| {
                let seeded = Self {
                    seed: self.seed.wrapping_add(index as u64),
                    ..*self
                };
                seeded.embed(molecule)
            })
            .collect()
    }
}

fn check(molecule: &Molecule) -> Result<(), BridgeError> {
    if molecule.atoms.is_empty() {
        return Err(BridgeError::InvalidInput("the molecule has no atoms".to_owned()));
    }
    if molecule.atoms.iter().any(|atom| atom.element == Element::UNKNOWN) {
        return Err(BridgeError::InvalidInput(
            "the molecule has an unknown element".to_owned(),
        ));
    }
    Ok(())
}

/// The bonded pieces of `molecule`, each keeping the original ids.
fn fragments(molecule: &Molecule) -> Vec<Molecule> {
    let mut seen = std::collections::BTreeSet::<AtomId>::new();
    let mut pieces = Vec::new();
    for start in &molecule.atoms {
        if !seen.insert(start.id) {
            continue;
        }
        let mut members = std::collections::BTreeSet::from([start.id]);
        let mut pending = vec![start.id];
        while let Some(id) = pending.pop() {
            for bond in &molecule.bonds {
                let other = match id {
                    id if id == bond.a => bond.b,
                    id if id == bond.b => bond.a,
                    _ => continue,
                };
                if seen.insert(other) {
                    members.insert(other);
                    pending.push(other);
                }
            }
        }
        let mut piece = molecule.clone();
        piece.atoms.retain(|atom| members.contains(&atom.id));
        piece
            .bonds
            .retain(|bond| members.contains(&bond.a) && members.contains(&bond.b));
        pieces.push(piece);
    }
    pieces
}

/// The `sci-form` graph of one fragment, and the id behind each of its atoms.
///
/// The hydrogens `fragment` only implies get the ids of those `full` has for them.
fn graph_of(fragment: &Molecule, full: &Molecule) -> Result<(Graph, Vec<AtomId>), BridgeError> {
    let mut plain = fragment.clone();
    // Isotopes change no geometry, and leaving them out keeps the SMILES simple.
    for atom in &fragment.atoms {
        plain.set_isotope(atom.id, None);
    }
    let (smiles, mut ids) = to_smiles_with_order(&plain);
    let graph = Graph::from_smiles_all(&smiles).map_err(BridgeError::InvalidInput)?;
    let mismatch =
        || BridgeError::InvalidInput(format!("sci-form reads {smiles} with a different number of hydrogens"));
    let nodes = graph.graph.node_indices().collect::<Vec<_>>();
    let written = ids.len();
    for node in nodes.iter().skip(written) {
        let parent = graph
            .graph
            .neighbors(*node)
            .find(|other| other.index() < written)
            .and_then(|other| ids.get(other.index()).copied())
            .ok_or_else(mismatch)?;
        let hydrogen = full
            .neighbors(parent)
            .into_iter()
            .find(|id| fragment.atom(*id).is_none() && !ids.contains(id))
            .ok_or_else(mismatch)?;
        ids.push(hydrogen);
    }
    // Every hydrogen the drawing implies must have found its place.
    let expected = full
        .atoms
        .iter()
        .filter(|atom| {
            fragment.atom(atom.id).is_some()
                || full
                    .neighbors(atom.id)
                    .iter()
                    .any(|other| fragment.atom(*other).is_some())
        })
        .count();
    if ids.len() != expected {
        return Err(mismatch());
    }
    // A ring drawn with alternating bonds is still aromatic, and must embed regular.
    let graph = sci_form_core::rings::aromaticity::perceived_aromaticity(&graph).unwrap_or(graph);
    Ok((graph, ids))
}
