//! Keeping a 2D drawing and a 3D model of one structure in step.
//!
//! [`StructureLink`] watches a [`Chem2dEditor`] and the revision of a 3D model. A change
//! of chemistry in the drawing asks the engine for a new 3D shape; a change of the model
//! is flattened back into the drawing with [`flatten`].

use std::collections::{BTreeMap, BTreeSet};

use crisol_chem_core::stereo::{can_be_cis_or_trans, clockwise, same_side};
use crisol_chem_core::{AtomId, BondStereo, BridgeError, Molecule, SciFormBridge, to_smiles_with_order};

use crate::document::Molecule2D;
use crate::editor::Chem2dEditor;
use crate::layout::{Side, arrange, is_misdrawn, mark_misdrawn};
use crate::smiles::stereo::{mark_center, mirror_side};

/// What the caller has to do after [`StructureLink::sync`].
#[derive(Debug)]
#[non_exhaustive]
pub enum LinkUpdate {
    /// Both views already agree.
    Nothing,
    /// Show this model in the 3D view, then call [`StructureLink::model_shown`].
    Model(Molecule),
}

/// The state both views were last in.
#[derive(Debug, Default)]
pub struct StructureLink {
    drawing: (String, Vec<AtomId>),
    model_revision: u64,
}

impl StructureLink {
    /// A link between an empty drawing and a model at revision zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Carry over whatever changed since the last call. The drawing wins when both did.
    ///
    /// # Errors
    /// When the engine cannot shape the drawing. The same drawing is not tried again.
    pub fn sync(
        &mut self,
        editor: &mut Chem2dEditor,
        model: &Molecule,
        model_revision: u64,
        engine: &dyn SciFormBridge,
    ) -> Result<LinkUpdate, BridgeError> {
        let drawing = signature(&editor.document.molecule);
        if drawing != self.drawing {
            self.drawing = drawing;
            self.model_revision = model_revision;
            let molecule: &Molecule = &editor.document.molecule;
            if molecule.atoms.is_empty() {
                return Ok(LinkUpdate::Model(Molecule::new()));
            }
            let shaped = engine.conformers(molecule, 1)?.into_iter().next();
            return Ok(shaped.map_or(LinkUpdate::Nothing, LinkUpdate::Model));
        }
        if model_revision != self.model_revision {
            self.model_revision = model_revision;
            let drawn = flatten(model, &editor.document.molecule);
            if signature(&drawn) != self.drawing {
                editor.set_molecule(drawn);
                self.drawing = signature(&editor.document.molecule);
            }
        }
        Ok(LinkUpdate::Nothing)
    }

    /// Note the revision the 3D view reached by showing [`LinkUpdate::Model`].
    pub fn model_shown(&mut self, revision: u64) {
        self.model_revision = revision;
    }
}

/// The chemistry of a drawing: it changes with what is drawn, not with where.
fn signature(molecule: &Molecule) -> (String, Vec<AtomId>) {
    to_smiles_with_order(molecule)
}

/// Whether `atom` is a hydrogen a drawing leaves implied.
fn is_plain_hydrogen(molecule: &Molecule, atom: AtomId) -> bool {
    let Some(found) = molecule.atom(atom) else {
        return false;
    };
    let neighbours = molecule.neighbors(atom);
    found.element.atomic_number() == 1
        && found.charge == 0
        && molecule.isotope(atom).is_none()
        && neighbours.len() == 1
        && molecule
            .atom(neighbours[0])
            .is_some_and(|parent| parent.element.atomic_number() != 1)
}

/// Draw a 3D `model`, keeping the coordinates `previous` had for its atoms.
///
/// Plain hydrogens are left implied, ids are kept, and the chirality and cis or trans of
/// the model are drawn as wedges and sides.
pub fn flatten(model: &Molecule, previous: &Molecule2D) -> Molecule2D {
    let hydrogens = model
        .atoms
        .iter()
        .map(|atom| atom.id)
        .filter(|id| is_plain_hydrogen(model, *id))
        .collect::<BTreeSet<_>>();
    let mut drawn = model.clone();
    for hydrogen in &hydrogens {
        drawn.remove_atom(*hydrogen);
    }
    let mut new_atoms = false;
    for atom in &mut drawn.atoms {
        atom.position = match previous.atom(atom.id) {
            Some(known) => known.position,
            None => {
                new_atoms = true;
                [atom.position[0], atom.position[1], 0.0]
            }
        };
    }
    let pairs = |molecule: &Molecule| {
        molecule
            .bonds
            .iter()
            .map(|bond| (bond.a.min(bond.b), bond.a.max(bond.b)))
            .collect::<BTreeSet<_>>()
    };
    let rearranged = new_atoms || pairs(&drawn) != pairs(previous) || drawn.atoms.len() != previous.atoms.len();
    for bond in &mut drawn.bonds {
        bond.stereo = BondStereo::None;
    }
    let mut drawn = Molecule2D::from_core(drawn);
    let sides = model_sides(model, &drawn);
    if rearranged {
        arrange(&mut drawn, &sides, true);
    }
    for side in &sides {
        if same_side(&drawn, side.a, side.b, side.near, side.far).is_some_and(|together| together != side.together) {
            mirror_side(&mut drawn, side.a, side.b);
        }
    }
    // A double bond inside a ring changes the shape of the ring.
    if is_misdrawn(&drawn, &sides) {
        arrange(&mut drawn, &sides, true);
        mark_misdrawn(&mut drawn, &sides);
    }
    draw_centers(model, &hydrogens, &mut drawn);
    drawn
}

/// The cis or trans of the model's double bonds.
fn model_sides(model: &Molecule, drawn: &Molecule2D) -> Vec<Side> {
    let substituent = |end: AtomId, other: AtomId| drawn.neighbors(end).into_iter().find(|id| *id != other);
    drawn
        .bonds
        .iter()
        .filter(|bond| can_be_cis_or_trans(drawn, bond.id))
        .filter_map(|bond| {
            let (near, far) = (substituent(bond.a, bond.b)?, substituent(bond.b, bond.a)?);
            Some(Side {
                a: bond.a,
                b: bond.b,
                near,
                far,
                together: same_side(model, bond.a, bond.b, near, far)?,
            })
        })
        .collect()
}

/// Wedge the centres whose neighbours all differ.
fn draw_centers(model: &Molecule, hydrogens: &BTreeSet<AtomId>, drawn: &mut Molecule2D) {
    let classes = classes(model);
    for atom in &model.atoms {
        let neighbours = model.neighbors(atom.id);
        let distinct = neighbours
            .iter()
            .filter_map(|id| classes.get(id))
            .collect::<BTreeSet<_>>();
        // Lone pairs make nitrogen and oxygen flip too freely to mark.
        if neighbours.len() != 4 || distinct.len() != 4 || drawn.atom(atom.id).is_none() {
            continue;
        }
        let order = neighbours
            .iter()
            .map(|id| (!hydrogens.contains(id)).then_some(*id))
            .collect::<Vec<_>>();
        let Ok(order) = <[Option<AtomId>; 4]>::try_from(order) else {
            continue;
        };
        if let Some(wanted) = clockwise(model, atom.id, &order) {
            mark_center(drawn, atom.id, &order, wanted);
        }
    }
}

/// Atoms with equal numbers are alike as far as their surroundings tell them apart.
fn classes(molecule: &Molecule) -> BTreeMap<AtomId, usize> {
    let rank = |keys: Vec<(AtomId, Vec<usize>)>| {
        let order = keys.iter().map(|(_, key)| key.clone()).collect::<BTreeSet<_>>();
        let order = order.into_iter().collect::<Vec<_>>();
        keys.into_iter()
            .map(|(id, key)| (id, order.binary_search(&key).unwrap_or_default()))
            .collect::<BTreeMap<_, _>>()
    };
    let mut classes = rank(
        molecule
            .atoms
            .iter()
            .map(|atom| {
                let key = vec![
                    usize::from(atom.element.atomic_number()),
                    usize::from(molecule.isotope(atom.id).unwrap_or(0)),
                    atom.charge.unsigned_abs().into(),
                ];
                (atom.id, key)
            })
            .collect(),
    );
    // Each round looks one bond further.
    for _ in 0..molecule.atoms.len().min(32) {
        classes = rank(
            molecule
                .atoms
                .iter()
                .map(|atom| {
                    let mut around = molecule
                        .neighbors(atom.id)
                        .iter()
                        .filter_map(|id| classes.get(id).copied())
                        .collect::<Vec<_>>();
                    around.sort_unstable();
                    around.insert(0, classes.get(&atom.id).copied().unwrap_or_default());
                    (atom.id, around)
                })
                .collect(),
        );
    }
    classes
}
