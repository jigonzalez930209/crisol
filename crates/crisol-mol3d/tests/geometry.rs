//! Derived geometry: hulls, lattice planes, isosurfaces, ribbons, and interactions.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use crisol_chem_core::{Element, UnitCell};
use crisol_mol3d::{
    Camera3D, InteractionKind, Mol3dAction, Mol3dScene, Mol3dView, Projection3D, Residue3D, SecondaryStructure, Vec3,
    VolumeGrid,
    biomol::{backbone_traces, ribbon_mesh},
    detect_interactions, isosurface, miller_plane, miller_polygon,
};
use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;

fn element(symbol: &str) -> Element {
    Element::from_symbol(symbol).unwrap()
}

fn coordination(ligands: &[[f64; 3]]) -> Mol3dScene {
    let mut scene = Mol3dScene::default();
    scene.push_atom(element("Fe"), [0.0; 3]);
    for ligand in ligands {
        scene.push_atom(element("O"), *ligand);
    }
    scene
}

/// Every edge of a closed surface belongs to two triangles that run it in opposite ways.
fn is_closed(faces: impl IntoIterator<Item = [usize; 3]>) -> bool {
    let mut edges = HashMap::<(usize, usize), i32>::new();
    for face in faces {
        for (a, b) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
            *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            *edges.entry((a.min(b) + 1_000_000, a.max(b))).or_default() += 1;
        }
    }
    edges
        .iter()
        .all(|((a, _), count)| if *a >= 1_000_000 { *count == 2 } else { *count == 0 })
}

#[test]
fn a_cubic_site_has_six_square_faces_and_twelve_edges() {
    let mut ligands = Vec::new();
    for x in [-1.2, 1.2] {
        for y in [-1.2, 1.2] {
            for z in [-1.2, 1.2] {
                ligands.push([x, y, z]);
            }
        }
    }
    let polyhedron = coordination(&ligands).coordination_polyhedra(&["Fe"], 3.0).remove(0);
    assert_eq!(polyhedron.faces.len(), 12, "two triangles for each square");
    assert_eq!(polyhedron.edges.len(), 12, "no diagonals");
    assert!(is_closed(polyhedron.faces.iter().copied()));
}

#[test]
fn a_hexagonal_prism_keeps_its_caps() {
    let ligands = (0..12)
        .map(|index| {
            let angle = f64::from(index % 6) * std::f64::consts::FRAC_PI_3;
            [2.0 * angle.cos(), 2.0 * angle.sin(), if index < 6 { -1.0 } else { 1.0 }]
        })
        .collect::<Vec<_>>();
    let polyhedron = coordination(&ligands).coordination_polyhedra(&["Fe"], 3.0).remove(0);
    assert_eq!(polyhedron.edges.len(), 18);
    assert!(is_closed(polyhedron.faces.iter().copied()));
}

#[test]
fn a_square_planar_site_is_a_flat_square() {
    let ligands = [[2.0, 0.0, 0.0], [-2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, -2.0, 0.0]];
    let polyhedron = coordination(&ligands).coordination_polyhedra(&["Fe"], 3.0).remove(0);
    assert_eq!((polyhedron.faces.len(), polyhedron.edges.len()), (2, 4));
}

#[test]
fn rock_salt_bonds_join_only_unlike_ions() {
    let mut scene = Mol3dScene::default();
    for x in 0..3 {
        for y in 0..3 {
            for z in 0..3 {
                let symbol = if (x + y + z) % 2 == 0 { "Na" } else { "Cl" };
                scene.push_atom(element(symbol), [x, y, z].map(|index| f64::from(index) * 2.82));
            }
        }
    }
    scene.infer_bonds();
    assert_eq!(scene.bonds.len(), 54);
}

/// `(hkl)` cuts the axes at `a/h`, `b/k`, and `c/l`.
#[test]
fn miller_planes_cut_the_cell_at_their_intercepts() {
    let cell = UnitCell::new(4.0, 5.0, 6.0, 90.0, 90.0, 90.0).unwrap();
    let on_plane = |points: &[Vec3], x: f64| points.iter().all(|point| (point.x - x).abs() < 1.0e-9);
    assert!(on_plane(&miller_polygon(cell, 1, 0, 0), 4.0));
    assert!(on_plane(&miller_polygon(cell, 2, 0, 0), 2.0));
    assert!(on_plane(&miller_plane(cell, 2, 0, 0).unwrap(), 2.0));
    let triangle = miller_polygon(cell, 1, 1, 1);
    assert_eq!(triangle.len(), 3);
    for corner in [
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(0.0, 5.0, 0.0),
        Vec3::new(0.0, 0.0, 6.0),
    ] {
        assert!(triangle.iter().any(|point| (*point - corner).length() < 1.0e-9));
    }
    assert_eq!(miller_polygon(cell, 1, -1, 0).len(), 4);
    assert_eq!(miller_polygon(cell, 2, 2, 2).len(), 3);
    assert!(miller_polygon(cell, 0, 0, 0).is_empty());
}

#[test]
fn an_isosurface_is_closed_and_faces_uphill() {
    let resolution = 14;
    let step = 4.0 / f64::from(resolution - 1);
    let mut grid = VolumeGrid::new(
        Vec3::new(-2.0, -2.0, -2.0),
        Vec3::new(step, step, step),
        [resolution as usize; 3],
    );
    for z in 0..resolution as usize {
        for y in 0..resolution as usize {
            for x in 0..resolution as usize {
                let distance = grid.position(x, y, z).length();
                grid.set(x, y, z, distance);
            }
        }
    }
    let mesh = isosurface(&grid, 1.3);
    assert!(is_closed(
        mesh.triangles
            .iter()
            .map(|triangle| triangle.map(|index| index as usize))
    ));
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|index| mesh.vertices[index as usize]);
        assert!((b - a).cross(c - a).dot(a) > 0.0, "a triangle faces inward");
    }
}

fn alpha_carbon(scene: &mut Mol3dScene, symbol: &str, number: i32, position: [f64; 3]) {
    scene.push_atom(element(symbol), position);
    let atom = scene.atoms.last_mut().unwrap();
    atom.label = Some("CA".to_owned());
    atom.residue = Some(Residue3D {
        name: "ALA".to_owned(),
        chain: "A".to_owned(),
        number,
    });
}

fn helix(residues: i32) -> Mol3dScene {
    let mut scene = Mol3dScene::default();
    for index in 0..residues {
        let angle = f64::from(index) * 100.0_f64.to_radians();
        alpha_carbon(
            &mut scene,
            "C",
            index,
            [2.3 * angle.cos(), 2.3 * angle.sin(), f64::from(index) * 1.5],
        );
    }
    scene
}

#[test]
fn a_chain_break_splits_the_ribbon_and_calcium_is_not_a_backbone_atom() {
    let mut scene = helix(6);
    alpha_carbon(&mut scene, "Ca", 40, [0.0, 0.0, 30.0]);
    for index in 0..5 {
        alpha_carbon(&mut scene, "C", 50 + index, [40.0 + 3.8 * f64::from(index), 0.0, 0.0]);
    }
    let traces = backbone_traces(&scene);
    assert_eq!(
        traces.iter().map(|trace| trace.points.len()).collect::<Vec<_>>(),
        [6, 5]
    );
}

#[test]
fn helices_and_strands_are_told_apart() {
    let kinds = |scene: &Mol3dScene| backbone_traces(scene).remove(0).secondary;
    assert!(
        kinds(&helix(12))[1..11]
            .iter()
            .all(|kind| *kind == SecondaryStructure::Helix)
    );
    let mut strand = Mol3dScene::default();
    for index in 0..8 {
        let side = if index % 2 == 0 { 0.9 } else { -0.9 };
        alpha_carbon(&mut strand, "C", index, [3.35 * f64::from(index), side, 0.0]);
    }
    assert!(
        kinds(&strand)[1..7]
            .iter()
            .all(|kind| *kind == SecondaryStructure::Sheet)
    );
}

/// The two edges of a ribbon must not swap sides from one step to the next.
#[test]
fn a_ribbon_never_flips() {
    let mut tumbling = Mol3dScene::default();
    for index in 0..30 {
        let t = f64::from(index) * 0.45;
        alpha_carbon(
            &mut tumbling,
            "C",
            index,
            [8.0 * t.sin(), 8.0 * t.cos(), 5.0 * (t * 0.7).sin()],
        );
    }
    for scene in [helix(20), tumbling] {
        for trace in backbone_traces(&scene) {
            let mesh = ribbon_mesh(&trace);
            let sides = mesh
                .vertices
                .chunks_exact(2)
                .map(|pair| (pair[1] - pair[0]).normalized())
                .collect::<Vec<_>>();
            assert!(sides.windows(2).all(|pair| pair[0].dot(pair[1]) > 0.7));
        }
    }
}

#[test]
fn a_close_salt_bridge_is_not_reported_as_a_hydrogen_bond() {
    let mut scene = Mol3dScene::default();
    for (symbol, label, residue, x) in [("O", "OD1", "ASP", 0.0), ("N", "NZ", "LYS", 2.8)] {
        scene.push_atom(element(symbol), [x, 0.0, 0.0]);
        let atom = scene.atoms.last_mut().unwrap();
        atom.label = Some(label.to_owned());
        atom.residue = Some(Residue3D {
            name: residue.to_owned(),
            chain: "A".to_owned(),
            number: 1,
        });
    }
    let kinds = detect_interactions(&scene)
        .iter()
        .map(|entry| entry.kind)
        .collect::<Vec<_>>();
    assert_eq!(kinds, [InteractionKind::SaltBridge]);
}

#[test]
fn an_orthographic_view_keeps_the_atoms_nearest_the_viewer() {
    let viewport = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let mut camera = Camera3D::default();
    camera.set_projection(Projection3D::Orthographic { half_height: 5.0 });
    camera.fit([-40.0, -40.0, -40.0, 40.0, 40.0, 40.0], viewport);
    assert!(camera.project(Vec3::new(0.0, 0.0, 40.0), viewport).is_some());
    // Going back to perspective shows the target at the same size.
    let before = camera.project_radius(camera.target, 1.0, viewport);
    camera.set_projection(Projection3D::Perspective { fov_degrees: 45.0 });
    let after = camera.project_radius(camera.target, 1.0, viewport);
    assert!((before - after).abs() < 0.01 * before, "{before} -> {after}");
}

#[test]
fn focusing_atoms_frames_them_in_any_projection() {
    let mut scene = Mol3dScene::default();
    let ids = [-6.0, 6.0].map(|x| scene.push_atom(element("C"), [x, 0.0, 0.0]));
    scene.push_atom(element("C"), [300.0, 0.0, 0.0]);
    let viewport = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    for projection in [
        Projection3D::Perspective { fov_degrees: 20.0 },
        Projection3D::Orthographic { half_height: 200.0 },
    ] {
        let mut view = Mol3dView::new(scene.clone());
        view.set_projection(projection);
        view.focus_atoms(&ids).unwrap();
        let x = |index: usize| {
            view.camera
                .project(view.scene.atoms[index].position, viewport)
                .unwrap()
                .0
                .x
        };
        assert!(x(0) > 0.0 && x(1) < 800.0, "{projection:?}: outside the view");
        assert!(x(1) - x(0) > 300.0, "{projection:?}: too small");
    }
}

fn harness(view: Mol3dView) -> Harness<'static, Mol3dView> {
    let mut harness = Harness::builder().with_size(vec2(400.0, 300.0)).build_ui_state(
        |ui, view: &mut Mol3dView| {
            view.show(ui);
        },
        view,
    );
    harness.run();
    harness
}

#[test]
fn a_click_on_empty_space_clears_the_selection() {
    let mut scene = Mol3dScene::default();
    let atom = scene.push_atom(element("C"), [0.0; 3]);
    let mut view = Mol3dView::new(scene);
    view.selection
        .select_atom(atom, crisol_chem_core::SelectionMode::Replace);
    let mut harness = harness(view);
    harness.hover_at(pos2(20.0, 20.0));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: pos2(20.0, 20.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert!(harness.state().selection.atoms().is_empty());
}

#[test]
fn loading_a_structure_drops_what_described_the_old_one() {
    let mut view = Mol3dView::new(helix(8));
    view.show_cartoon();
    view.pore_points = vec![Vec3::ZERO];
    view.miller_planes.push((1, 0, 0));
    let atom = view.scene.atoms[0].id;
    view.selection
        .select_atom(atom, crisol_chem_core::SelectionMode::Replace);
    let text = "_cell_length_a 4\n_cell_length_b 4\n_cell_length_c 4\nloop_\n_atom_site_label\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\nNa1 0 0 0\n";
    view.apply_action(&Mol3dAction::LoadCif { text: text.to_owned() })
        .unwrap();
    assert!(view.ribbons.is_empty() && view.pore_points.is_empty() && view.miller_planes.is_empty());
    assert!(view.selection.atoms().is_empty());
}
