# Chemistry plugins

> A shared molecular document model, a 2D structure editor, and a 3D molecular and crystal viewer, published as three companion crates with the library. Live page: <https://jigonzalez930209.github.io/crisol/guide/chemistry.html>

Four optional crates add chemistry to a Crisol application. They are plugins in
the sense that the library does not depend on them: add the ones you need, drive them from
your own `Command` enum, and leave the rest out.

| Crate | Version | What it is | Depends on |
|---|---|---|---|
| `crisol-chem-core` | `1.2.0` | The egui-free document model, ids, selection bus, events, bridges, reactions, spectra, and background jobs | `serde` |
| `crisol-chem-model` | `1.19.0` | The stable model facade shared by the two views; re-exports `chem-core` | `chem-core` |
| `crisol-chem2d` | `1.2.0` | A 2D structure editor, SMILES and molfile readers, properties, and SVG/PNG export | `chem-model`, `egui` |
| `crisol-mol3d` | `1.2.0` | A 3D molecular, biomolecular, and crystal viewer with an offscreen renderer | `chem-model`, `egui` |

```toml
[dependencies]
crisol-chem2d = "1.2"    # 2D editor; brings chem-model and chem-core
crisol-mol3d = "1.2"     # add the `gpu` feature for the wgpu renderer
```

The views depend on `crisol-chem-model`, not on each other. A headless service can use the
model (or `crisol-chem-core` directly) without pulling egui. `chem2d` and `mol3d` use the
same atoms, bonds, selection, and document id, so a 2D editor and a 3D viewer can show one
molecule and stay in step. Both build for `wasm32-unknown-unknown`.

## The shared model (`chem-core` and `chem-model`)

```rust
use crisol_chem_core::{BondOrder, ChemDocument, DocumentId, Element};

let mut document = ChemDocument::new(DocumentId::new(1), "water");
let oxygen = document
    .molecule
    .add_atom(Element::from_symbol("O").expect("oxygen"), [0.0, 0.0, 0.0]);
let hydrogen = document
    .molecule
    .add_atom(Element::from_symbol("H").expect("hydrogen"), [0.96, 0.0, 0.0]);
document.molecule.add_bond(oxygen, hydrogen, BondOrder::Single)?;
document.molecule.validate()?; // finite coordinates, live atoms and bonds
```

- **Ids are generational.** `AtomId` and `BondId` carry a slot and a generation, so an id
  kept after its atom was removed never resolves to the atom that reused the slot.
  Removing an atom frees its bonds' slots as well.
- **A selection bus** (`ChemSelection`, `SelectionMode`) and typed events
  (`ChemEvent`, `EventQueue`) connect the 2D and 3D panels. `EventQueue::with_waker` calls
  `request_repaint` when an event arrives.
- **Background jobs** (`JobQueue`, `Job`, `JobHandle`, `CancellationToken`) run
  conformer or surface work off the UI thread with progress and cooperative cancellation.
  A job that panics reports `JobError::Failed("the job panicked: …")` and still wakes the UI.
- **Bridges.** `SciFormBridge` and `XtalBridge` define the boundary to `sci-form` and
  `xtalforge-core`. The crate never links them; the application supplies an implementation.

## Reactions and spectra

Reaction schemes and spectra live in the model, not in the views. A scheme references
structure ids and carries conditions; a spectrum links each peak to an atom.

```rust
use crisol_chem_core::{
    AtomId, Reaction, ReactionScheme, Spectrum, SpectrumKind, SpectrumPeak,
};

fn main() {
    let mut scheme = ReactionScheme::new("synthesis");
    let mut step = Reaction::new(
        "step-1",
        vec!["acid".to_owned(), "alcohol".to_owned()],
        vec!["ester".to_owned()],
    )
    .condition("temperature", "80 C")
    .condition("catalyst", "H2SO4");
    step.agents.push("toluene".to_owned());
    scheme.push(step);

    assert_eq!(scheme.structures(), ["acid", "alcohol", "ester"]);
    assert_eq!(scheme.reactions[0].conditions["temperature"], "80 C");

    let atom = AtomId::new(0, 0);
    let mut spectrum = Spectrum::new(SpectrumKind::Nmr, "ppm");
    spectrum.push(SpectrumPeak {
        position: 7.26,
        intensity: 1.0,
        atom: Some(atom),
        assignment: Some("CHCl3".to_owned()),
    });
    assert_eq!(spectrum.assigned_to(atom).len(), 1);
    assert!(spectrum.assigned_to(AtomId::new(1, 0)).is_empty());
    println!("reaction scheme and spectrum ok");
}
```

`SpectrumKind` is `Nmr`, `Ir`, `Ms`, or `UvVis`; `units` is chosen by the application
(`ppm`, `cm-1`, `m/z`, `nm`). A peak without `atom` is unassigned and still draws. Both
types serialize and round-trip through JSON, so a notebook cell or a project view can
store them without a view being open.

## The 2D editor (`chem2d`)

```rust
use crisol_chem2d::{Chem2dEditor, ChemDocument, DocumentId};

let document = ChemDocument::new(DocumentId::new(1), "untitled");
let mut editor = Chem2dEditor::new(document);
// In an egui update: editor.show(ui);
```

Edits go through a deterministic `Command` and a `History` with undo and redo. A command
that fails halfway is rolled back as a whole, so an error never leaves a half-applied edit.

```rust
use crisol_chem2d::{Command, History};
use crisol_chem_core::ChemSelection;

let mut history = History::new(); // unlimited; History::with_limit(n) caps the steps
let mut selection = ChemSelection::new();
history.execute(
    &mut document,
    &mut selection,
    &Command::InsertSmiles { text: "c1ccccc1".to_owned(), center: [0.0, 0.0] },
)?;
history.undo(&mut document, &mut selection);
```

### Drawing and editing

The bond tool follows the ChemDraw and MolView workflow. Click empty space to draw the
first bond, then click either end to sprout the next bond at 120°, which keeps a chain
zig-zagging. Dragging from an atom or empty space chooses the direction explicitly; the
endpoint snaps to 30° and 1.5 Å, a ghost atom previews it, and the gesture is one undo
step. Drag atom-to-atom to connect two existing atoms. An ending atom uses
`Chem2dEditor::draw_element`; the bond uses `bond_order` and `bond_stereo`. Clicking an
existing bond applies the current style, and the single tool on a single bond makes it
double (clicking again makes it single). A wedge or a hash starts at the first atom of the
bond; the same tool on it again turns it around. A double bond is two separated lines; in a ring
the second line goes inside the ring. The atom tool changes an existing atom when it is
clicked. `EditorTool::Charge` is the MolView `e+`/`e−` tool.

Ring tools attach a ring to a clicked atom with one bond, fuse it to a clicked bond, or
stamp it freely on empty canvas. A fused ring takes the free side of the bond and shares
the atoms that are already at its corners, so it can close a bay. To attach a whole complex fragment, put its SMILES in
`Chem2dEditor::fragment_smiles` and select `EditorTool::AttachFragment`; clicking an atom
attaches and orients it outward. `Ctrl+V` over an atom does the same. The helper methods
`attach_ring`, `fuse_ring` and `attach_smiles` expose it directly.

The canvas is skeletal: carbon vertices are unlabelled, heteroatoms and custom labels are
drawn in their CPK colour (darkened or lightened until it reads on the canvas), and bonds
stop at the label instead of running underneath it. Hydrogens go on the side of the label
that no bond uses: `H2N`, `OH`, or an `H` above the N of indole.
Labels, bond widths, and wedges scale with the camera zoom; the grid has minor, major, and
origin lines. An aromatic ring draws one circle and its ring bonds are single lines, so a
Kekulé structure never shows circles and double bonds at the same time. A dative bond is an
arrow toward the acceptor. The SVG/PNG export draws exactly the same marks, in the
proportions of the chosen journal style.

`ReactionArrow::bend` is the height of the curve in ångström, so an arrow keeps its shape at
any zoom.

`layout::optimize_layout` (the `Clean` tool, `Ctrl+Shift+K`, also reachable as
`Command::CleanLayout`) is the 2D geometry optimizer. It builds a deterministic canonical
layout with 1.5 Å bonds, 120° chain angles, ring-specific interior angles (108° for a
five-membered ring, 120° for a six-membered one) and fused-ring placement; bridged cages
such as norbornane and cubane are spread until every atom shows, and branches that would
lie on each other turn away. It keeps the centre and the orientation of each molecule, and
the stereochemistry: `cis` stays `cis`, and a wedge keeps its chirality.

A selection draws a dashed bounding box. Drag inside it to translate the whole selected
part; drag the round handle above the box to rotate around its centroid. A simple click
inside the box keeps the selection. Both gestures are one undo step.

For keyboard editing, the canvas takes focus after a click. Typing an element symbol over
a selection or a hovered atom changes it (`Cl` works as a two-letter symbol), `+` and `-`
adjust the formal charge, `1`–`4` set the bond order of the selected or hovered bond, `W`
and `H` over a bond set a wedge or hash, `Space` turns the selection by 30°, the arrow keys nudge by 0.1 Å (1 Å with Shift), and `Ctrl+A`
selects everything. Double-clicking an atom opens fields for its element, isotope, charge,
and custom label. `Ctrl+C` and `Ctrl+X` copy the
selection as SMILES, and pasting it back keeps the drawing. `Ctrl+V` attaches clipboard SMILES to the hovered atom, or inserts it at the
pointer when no atom is hovered.

The same operations are available to a custom toolbar through `Chem2dEditor::execute` and
the `set_selected_*` helpers; every one goes through the history. `clear_document` is the
trash tool. The `editor` example arranges them as a MolView-style utility bar, bond palette
on the left, and atom palette with a periodic table on the right. Every tool is an icon
drawn with `egui::Painter`, including the bond, stereo, ring, chain, charge, amino-acid,
sugar, and functional-group icons; no icon font or asset registration is required.

### Chemistry libraries

`LIBRARY` is a compendium grouped by chemical type: amino acids and their side chains,
sugars, nucleobases, rings and heterocycles, functional groups, solvents, ligands and
chelators, and lipids. Every `LibraryEntry` carries a name, a SMILES string, and whether
it is a free molecule or a substituent. A test parses every entry and checks representative formulas, so a typo is
a test failure rather than an empty menu.

Clicking an entry in the example arms `EditorTool::AttachFragment`; the next click on an
atom attaches the structure there, and a click on empty canvas places it at the pointer.
The same path works for a custom SMILES string.

### Reading and writing

| Format | Read | Write |
|---|---|---|
| SMILES | `parse_smiles` (organic subset, brackets, branches, ring closures, aromatic atoms, `*`, `->` dative bonds, `@` and `/` stereo) | `to_smiles` |
| Molfile V2000 and V3000 | `from_molfile`, `from_v3000` | `to_v2000`, `to_v3000` |
| SDF and RXN | `from_sdf`, `from_rxn` | `to_sdf`, `to_rxn` |
| CDXML (a subset) | `from_cdxml` | `to_cdxml` |
| SVG and PNG | | `to_svg`, `to_png` (96, 300, 600 dpi; ACS, RSC, Wiley, dark) |

Readers return an error for malformed input and never panic on it. A V3000 charge is the
`CHG=` property, as other programs write it; a V2000 `M  CHG` line carries at most eight
atoms. A CDXML node without an `Element` attribute is carbon, as ChemDraw writes it.

Wedges, hashes, wavy and crossed bonds are kept by every format. `to_v2000` writes V3000
when V2000 cannot hold the molecule: more than 999 atoms or bonds, or a dative or dotted
bond. CDXML is written in points with y down, and read back in ångström with the usual
bond at 1.5 Å; a ChemDraw nickname such as `OMe` is read as its atoms.

### Properties and validation

```rust
use crisol_chem2d::properties::valence_issues;
use crisol_chem2d::{parse_smiles, properties};

let molecule = parse_smiles("CC(=O)O")?.to_molecule();
let found = properties(molecule.as_core());
assert_eq!(found.formula, "C2H4O2"); // Hill order; carbon-free compounds sort alphabetically
assert!(valence_issues(molecule.as_core()).is_empty());
```

`properties` returns the formula, average and exact mass (monoisotopic for the common
elements, the average mass for the rest), elemental analysis, and double-bond equivalents.
Implicit hydrogens come from one function that the atom labels and the formula share.
Formal charge changes the valence the way each group does it: `NH4+` and `H3O+` gain a
bond, `NH2-` and `OH-` lose one, `BH4-` gains one, and a carbocation and a carbanion are
both trivalent.

Known limits of the chemistry:

- **Aromatic heteroatoms.** The hydrogens of an aromatic N or P come from a Kekulé
  structure of its ring system: none on pyridine, one on pyrrole. Where either of two
  nitrogens may carry it, as in imidazole, one is chosen; write `[nH]` or draw the double
  bonds to say which.
- **Aromaticity** follows Hückel's 4n + 2 rule over the π electrons of a ring or of fused
  rings, so naphthalene and indole are aromatic, and quinones and cyclooctatetraene are not.
- **Stereo descriptors.** `stereo_descriptors` gives the CIP labels `R`, `S`, `E` and `Z`
  by the sequence rules 1 to 5, and `r`, `s`, `e` and `z` where only arms that are mirror
  images of each other decide. Axes (allenes, atropisomers), helices and the nitrogen of
  amines have no label, and a cage too large to unfold stays `R/S`.

### Superatoms

`Ph`, `COOH`, `Boc`, `OTs`, `bpy`, `phen`, and `EDTA` expand to their atoms and contract
back, keeping external bonds. Each entry is checked by a test for valence, connectivity, and
ring size: `Boc` is `C(=O)OC(CH3)3`, `OTs` is p-toluenesulfonate with its aryl ring, `bpy`
is 2,2'-bipyridine, `phen` is 1,10-phenanthroline with the nitrogens facing each other, and
`EDTA` carries four `CH2-COOH` arms on its two nitrogens.

### Limits for untrusted input

A `DocumentDelta` (from an agent or a remote client) must carry finite coordinates within
10⁶ of the origin, and a document accepts at most 100,000 atoms through deltas. A chain
command adds at most 1,000 atoms. A SMILES bracket atom allows at most eight explicit
hydrogens. A PNG export is capped at 100 million pixels and 1,200 dpi. Layout cleanup
(`optimize_layout`, with `relax` kept as an alias) is deterministic.

## The 3D viewer (`mol3d`)

```rust
use crisol_mol3d::{Mol3dScene, Mol3dView, parse_xyz};

let scene: Mol3dScene = parse_xyz(text)?.remove(0);
let mut view = Mol3dView::new(scene);
// In an egui update: view.show(ui);
let png = view.capture_png(1920, 1080, false)?; // the software renderer needs no GPU
```

| Area | What it covers |
|---|---|
| Formats | XYZ (also multi-frame and extended with `Lattice=`), MOL/SDF V2000, PDB with `CONECT`, mmCIF atom sites, CIF with symmetry, POSCAR/CONTCAR, Gaussian cube |
| Representations | Ball and stick, licorice, space filling, wireframe; CPK, Jmol, chain, residue, charge, and B-factor colors |
| Measurements | Distance, angle, dihedral, centroid, and mean plane |
| Biomolecules | CA traces and cartoon ribbons, hydrogen bonds, π–π stacking, salt bridges, short contacts |
| Crystals | Supercells, `(hkl)` slabs and planes, pores, coordination polyhedra |
| Surfaces and dynamics | Isosurfaces, hydrogen-like orbitals, solvent surfaces, trajectories, normal modes |
| Rendering | An arcball camera, optional wgpu impostors (`gpu` feature), a CPU fallback, and an offscreen renderer |

The dihedral follows the IUPAC sign: an anti arrangement is 180°, syn is 0°, and a
clockwise quarter turn viewed from the second atom to the third is +90°.

Interactions are found within 4.6 Å, and atoms within three bonds of each other are never
paired: the ends of a bond angle or a torsion sit closer than a van der Waals contact by
construction. The π–π test needs two planar five- or six-membered rings of C, N, O, or S
whose centroids are 3.2–4.6 Å apart and whose normals are nearly parallel.

### Driving the viewer from an agent

`Mol3dAction` is a serializable action set for the agent and remote surfaces: `load_cif`,
`set_supercell`, `toggle_polyhedra`, `focus_atoms`, `render_orbital`, `measure_distance`,
`toggle_miller_plane`, and `capture_png`. `SceneDescriptor` summarizes a scene for remote
synchronization.

### Limits for untrusted input

Readers return an error for truncated or malformed input. A `.cube` header cannot ask for a
grid larger than the file holds. A supercell is limited to 32 copies per axis and
2,000,000 atoms (a request above that returns the scene unchanged), pore sampling to
1,000,000 points, a coordination polyhedron to its 16 nearest neighbors, and an orbital
grid to 160 points per edge. A CPU render is at most 8,192 pixels on a side and 36 million
pixels, supersampling at most 4×; a larger request renders at the largest size that fits.
The pore and polyhedron searches do not consider periodic images, so results near the
edges of a cell are approximate.

## Building in 3D (`mol3d` and `sciform`)

`Mol3dBuilder` is a `Mol3dView` that edits the molecule it shows. The draw tool places
an atom on empty space, grows one from a clicked hydrogen, bonds by dragging from an
atom, and cycles the order of a clicked bond; hydrogens follow the valences. The other
tools erase and move, and every edit can be undone.

Geometry cleanup is delegated to a `SciFormBridge`. `crisol-sciform` implements it with
[`sci-form`](https://crates.io/crates/sci-form), and also shapes a flat drawing in 3D:

```rust
use std::sync::Arc;
use crisol_mol3d::Mol3dBuilder;
use crisol_sciform::SciForm;

let engine = SciForm::default();
// `drawing` comes from the 2D editor or from a SMILES.
let shaped = engine.embed(&drawing)?;
let mut builder = Mol3dBuilder::new(shaped).with_engine(Arc::new(engine));
// Each frame:
builder.toolbar(ui);
builder.show(ui);
```

Wedges and hashes give the chirality of the 3D shape, and the geometry of a double bond
keeps it cis or trans. The same marks are read from and written to SMILES.

## Linking 2D and 3D

`StructureLink` keeps a `Chem2dEditor` and a 3D model in step. Call `sync` each frame: a
change of chemistry in the drawing returns a new model to show, and a change of the model
is drawn back with `flatten`, keeping the layout of the atoms already there. Moving atoms
in the drawing without changing what they are rebuilds nothing.

```rust
use crisol_chem2d::{LinkUpdate, StructureLink};

let mut link = StructureLink::new();
// Each frame, with `engine` a `SciForm`:
if let LinkUpdate::Model(model) =
    link.sync(&mut editor, builder.molecule(), builder.revision(), &engine)?
{
    builder.set_molecule(model);
    link.model_shown(builder.revision());
}
```

## Examples

```bash
cargo run -p crisol-chem2d --example editor
cargo run -p crisol-mol3d --example builder3d
cargo run -p crisol-chem2d --example studio
cargo run -p crisol-mol3d --example viewer -- molecule.cif
cargo run -p crisol-mol3d --example render -- figure.png molecule.pdb 3840 2160
```

The snippets on this page are compiled and run by each crate's `tests/docs.rs`.
