//! Building a molecule in 3D.
//!
//! [`Mol3dBuilder`] owns the molecule and keeps a [`Mol3dView`] showing it. Every edit
//! restores the hydrogens of the atoms it touched, can be undone, and raises
//! [`Mol3dBuilder::revision`] so that other views know to follow.

use std::sync::Arc;

use crisol_chem_core::{
    AtomId, BondId, BondOrder, BridgeError, Element, Molecule, SciFormBridge, add_hydrogens_to, bond_length,
    open_directions, target_valence,
};

use crate::scene::Mol3dScene;
use crate::view::Mol3dView;

mod widget;

#[cfg(test)]
mod tests;

/// The number of edits that can be undone.
const HISTORY: usize = 200;

/// What the primary button does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildTool {
    /// Orbit and select.
    Select,
    /// Place atoms, change elements, and draw bonds.
    #[default]
    Draw,
    /// Remove atoms and bonds.
    Erase,
    /// Drag atoms around.
    Move,
}

/// An interactive 3D structure builder.
pub struct Mol3dBuilder {
    /// The viewport. Its scene is rebuilt after every edit.
    pub view: Mol3dView,
    /// The active tool.
    pub tool: BuildTool,
    /// The element the draw tool places.
    pub element: Element,
    /// The order of the bonds the draw tool makes.
    pub order: BondOrder,
    molecule: Molecule,
    undo: Vec<Molecule>,
    redo: Vec<Molecule>,
    revision: u64,
    engine: Option<Arc<dyn SciFormBridge>>,
    drag: Option<widget::Drag>,
    /// Why the last clean-up failed.
    error: Option<String>,
}

impl Mol3dBuilder {
    /// A builder showing `molecule` as it is.
    pub fn new(molecule: Molecule) -> Self {
        Self {
            view: Mol3dView::new(Mol3dScene::from_molecule(&molecule)),
            tool: BuildTool::default(),
            element: Element::from_symbol("C").unwrap_or(Element::UNKNOWN),
            order: BondOrder::Single,
            molecule,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            engine: None,
            drag: None,
            error: None,
        }
    }

    /// Use `engine` to clean up geometry.
    #[must_use]
    pub fn with_engine(mut self, engine: Arc<dyn SciFormBridge>) -> Self {
        self.engine = Some(engine);
        self
    }

    /// The molecule being built.
    pub fn molecule(&self) -> &Molecule {
        &self.molecule
    }

    /// A counter that moves with every change of the molecule.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Show another molecule, as one undoable step.
    pub fn set_molecule(&mut self, molecule: Molecule) {
        self.checkpoint();
        self.molecule = molecule;
        self.changed();
    }

    /// Place an unbonded atom of the current element.
    pub fn add_atom_at(&mut self, position: [f64; 3]) -> AtomId {
        self.checkpoint();
        let id = self.molecule.add_atom(self.element, position);
        add_hydrogens_to(&mut self.molecule, id);
        self.changed();
        id
    }

    /// Turn `atom` into the current element. A hydrogen grows into a new atom at the
    /// proper distance from its parent.
    ///
    /// Returns `false` when there is nothing to change or the valence would not fit.
    pub fn set_element(&mut self, atom: AtomId) -> bool {
        let Some(current) = self.molecule.atom(atom).map(|atom| atom.element) else {
            return false;
        };
        if current == self.element {
            return false;
        }
        if let Some(parent) = self.hydrogen_parent(atom) {
            let toward = self.molecule.atom(atom).map(|atom| atom.position);
            return self.attach(parent, toward).is_some();
        }
        if !fits(self.element, 0, self.used_valence(atom)) {
            return false;
        }
        self.checkpoint();
        self.strip_hydrogens(atom);
        if let Some(target) = self.molecule.atom_mut(atom) {
            target.element = self.element;
            target.charge = 0;
        }
        self.molecule.set_isotope(atom, None);
        add_hydrogens_to(&mut self.molecule, atom);
        self.changed();
        true
    }

    /// Bond a new atom of the current element to `parent`, toward a point when given.
    ///
    /// Returns `None` when `parent` has no valence left for the bond.
    pub fn attach(&mut self, parent: AtomId, toward: Option<[f64; 3]>) -> Option<AtomId> {
        let (element, center, charge) = self
            .molecule
            .atom(parent)
            .map(|atom| (atom.element, atom.position, atom.charge))?;
        let added = bond_valence(self.order);
        if !fits(element, charge, self.used_valence(parent) + added) || !fits(self.element, 0, added) {
            return None;
        }
        self.checkpoint();
        self.strip_hydrogens(parent);
        let direction = toward
            .map(|point| [0, 1, 2].map(|axis| point[axis] - center[axis]))
            .filter(|delta| delta.iter().map(|value| value * value).sum::<f64>() > 1e-6)
            .or_else(|| open_directions(&self.molecule, parent, 1).first().copied())?;
        let length = direction.iter().map(|value| value * value).sum::<f64>().sqrt();
        let reach = bond_length(element, self.element, self.order) / length;
        let id = self.molecule.add_atom(
            self.element,
            [0, 1, 2].map(|axis| center[axis] + direction[axis] * reach),
        );
        let _ = self.molecule.add_bond(parent, id, self.order);
        add_hydrogens_to(&mut self.molecule, parent);
        add_hydrogens_to(&mut self.molecule, id);
        self.changed();
        Some(id)
    }

    /// Bond two atoms with the current order, or change the order of their bond.
    ///
    /// Returns `false` when the atoms have no valence left for it.
    pub fn connect(&mut self, a: AtomId, b: AtomId) -> bool {
        if a == b || self.molecule.atom(a).is_none() || self.molecule.atom(b).is_none() {
            return false;
        }
        let existing = self.molecule.bond_between(a, b).map(|bond| (bond.id, bond.order));
        if let Some((bond, order)) = existing {
            return order != self.order && self.set_order(bond, self.order);
        }
        if !self.room_for(a, self.order, 0) || !self.room_for(b, self.order, 0) {
            return false;
        }
        self.checkpoint();
        self.strip_hydrogens(a);
        self.strip_hydrogens(b);
        let _ = self.molecule.add_bond(a, b, self.order);
        add_hydrogens_to(&mut self.molecule, a);
        add_hydrogens_to(&mut self.molecule, b);
        self.changed();
        true
    }

    /// Give `bond` the current order or, when it has it, the next one that fits.
    pub fn cycle_bond(&mut self, bond: BondId) -> bool {
        let Some(order) = self.molecule.bond(bond).map(|bond| bond.order) else {
            return false;
        };
        if order != self.order && self.set_order(bond, self.order) {
            return true;
        }
        let cycle = [BondOrder::Single, BondOrder::Double, BondOrder::Triple];
        let start = cycle.iter().position(|candidate| *candidate == order).unwrap_or(2);
        (1..cycle.len()).any(|step| self.set_order(bond, cycle[(start + step) % cycle.len()]))
    }

    /// Remove an atom with its hydrogens. A hydrogen is left alone: it would grow back.
    pub fn erase_atom(&mut self, atom: AtomId) -> bool {
        if self.molecule.atom(atom).is_none() || self.hydrogen_parent(atom).is_some() {
            return false;
        }
        self.checkpoint();
        self.strip_hydrogens(atom);
        let neighbours = self.molecule.neighbors(atom);
        self.molecule.remove_atom(atom);
        for neighbour in neighbours {
            self.strip_hydrogens(neighbour);
            add_hydrogens_to(&mut self.molecule, neighbour);
        }
        self.changed();
        true
    }

    /// Break a bond between two atoms that are not hydrogens.
    pub fn erase_bond(&mut self, bond: BondId) -> bool {
        let Some((a, b)) = self.molecule.bond(bond).map(|bond| (bond.a, bond.b)) else {
            return false;
        };
        if self.hydrogen_parent(a).is_some() || self.hydrogen_parent(b).is_some() {
            return false;
        }
        self.checkpoint();
        self.molecule.remove_bond(bond);
        for atom in [a, b] {
            self.strip_hydrogens(atom);
            add_hydrogens_to(&mut self.molecule, atom);
        }
        self.changed();
        true
    }

    /// Raise or lower the formal charge of an atom that is not a hydrogen.
    pub fn change_charge(&mut self, atom: AtomId, delta: i8) -> bool {
        if self.hydrogen_parent(atom).is_some() {
            return false;
        }
        let Some((element, charge)) = self.molecule.atom(atom).map(|atom| (atom.element, atom.charge)) else {
            return false;
        };
        let charge = charge.saturating_add(delta);
        if !(-4..=4).contains(&charge) || !fits(element, charge, self.used_valence(atom)) {
            return false;
        }
        self.checkpoint();
        self.strip_hydrogens(atom);
        if let Some(target) = self.molecule.atom_mut(atom) {
            target.charge = charge;
        }
        add_hydrogens_to(&mut self.molecule, atom);
        self.changed();
        true
    }

    /// Let the engine relax the geometry.
    ///
    /// # Errors
    /// When there is no engine, or it rejects the molecule.
    pub fn clean_up(&mut self) -> Result<(), BridgeError> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| BridgeError::Unavailable("no geometry engine was given".to_owned()))?;
        let relaxed = engine.optimize(&self.molecule)?;
        self.set_molecule(relaxed);
        Ok(())
    }

    /// Undo the last edit.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.molecule, previous));
        self.changed();
        true
    }

    /// Redo the last undone edit.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.molecule, next));
        self.changed();
        true
    }

    /// Move an atom, carrying its hydrogens, without recording a step.
    fn shift(&mut self, atom: AtomId, position: [f64; 3]) {
        let Some(from) = self.molecule.atom(atom).map(|atom| atom.position) else {
            return;
        };
        let delta = [0, 1, 2].map(|axis| position[axis] - from[axis]);
        let mut moved = self.hydrogens_of(atom);
        moved.push(atom);
        for id in moved {
            if let Some(atom) = self.molecule.atom_mut(id) {
                atom.position = [0, 1, 2].map(|axis| atom.position[axis] + delta[axis]);
            }
        }
        self.changed();
    }

    fn checkpoint(&mut self) {
        if self.undo.len() >= HISTORY {
            self.undo.remove(0);
        }
        self.undo.push(self.molecule.clone());
        self.redo.clear();
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.error = None;
        self.view.scene = Mol3dScene::from_molecule(&self.molecule).with_cell_of(&self.view.scene);
        self.view.reset_index();
        self.view.selection.clear();
    }

    /// The heavy atom a plain hydrogen hangs from. Isotopes and charged hydrogens, and
    /// the atoms of an H₂ molecule, are atoms in their own right.
    fn hydrogen_parent(&self, atom: AtomId) -> Option<AtomId> {
        let target = self.molecule.atom(atom)?;
        if target.element.atomic_number() != 1 || target.charge != 0 || self.molecule.isotope(atom).is_some() {
            return None;
        }
        let neighbours = self.molecule.neighbors(atom);
        let [parent] = neighbours.as_slice() else {
            return None;
        };
        (self.molecule.atom(*parent)?.element.atomic_number() != 1).then_some(*parent)
    }

    fn hydrogens_of(&self, atom: AtomId) -> Vec<AtomId> {
        self.molecule
            .neighbors(atom)
            .into_iter()
            .filter(|other| self.hydrogen_parent(*other) == Some(atom))
            .collect()
    }

    fn strip_hydrogens(&mut self, atom: AtomId) {
        for hydrogen in self.hydrogens_of(atom) {
            self.molecule.remove_atom(hydrogen);
        }
    }

    /// The valence taken by bonds to anything but the replaceable hydrogens.
    fn used_valence(&self, atom: AtomId) -> f64 {
        let replaceable = self.hydrogens_of(atom);
        self.molecule
            .neighbors(atom)
            .into_iter()
            .filter(|other| !replaceable.contains(other))
            .filter_map(|other| self.molecule.bond_between(atom, other))
            .map(|bond| bond_valence(bond.order))
            .sum()
    }

    /// Whether `atom` can take a bond of `order` in place of one worth `freed`.
    fn room_for(&self, atom: AtomId, order: BondOrder, freed: u8) -> bool {
        self.molecule.atom(atom).is_some_and(|target| {
            let used = self.used_valence(atom) - f64::from(freed) + bond_valence(order);
            fits(target.element, target.charge, used)
        })
    }

    fn set_order(&mut self, bond: BondId, order: BondOrder) -> bool {
        let Some((a, b, old)) = self.molecule.bond(bond).map(|bond| (bond.a, bond.b, bond.order)) else {
            return false;
        };
        let fits_at = |atom: AtomId| {
            self.molecule.atom(atom).is_some_and(|target| {
                let used = self.used_valence(atom) - bond_valence(old) + bond_valence(order);
                fits(target.element, target.charge, used)
            })
        };
        if self.hydrogen_parent(a).is_some() || self.hydrogen_parent(b).is_some() || !fits_at(a) || !fits_at(b) {
            return false;
        }
        self.checkpoint();
        self.strip_hydrogens(a);
        self.strip_hydrogens(b);
        self.molecule.remove_bond(bond);
        let _ = self.molecule.add_bond(a, b, order);
        add_hydrogens_to(&mut self.molecule, a);
        add_hydrogens_to(&mut self.molecule, b);
        self.changed();
        true
    }
}

fn bond_valence(order: BondOrder) -> f64 {
    f64::from(order.order())
}

/// Whether an element can use `valence`. Elements with no common valence, such as metals,
/// accept any.
fn fits(element: Element, charge: i8, valence: f64) -> bool {
    target_valence(element, charge).is_none_or(|target| valence <= f64::from(target) + 0.5)
}
