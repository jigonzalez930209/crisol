# crisol-sciform

3D coordinates for [Crisol](https://github.com/jigonzalez930209/crisol) molecules, computed by
[`sci-form`](https://crates.io/crates/sci-form). It implements the `SciFormBridge` trait of
`crisol-chem-model`, so a 2D drawing can become a 3D model with no external program.

```rust
use crisol_chem_core::{BondOrder, Element, Molecule, SciFormBridge};
use crisol_sciform::SciForm;

let mut ethanol = Molecule::new();
let carbon = Element::from_symbol("C").expect("carbon");
let oxygen = Element::from_symbol("O").expect("oxygen");
let a = ethanol.add_atom(carbon, [0.0; 3]);
let b = ethanol.add_atom(carbon, [1.0, 0.0, 0.0]);
let c = ethanol.add_atom(oxygen, [2.0, 0.0, 0.0]);
ethanol.add_bond(a, b, BondOrder::Single).expect("bond");
ethanol.add_bond(b, c, BondOrder::Single).expect("bond");

let shaped = SciForm::default().embed(&ethanol).expect("3D coordinates");
assert_eq!(shaped.atoms.len(), 9); // three heavy atoms and six hydrogens
```

## Limits

- Chirality comes from wedges and hashes, cis or trans from the drawn geometry. A centre
  inside fused rings that `sci-form` cannot satisfy makes `embed` fail rather than guess.
- Aromatic N, O, S and Se written without a Kekulé structure keep the hydrogens they were
  given: draw `[nH]` explicitly.
