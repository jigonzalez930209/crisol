//! A piece of a drawing that can be copied and pasted.

use std::collections::{BTreeMap, BTreeSet};

use crisol_chem_core::{Atom, AtomId, Bond, ChemSelection, SelectionMode, to_smiles};

use crate::Chem2dError;
use crate::document::{ChemDocument, Molecule2D};

/// How far a paste lands from atoms already in the way, in ångström.
const OFFSET: f64 = 1.0;

/// Atoms, the bonds among them, and their isotopes.
#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    atoms: Vec<Atom>,
    bonds: Vec<Bond>,
    isotopes: Vec<(AtomId, u16)>,
}

impl Fragment {
    /// The selected atoms and the ends of the selected bonds, or `None` when nothing is
    /// selected.
    pub fn of_selection(molecule: &Molecule2D, selection: &ChemSelection) -> Option<Self> {
        let mut chosen = selection.atoms().iter().copied().collect::<BTreeSet<_>>();
        for bond in selection.bonds() {
            if let Some(bond) = molecule.bond(*bond) {
                chosen.extend([bond.a, bond.b]);
            }
        }
        let atoms = molecule
            .atoms
            .iter()
            .filter(|atom| chosen.contains(&atom.id))
            .cloned()
            .collect::<Vec<_>>();
        if atoms.is_empty() {
            return None;
        }
        Some(Self {
            bonds: molecule
                .bonds
                .iter()
                .filter(|bond| chosen.contains(&bond.a) && chosen.contains(&bond.b))
                .cloned()
                .collect(),
            isotopes: atoms
                .iter()
                .filter_map(|atom| Some((atom.id, molecule.isotope(atom.id)?)))
                .collect(),
            atoms,
        })
    }

    /// The fragment as SMILES, which other programs can paste.
    pub fn smiles(&self) -> String {
        let mut document = ChemDocument::new(crisol_chem_core::DocumentId::new(0), "");
        let mut selection = ChemSelection::new();
        match self.paste(&mut document, &mut selection, self.center()) {
            Ok(()) => to_smiles(&document.molecule),
            Err(_) => String::new(),
        }
    }

    fn center(&self) -> [f64; 2] {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for atom in &self.atoms {
            for axis in 0..2 {
                low[axis] = low[axis].min(atom.position[axis]);
                high[axis] = high[axis].max(atom.position[axis]);
            }
        }
        [0, 1].map(|axis| f64::midpoint(low[axis], high[axis]))
    }

    pub(crate) fn paste(
        &self,
        document: &mut ChemDocument,
        selection: &mut ChemSelection,
        center: [f64; 2],
    ) -> Result<(), Chem2dError> {
        let from = self.center();
        let mut shift = [center[0] - from[0], center[1] - from[1]];
        // A copy laid on atoms would be hard to tell from them: step aside until it is not.
        let covers = |shift: [f64; 2]| {
            self.atoms.iter().any(|atom| {
                document.molecule.atoms.iter().any(|other| {
                    (other.position[0] - atom.position[0] - shift[0])
                        .hypot(other.position[1] - atom.position[1] - shift[1])
                        < 0.7
                })
            })
        };
        for _ in 0..100 {
            if !covers(shift) {
                break;
            }
            shift = [shift[0] + OFFSET, shift[1] - OFFSET];
        }
        let mut ids = BTreeMap::new();
        for atom in &self.atoms {
            let position = [atom.position[0] + shift[0], atom.position[1] + shift[1], 0.0];
            let id = document.molecule.add_atom(atom.element, position);
            if let Some(added) = document.molecule.atom_mut(id) {
                added.charge = atom.charge;
                added.label.clone_from(&atom.label);
            }
            ids.insert(atom.id, id);
        }
        for (atom, mass_number) in &self.isotopes {
            if let Some(id) = ids.get(atom) {
                document.molecule.set_isotope(*id, Some(*mass_number));
            }
        }
        for bond in &self.bonds {
            let (Some(a), Some(b)) = (ids.get(&bond.a), ids.get(&bond.b)) else {
                continue;
            };
            let id = document.molecule.add_bond(*a, *b, bond.order)?;
            if let Some(added) = document.molecule.bonds.iter_mut().find(|added| added.id == id) {
                added.stereo = bond.stereo;
            }
        }
        selection.clear();
        for id in ids.values() {
            selection.select_atom(*id, SelectionMode::Add);
        }
        Ok(())
    }
}
