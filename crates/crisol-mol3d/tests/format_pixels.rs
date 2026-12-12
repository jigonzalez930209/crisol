//! Files describing the same structure must render to the same pixels.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crisol_mol3d::{Camera3D, Mol3dScene, RenderOptions, parse_pdb, parse_poscar, render_rgba};

fn pixels(scene: &Mol3dScene) -> Vec<u8> {
    let options = RenderOptions {
        width: 320,
        height: 240,
        ..RenderOptions::default()
    };
    let image = render_rgba(scene, Camera3D::default(), &options);
    let first: [u8; 4] = image.as_raw()[..4].try_into().expect("a pixel");
    let drawn = image.pixels().filter(|pixel| pixel.0 != first).count();
    assert!(drawn > 200, "the structure must actually be drawn, not {drawn} pixels");
    image.into_raw()
}

#[test]
fn every_poscar_coordinate_mode_draws_the_same_crystal() {
    let head = "c\n1.0\n4 0 0\n0 4 0\n0 0 4\nSi O\n1 2\n";
    let poscar = |body: &str| pixels(&parse_poscar(&format!("{head}{body}")).expect("poscar"));
    let direct = poscar("Direct\n0 0 0\n0.25 0.5 0.25\n0.5 0.25 0.75\n");
    let cartesian = poscar("Cartesian\n0 0 0\n1 2 1\n2 1 3\n");
    let selective = poscar("Selective dynamics\nCartesian\n0 0 0 T T T\n1 2 1 F F F\n2 1 3 T F T\n");
    assert!(direct == cartesian, "Cartesian positions were not read as Cartesian");
    assert!(
        direct == selective,
        "the Selective dynamics line shifted the coordinates"
    );
}

#[test]
fn a_partial_conect_list_keeps_the_other_bonds() {
    let atom = |serial: u32, name: &str, x: f32, y: f32| {
        format!(
            "HETATM{serial:>5}  {name:<3} LIG A   1    {x:>8.3}{y:>8.3}{:>8.3}  1.00  0.00          {name:>2}\n",
            0.0
        )
    };
    let atoms = [
        atom(1, "O", 0.0, 0.0),
        atom(2, "C", 1.4, 0.0),
        atom(3, "C", 2.1, 1.3),
        atom(4, "N", 3.55, 1.3),
    ]
    .concat();
    let scene = |conect: &str| parse_pdb(&format!("{atoms}{conect}END\n")).expect("pdb");
    let inferred = scene("");
    // One record, written from both ends as PDB writers do.
    let partial = scene("CONECT    1    2\nCONECT    2    1\n");
    assert_eq!(inferred.bonds.len(), 3);
    assert_eq!(partial.bonds.len(), 3);
    assert!(pixels(&inferred) == pixels(&partial));
}
