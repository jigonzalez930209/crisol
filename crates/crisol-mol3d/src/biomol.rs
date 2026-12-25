//! Protein backbone traces, cartoon ribbons, and non-covalent interactions.

use std::collections::{BTreeMap, BTreeSet};

use crisol_chem_core::AtomId;

use crate::math::Vec3;
use crate::representation::vdw_radius;
use crate::scene::{Atom3D, Mol3dScene};

mod aromatic;
mod backbone;

pub use backbone::{backbone_traces, ribbon_mesh, ribbon_meshes};

/// Secondary-structure assignment of one residue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SecondaryStructure {
    /// Alpha helix.
    Helix,
    /// Beta strand.
    Sheet,
    /// Unstructured loop.
    #[default]
    Loop,
}

/// One CA trace, ordered by residue number.
#[derive(Clone, Debug, PartialEq)]
pub struct BackboneTrace {
    /// Chain identifier.
    pub chain: String,
    /// CA positions.
    pub points: Vec<Vec3>,
    /// Residue identifiers matching `points`.
    pub residues: Vec<(String, i32)>,
    /// Per-residue secondary structure.
    pub secondary: Vec<SecondaryStructure>,
}

/// A triangle mesh for a cartoon ribbon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RibbonMesh {
    /// Vertices.
    pub vertices: Vec<Vec3>,
    /// Triangles as vertex indices.
    pub triangles: Vec<[usize; 3]>,
    /// Per-vertex secondary structure, for coloring.
    pub secondary: Vec<SecondaryStructure>,
}

/// A non-covalent interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InteractionKind {
    /// N/O/F donor to N/O/F acceptor.
    HydrogenBond,
    /// Parallel aromatic ring stacking.
    PiStacking,
    /// Oppositely charged side chains.
    SaltBridge,
    /// Non-bonded atoms closer than their van der Waals contact.
    ShortContact,
}

impl InteractionKind {
    /// A short label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::HydrogenBond => "H-bond",
            Self::PiStacking => "π–π",
            Self::SaltBridge => "salt bridge",
            Self::ShortContact => "short contact",
        }
    }
}

/// One detected interaction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interaction {
    /// Interaction class.
    pub kind: InteractionKind,
    /// First atom.
    pub a: AtomId,
    /// Second atom.
    pub b: AtomId,
    /// Distance in Angstrom.
    pub distance: f64,
}

/// Detect hydrogen bonds, π–π stacking, salt bridges, and short contacts.
///
/// Atoms within three bonds of each other are never paired: the ends of a bond angle
/// (1-3) and of a torsion (1-4) sit closer than a van der Waals contact by construction,
/// so counting them reported every angle of every residue as a clash.
pub fn detect_interactions(scene: &Mol3dScene) -> Vec<Interaction> {
    let mut interactions = Vec::new();
    let mut adjacency = BTreeMap::<AtomId, Vec<AtomId>>::new();
    for bond in &scene.bonds {
        adjacency.entry(bond.a).or_default().push(bond.b);
        adjacency.entry(bond.b).or_default().push(bond.a);
    }
    let is_acceptor = |atom: &Atom3D| matches!(atom.element.symbol(), "N" | "O" | "F");
    let is_donor = |atom: &Atom3D| matches!(atom.element.symbol(), "N" | "O" | "F");
    // The longest interaction reaches 4.6 A (a salt bridge is 4.0, a contact under the sum
    // of two van der Waals radii), so cells of 5 A put every candidate in a neighbouring
    // cell. The all-pairs loop was quadratic and froze on a protein.
    const CELL: f64 = 5.0;
    let cell_of = |position: Vec3| {
        (
            (position.x / CELL).floor() as i64,
            (position.y / CELL).floor() as i64,
            (position.z / CELL).floor() as i64,
        )
    };
    let mut cells = std::collections::HashMap::<(i64, i64, i64), Vec<usize>>::new();
    for (index, atom) in scene.atoms.iter().enumerate() {
        let finite = atom.position.x.is_finite() && atom.position.y.is_finite() && atom.position.z.is_finite();
        if finite && atom.element.symbol() != "H" {
            cells.entry(cell_of(atom.position)).or_default().push(index);
        }
    }
    let mut pairs = Vec::<(usize, usize)>::new();
    const MAX_PAIRS: usize = 2_000_000;
    for (index, left) in scene.atoms.iter().enumerate() {
        if left.element.symbol() == "H"
            || !left.position.x.is_finite()
            || !left.position.y.is_finite()
            || !left.position.z.is_finite()
        {
            continue;
        }
        let (cx, cy, cz) = cell_of(left.position);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let neighbor = (cx.saturating_add(dx), cy.saturating_add(dy), cz.saturating_add(dz));
                    if let Some(bucket) = cells.get(&neighbor) {
                        pairs.extend(
                            bucket
                                .iter()
                                .filter(|other| **other > index)
                                .map(|other| (index, *other)),
                        );
                        if pairs.len() >= MAX_PAIRS {
                            break;
                        }
                    }
                }
                if pairs.len() >= MAX_PAIRS {
                    break;
                }
            }
            if pairs.len() >= MAX_PAIRS {
                break;
            }
        }
        if pairs.len() >= MAX_PAIRS {
            break;
        }
    }
    pairs.sort_unstable();
    for (left_index, right_index) in pairs {
        if interactions.len() >= MAX_PAIRS {
            break;
        }
        let (left, right) = (&scene.atoms[left_index], &scene.atoms[right_index]);
        let distance = (left.position - right.position).length();
        if distance > 4.6 || within_bonds(&adjacency, left.id, right.id, 3) {
            continue;
        }
        // Charged side chains also pass as donor and acceptor: ask about the charges first.
        if is_salt_bridge(left, right) && distance <= 4.0 {
            interactions.push(Interaction {
                kind: InteractionKind::SaltBridge,
                a: left.id,
                b: right.id,
                distance,
            });
            continue;
        }
        if is_donor(left) && is_acceptor(right) && (2.4..=3.5).contains(&distance) {
            interactions.push(Interaction {
                kind: InteractionKind::HydrogenBond,
                a: left.id,
                b: right.id,
                distance,
            });
            continue;
        }
        let contact = vdw_radius(left.element) + vdw_radius(right.element) - 0.55;
        if distance < contact && left.element != crisol_chem_core::Element::UNKNOWN {
            interactions.push(Interaction {
                kind: InteractionKind::ShortContact,
                a: left.id,
                b: right.id,
                distance,
            });
        }
    }
    for (first, second) in aromatic_pairs(scene) {
        interactions.push(Interaction {
            kind: InteractionKind::PiStacking,
            a: first.0,
            b: second.0,
            distance: (first.1 - second.1).length(),
        });
    }
    interactions
}

/// Whether `from` reaches `to` through at most `depth` bonds.
fn within_bonds(adjacency: &BTreeMap<AtomId, Vec<AtomId>>, from: AtomId, to: AtomId, depth: usize) -> bool {
    const MAX_VISITED: usize = 4096;
    let mut frontier = vec![from];
    let mut seen = BTreeSet::from([from]);
    for _ in 0..depth {
        let mut next = Vec::new();
        for atom in &frontier {
            for neighbor in adjacency.get(atom).into_iter().flatten() {
                if *neighbor == to {
                    return true;
                }
                if seen.len() >= MAX_VISITED {
                    return false;
                }
                if seen.insert(*neighbor) {
                    next.push(*neighbor);
                }
            }
        }
        if next.is_empty() {
            return false;
        }
        frontier = next;
    }
    false
}

fn is_salt_bridge(left: &Atom3D, right: &Atom3D) -> bool {
    let acidic = |atom: &Atom3D| {
        atom.residue.as_ref().is_some_and(|residue| {
            matches!(residue.name.as_str(), "ASP" | "GLU")
                && matches!(atom.label.as_deref(), Some("OD1" | "OD2" | "OE1" | "OE2"))
        })
    };
    let basic = |atom: &Atom3D| {
        atom.residue.as_ref().is_some_and(|residue| {
            matches!(residue.name.as_str(), "LYS" | "ARG" | "HIS")
                && matches!(atom.label.as_deref(), Some("NZ" | "NH1" | "NH2" | "ND1" | "NE2"))
        })
    };
    (acidic(left) && basic(right)) || (basic(left) && acidic(right))
}

use aromatic::aromatic_pairs;

#[cfg(test)]
mod tests;
