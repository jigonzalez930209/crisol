//! Rendered checks of how atoms and bonds look in every representation.
//!
//! Set `MOL3D_SHOTS` to a directory to also save each frame there as a PNG.

use crisol_mol3d::{Mol3dView, Representation, parse_xyz};
use egui_kittest::Harness;

const ETHANOL: &str = "9
ethanol
C  -0.748  -0.015   0.024
C   0.558   0.420  -0.473
O   1.637  -0.441   0.193
H  -1.605   0.583  -0.297
H  -0.880  -1.051  -0.293
H  -0.761   0.024   1.116
H   0.705   1.471  -0.218
H   0.575   0.314  -1.565
H   2.476  -0.129  -0.163
";

fn render(representation: Representation) -> image::RgbaImage {
    render_with(representation, false)
}

fn render_with(representation: Representation, gpu: bool) -> image::RgbaImage {
    let scene = parse_xyz(ETHANOL).expect("xyz").remove(0);
    let mut view = Mol3dView::new(scene);
    view.representations.default = representation;
    view.style.show_axes = false;
    #[cfg(feature = "gpu")]
    if gpu {
        crisol_mol3d::gpu::set_output_format(egui_wgpu::wgpu::TextureFormat::Rgba8Unorm);
        view.style.renderer = crisol_mol3d::Renderer3D::Gpu;
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(360.0, 260.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            |ui, view: &mut Mol3dView| {
                view.show(ui);
            },
            view,
        );
    harness.run();
    let image = harness.render().expect("render");
    if let Ok(dir) = std::env::var("MOL3D_SHOTS") {
        let backend = if gpu { "gpu" } else { "cpu" };
        let name = format!(
            "{backend}-{}",
            representation.label().to_lowercase().replace([' ', '&'], "")
        );
        image.save(format!("{dir}/{name}.png")).expect("save");
    }
    image
}

/// Pixels whose color is neither the background nor close to it.
fn painted(image: &image::RgbaImage) -> usize {
    let background = *image.get_pixel(60, 60);
    image
        .pixels()
        .filter(|pixel| {
            pixel
                .0
                .iter()
                .zip(background.0)
                .map(|(a, b)| a.abs_diff(b) as u32)
                .sum::<u32>()
                > 24
        })
        .count()
}

#[test]
fn every_representation_paints_the_molecule() {
    for representation in Representation::ALL {
        let image = render(representation);
        assert!(painted(&image) > 400, "{representation:?} painted too little");
    }
}

/// A licorice stick is shaded across its width: lighter along the axis, darker at the edges.
#[test]
fn licorice_bonds_are_shaded_like_cylinders() {
    let image = render(Representation::Licorice);
    let background = *image.get_pixel(60, 60);
    let mut best = 0u32;
    for y in 0..image.height() {
        // Brightness along each row of the bond's cross-section, outside the background.
        let row = (0..image.width())
            .map(|x| *image.get_pixel(x, y))
            .filter(|pixel| {
                pixel
                    .0
                    .iter()
                    .zip(background.0)
                    .map(|(a, b)| a.abs_diff(b) as u32)
                    .sum::<u32>()
                    > 24
            })
            .map(|pixel| u32::from(pixel.0[0]) + u32::from(pixel.0[1]) + u32::from(pixel.0[2]))
            .collect::<Vec<_>>();
        if let (Some(max), Some(min)) = (row.iter().max(), row.iter().min()) {
            best = best.max(max - min);
        }
    }
    assert!(best > 90, "licorice has no shading across its width ({best})");
}

#[cfg(feature = "gpu")]
#[test]
fn the_gpu_renderer_paints_every_representation() {
    for representation in Representation::ALL {
        let image = render_with(representation, true);
        assert!(
            painted(&image) > 1600,
            "{representation:?} painted too little on the GPU"
        );
    }
}

/// A view of everything a scene can hold besides atoms and bonds.
fn furnished(kind: &str) -> Mol3dView {
    use crisol_mol3d::{Mol3dScene, OrbitalKind, Residue3D, Vec3};
    let element = |symbol: &str| crisol_mol3d::Element::from_symbol(symbol).expect("element");
    match kind {
        "orbital" => {
            let scene = parse_xyz(ETHANOL).expect("xyz").remove(0);
            let center = scene.atoms[1].position;
            let mut view = Mol3dView::new(scene);
            view.show_orbital(OrbitalKind::ThreeDxz, center, 1.2, 48);
            view.camera.zoom(0.5);
            view
        }
        "crystal" => {
            let text = "NaCl\n5.64\n1 0 0\n0 1 0\n0 0 1\nNa Cl\n4 4\nDirect\n0 0 0\n0.5 0.5 0\n0.5 0 0.5\n0 0.5 0.5\n0.5 0.5 0.5\n0.5 0 0\n0 0.5 0\n0 0 0.5\n";
            let mut view = Mol3dView::new(crisol_mol3d::parse_poscar(text).expect("poscar"));
            view.expand_supercell(2, 2, 2);
            view.toggle_polyhedra(&["Na"], 3.0);
            view.toggle_miller_plane(1, 1, 1);
            view.camera.orbit(egui::vec2(70.0, 45.0));
            view
        }
        "protein" => {
            let mut scene = Mol3dScene::default();
            for index in 0..26 {
                let turn = f64::from(index) * 100.0_f64.to_radians();
                let position = if index < 14 {
                    [2.3 * turn.cos(), 2.3 * turn.sin(), f64::from(index) * 1.5]
                } else {
                    let step = f64::from(index - 14);
                    let side = if index % 2 == 0 { 0.9 } else { -0.9 };
                    [4.0 + 3.35 * step.min(0.5), 5.0 + side, 21.0 - 3.35 * (step - 1.0)]
                };
                scene.push_atom(element("C"), position);
                let atom = scene.atoms.last_mut().expect("atom");
                atom.label = Some("CA".to_owned());
                atom.residue = Some(Residue3D {
                    name: "ALA".to_owned(),
                    chain: "A".to_owned(),
                    number: index,
                });
            }
            scene.bonds.clear();
            let mut view = Mol3dView::new(scene);
            view.show_cartoon();
            view.representations.default = Representation::Wireframe;
            view.camera.align_to(Vec3::new(-1.0, 0.3, 0.1));
            view
        }
        _ => {
            // Benzene, acetylene, and formaldehyde: every bond order.
            let mut document = crisol_chem_core::ChemDocument::new(crisol_chem_core::DocumentId::new(1), "bonds");
            let molecule = &mut document.molecule;
            let ring = [0, 1, 2, 3, 4, 5].map(|index| {
                let angle = f64::from(index) * std::f64::consts::FRAC_PI_3;
                molecule.add_atom(element("C"), [1.4 * angle.cos(), 1.4 * angle.sin(), 0.0])
            });
            for index in 0..6 {
                let order = crisol_chem_core::BondOrder::Aromatic;
                molecule
                    .add_bond(ring[index], ring[(index + 1) % 6], order)
                    .expect("bond");
            }
            let mut pair = |a: &str, b: &str, x: f64, order| {
                let first = molecule.add_atom(element(a), [x, -0.7, 0.0]);
                let second = molecule.add_atom(element(b), [x, 0.6, 0.0]);
                molecule.add_bond(first, second, order).expect("bond");
            };
            pair("C", "C", 2.8, crisol_chem_core::BondOrder::Triple);
            pair("C", "O", 4.0, crisol_chem_core::BondOrder::Double);
            pair("N", "B", 5.2, crisol_chem_core::BondOrder::Dative);
            Mol3dView::new(Mol3dScene::from_molecule(&document.molecule))
        }
    }
}

/// Surfaces, ribbons, polyhedra, planes, and bond orders paint on screen and in a figure.
#[test]
fn figures_show_what_the_view_shows() {
    for kind in ["orbital", "crystal", "protein", "bonds"] {
        let view = furnished(kind);
        let png = view.capture_png(720, 520, true).expect("capture");
        let figure = image::load_from_memory(&png).expect("png").to_rgba8();
        let covered = figure.pixels().filter(|pixel| pixel[3] > 0).count();
        assert!(covered > 6_000, "{kind}: {covered} pixels in the figure");
        let mut harness = Harness::builder()
            .with_size(egui::vec2(360.0, 260.0))
            .with_pixels_per_point(2.0)
            .build_ui_state(
                |ui, view: &mut Mol3dView| {
                    view.show(ui);
                },
                view,
            );
        harness.run();
        let screen = harness.render().expect("render");
        assert!(painted(&screen) > 6_000, "{kind} on screen");
        if let Ok(dir) = std::env::var("MOL3D_SHOTS") {
            figure.save(format!("{dir}/figure-{kind}.png")).expect("save");
            screen.save(format!("{dir}/screen-{kind}.png")).expect("save");
        }
    }
}

/// Orbiting from empty space keeps turning the camera when the pointer crosses atoms.
#[test]
fn an_orbit_drag_keeps_going_over_atoms() {
    for builder in [false, true] {
        let scene = parse_xyz(ETHANOL).expect("xyz").remove(0);
        let mut harness = Harness::builder().with_size(egui::vec2(400.0, 300.0)).build_ui_state(
            move |ui, state: &mut (Mol3dView, crisol_mol3d::Mol3dBuilder, bool)| {
                if state.2 {
                    state.1.show(ui);
                } else {
                    state.0.show(ui);
                }
            },
            (
                Mol3dView::new(scene.clone()),
                {
                    let mut builder = crisol_mol3d::Mol3dBuilder::new(Default::default());
                    builder.view = Mol3dView::new(scene);
                    builder
                },
                builder,
            ),
        );
        harness.run();
        let rotation = |harness: &Harness<'_, (Mol3dView, crisol_mol3d::Mol3dBuilder, bool)>| {
            let state = harness.state();
            if state.2 {
                state.1.view.camera.rotation
            } else {
                state.0.camera.rotation
            }
        };
        // Press on empty space beside the molecule and orbit: the turning molecule sweeps
        // atoms under the point where the drag began, which must not take the drag over.
        let mut stalled = Vec::new();
        for start_y in [120.0, 135.0, 150.0, 165.0, 180.0] {
            let start = egui::pos2(150.0, start_y);
            if harness_hits_atom(&harness, start) {
                continue;
            }
            harness.hover_at(start);
            harness.drag_at(start);
            harness.run();
            let mut x = start.x;
            while x < start.x + 240.0 {
                let before = rotation(&harness);
                x += 8.0;
                harness.hover_at(egui::pos2(x, start_y));
                harness.run();
                if rotation(&harness) == before && x > start.x + 8.0 {
                    stalled.push((start_y, x));
                }
            }
            harness.drop_at(egui::pos2(x, start_y));
            harness.run();
        }
        assert!(
            stalled.is_empty(),
            "builder={builder}: the orbit stopped at x = {stalled:?}"
        );
    }
}

fn harness_hits_atom(harness: &Harness<'_, (Mol3dView, crisol_mol3d::Mol3dBuilder, bool)>, point: egui::Pos2) -> bool {
    let state = harness.state();
    let view = if state.2 { &state.1.view } else { &state.0 };
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
    view.pick_atom(viewport, point).is_some()
}
