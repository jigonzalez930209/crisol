//! The egui-free chemistry model shared by the 2D editor and the 3D viewport.
//!
//! ```
//! use crisol_chem_model::{Atom, Molecule};
//! let mut molecule = Molecule::new();
//! let atom = molecule.add_atom(crisol_chem_model::Element::from_symbol("C").expect("carbon"), [0.0; 3]);
//! assert_eq!(molecule.atoms.len(), 1);
//! let _ = atom;
//! ```

#![forbid(unsafe_code)]

pub use crisol_chem_core::*;
