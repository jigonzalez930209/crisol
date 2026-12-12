//! The builder, both as operations and under a real pointer.

use std::sync::Arc;

use crisol_chem_core::{BondOrder, BridgeError, Element, Molecule, SciFormBridge};
use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};

use super::{BuildTool, Mol3dBuilder};
use crate::math::Vec3;

fn element(symbol: &str) -> Element {
    Element::from_symbol(symbol).expect("element")
}

fn formula(builder: &Mol3dBuilder) -> String {
    let count = |symbol| {
        builder
            .molecule()
            .atoms
            .iter()
            .filter(|atom| atom.element.symbol() == symbol)
            .count()
    };
    format!("C{}N{}O{}H{}", count("C"), count("N"), count("O"), count("H"))
}

#[test]
fn a_carbon_grows_into_ethanol_with_the_right_hydrogens() {
    let mut builder = Mol3dBuilder::new(Molecule::new());
    let first = builder.add_atom_at([0.0; 3]);
    assert_eq!(formula(&builder), "C1N0O0H4");
    let second = builder.attach(first, None).expect("carbon");
    assert_eq!(formula(&builder), "C2N0O0H6");
    builder.element = element("O");
    builder.attach(second, None).expect("oxygen");
    assert_eq!(formula(&builder), "C2N0O1H6");
}

#[test]
fn a_clicked_hydrogen_becomes_an_atom_at_bonding_distance() {
    let mut builder = Mol3dBuilder::new(Molecule::new());
    let carbon = builder.add_atom_at([0.0; 3]);
    let hydrogen = builder.molecule().neighbors(carbon)[0];
    assert!(builder.set_element(hydrogen) || builder.element == element("C"));
    builder.element = element("N");
    let hydrogen = builder.molecule().neighbors(carbon)[0];
    assert!(builder.set_element(hydrogen));
    let nitrogen = builder
        .molecule()
        .atoms
        .iter()
        .find(|atom| atom.element == element("N"))
        .expect("nitrogen");
    let distance = nitrogen.position.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!((1.3..1.6).contains(&distance), "{distance}");
    assert_eq!(formula(&builder), "C1N1O0H5");
}

#[test]
fn bonds_cycle_within_the_valence_and_hydrogens_follow() {
    let mut builder = Mol3dBuilder::new(Molecule::new());
    let a = builder.add_atom_at([0.0; 3]);
    let b = builder.attach(a, None).expect("carbon");
    let bond = builder.molecule().bond_between(a, b).expect("bond").id;
    builder.order = BondOrder::Double;
    assert!(builder.cycle_bond(bond));
    assert_eq!(formula(&builder), "C2N0O0H4");
    let bond = builder.molecule().bond_between(a, b).expect("bond").id;
    assert!(builder.cycle_bond(bond));
    assert_eq!(formula(&builder), "C2N0O0H2");
    // Oxygen cannot hold a triple bond: the cycle skips it.
    builder.element = element("O");
    assert!(!builder.set_element(a), "a triply bonded atom cannot become oxygen");
}

#[test]
fn a_full_atom_takes_no_more_bonds() {
    let mut builder = Mol3dBuilder::new(Molecule::new());
    let center = builder.add_atom_at([0.0; 3]);
    for _ in 0..4 {
        builder.attach(center, None).expect("room");
    }
    let before = builder.molecule().atoms.len();
    assert_eq!(builder.attach(center, None), None);
    assert_eq!(builder.molecule().atoms.len(), before);
}

#[test]
fn erasing_undoing_and_charging() {
    let mut builder = Mol3dBuilder::new(Molecule::new());
    let a = builder.add_atom_at([0.0; 3]);
    let b = builder.attach(a, None).expect("carbon");
    assert!(builder.erase_atom(b));
    assert_eq!(formula(&builder), "C1N0O0H4");
    assert!(builder.undo());
    assert_eq!(formula(&builder), "C2N0O0H6");
    assert!(builder.redo());
    assert_eq!(formula(&builder), "C1N0O0H4");
    assert!(builder.change_charge(a, 1), "a methyl cation");
    assert_eq!(formula(&builder), "C1N0O0H3");
    let hydrogen = builder.molecule().neighbors(a)[0];
    assert!(!builder.erase_atom(hydrogen), "it would only grow back");
}

struct Doubling;

impl SciFormBridge for Doubling {
    fn optimize(&self, molecule: &Molecule) -> Result<Molecule, BridgeError> {
        let mut scaled = molecule.clone();
        for atom in &mut scaled.atoms {
            atom.position = atom.position.map(|value| value * 2.0);
        }
        Ok(scaled)
    }

    fn conformers(&self, _: &Molecule, _: usize) -> Result<Vec<Molecule>, BridgeError> {
        Ok(Vec::new())
    }
}

#[test]
fn clean_up_uses_the_engine_and_can_be_undone() {
    let mut builder = Mol3dBuilder::new(Molecule::new());
    assert!(matches!(builder.clean_up(), Err(BridgeError::Unavailable(_))));
    let mut builder = builder.with_engine(Arc::new(Doubling));
    builder.add_atom_at([1.0, 0.0, 0.0]);
    builder.clean_up().expect("clean up");
    assert_eq!(builder.molecule().atoms[0].position, [2.0, 0.0, 0.0]);
    builder.undo();
    assert_eq!(builder.molecule().atoms[0].position, [1.0, 0.0, 0.0]);
}

/// A builder driven by synthetic pointer events in a fixed window.
struct Screen {
    context: egui::Context,
    builder: Mol3dBuilder,
    viewport: egui::Rect,
    time: f64,
}

impl Screen {
    fn new() -> Self {
        let mut screen = Self {
            context: egui::Context::default(),
            builder: Mol3dBuilder::new(Molecule::new()),
            viewport: egui::Rect::NOTHING,
            time: 0.0,
        };
        screen.frame(Vec::new());
        screen.frame(Vec::new());
        screen
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let builder = &mut self.builder;
        let viewport = &mut self.viewport;
        let mut output = self.context.run_ui(input, |ui| {
            *viewport = builder.show(ui).response.rect;
        });
        // Nothing uploads textures here.
        output.textures_delta.clear();
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }

    fn click(&mut self, at: Pos2) {
        // Far enough from the last click not to make a double click of them.
        self.time += 1.0;
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        self.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.button(to, false);
    }

    fn at(&self, atom: usize) -> Pos2 {
        let position = self.builder.molecule().atoms[atom].position;
        let world = Vec3::new(position[0], position[1], position[2]);
        self.builder
            .view
            .camera
            .project(world, self.viewport)
            .expect("on screen")
            .0
    }
}

#[test]
fn clicks_place_change_and_erase_atoms() {
    let mut screen = Screen::new();
    screen.click(pos2(400.0, 300.0));
    assert_eq!(formula(&screen.builder), "C1N0O0H4");
    screen.builder.element = element("O");
    screen.click(screen.at(0));
    assert_eq!(formula(&screen.builder), "C0N0O1H2");
    screen.builder.tool = BuildTool::Erase;
    screen.click(screen.at(0));
    assert!(screen.builder.molecule().atoms.is_empty());
}

#[test]
fn dragging_from_an_atom_draws_a_bond_without_orbiting() {
    let mut screen = Screen::new();
    screen.click(pos2(400.0, 300.0));
    let camera = screen.builder.view.camera;
    let start = screen.at(0);
    screen.drag(start, start + vec2(150.0, 0.0));
    assert_eq!(formula(&screen.builder), "C2N0O0H6");
    assert_eq!(screen.builder.view.camera, camera, "the view did not turn");
}

#[test]
fn dragging_empty_space_orbits_and_edits_nothing() {
    let mut screen = Screen::new();
    screen.click(pos2(400.0, 300.0));
    let camera = screen.builder.view.camera;
    let revision = screen.builder.revision();
    screen.drag(pos2(80.0, 80.0), pos2(200.0, 140.0));
    assert_ne!(screen.builder.view.camera, camera);
    assert_eq!(screen.builder.revision(), revision);
}

#[test]
fn moving_an_atom_is_one_undo_step() {
    let mut screen = Screen::new();
    screen.click(pos2(400.0, 300.0));
    screen.builder.tool = BuildTool::Move;
    let before = screen.builder.molecule().clone();
    let start = screen.at(0);
    screen.drag(start, start + vec2(120.0, 60.0));
    assert!(screen.at(0).distance(start) > 80.0);
    screen.builder.undo();
    assert_eq!(screen.builder.molecule().atoms, before.atoms);
}
