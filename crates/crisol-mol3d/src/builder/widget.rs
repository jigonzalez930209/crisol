//! Pointer, keyboard, and toolbar of the 3D builder.

use crisol_chem_core::{AtomId, BondOrder, Element};
use egui::{Key, PointerButton, Rect, Stroke, Ui};

use super::{BuildTool, Mol3dBuilder};
use crate::camera::Camera3D;
use crate::view::{Claim, Mol3dResponse};

/// The elements offered in the toolbar.
const ELEMENTS: [&str; 10] = ["H", "C", "N", "O", "P", "S", "F", "Cl", "Br", "I"];

/// A drag that started on an atom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drag {
    atom: AtomId,
    recorded: bool,
}

impl Mol3dBuilder {
    /// The tool, element, bond order, and history buttons.
    pub fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (tool, name) in [
                (BuildTool::Select, "Select"),
                (BuildTool::Draw, "Draw"),
                (BuildTool::Erase, "Erase"),
                (BuildTool::Move, "Move"),
            ] {
                ui.selectable_value(&mut self.tool, tool, name);
            }
            ui.separator();
            for symbol in ELEMENTS {
                if let Some(element) = Element::from_symbol(symbol) {
                    ui.selectable_value(&mut self.element, element, symbol);
                }
            }
            ui.separator();
            for (order, name) in [
                (BondOrder::Single, "Single"),
                (BondOrder::Double, "Double"),
                (BondOrder::Triple, "Triple"),
            ] {
                ui.selectable_value(&mut self.order, order, name);
            }
            ui.separator();
            if ui.button("Undo").clicked() {
                self.undo();
            }
            if ui.button("Redo").clicked() {
                self.redo();
            }
            let cleanable = self.engine.is_some() && !self.molecule.atoms.is_empty();
            if ui.add_enabled(cleanable, egui::Button::new("Clean up")).clicked() {
                self.error = self.clean_up().err().map(|error| error.to_string());
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }

    /// Draw the viewport and apply the pointer and keyboard to the molecule.
    pub fn show(&mut self, ui: &mut Ui) -> Mol3dResponse {
        let tool = self.tool;
        let dragging_atom = self.drag.is_some();
        let (shown, viewport) = self.view.show_claiming(ui, |view, viewport, response| {
            // Whether the drag belongs to an atom is decided once, when it starts. Asking
            // again on every frame let an atom that the orbit turned under the press point
            // take the drag over, which stopped the camera in mid-turn.
            let starting = response.drag_started() || !response.dragged();
            let origin = response.ctx.input(|input| input.pointer.press_origin());
            let on_atom = starting && origin.is_some_and(|origin| view.pick_atom(viewport, origin).is_some());
            Claim {
                drag: matches!(tool, BuildTool::Draw | BuildTool::Move) && (on_atom || dragging_atom),
                click: matches!(tool, BuildTool::Draw | BuildTool::Erase),
            }
        });
        self.pointer(ui, &shown, viewport);
        self.keyboard(ui, &shown);
        shown
    }

    fn pointer(&mut self, ui: &mut Ui, shown: &Mol3dResponse, viewport: Rect) {
        let response = &shown.response;
        let camera = self.view.camera;
        if response.drag_started_by(PointerButton::Primary) && matches!(self.tool, BuildTool::Draw | BuildTool::Move) {
            self.drag = response
                .ctx
                .input(|input| input.pointer.press_origin())
                .and_then(|origin| self.view.pick_atom(viewport, origin))
                .map(|atom| Drag { atom, recorded: false });
        }
        let pointer = response.interact_pointer_pos();
        if let Some(mut drag) = self.drag
            && let Some(pointer) = pointer
        {
            let Some(from) = self.molecule.atom(drag.atom).map(|atom| atom.position) else {
                self.drag = None;
                return;
            };
            let target = on_view_plane(camera, viewport, pointer, from);
            let released = response.drag_stopped_by(PointerButton::Primary);
            if self.tool == BuildTool::Move {
                if let Some(target) = target
                    && response.dragged_by(PointerButton::Primary)
                {
                    // The whole drag is one step of the history.
                    if !drag.recorded {
                        self.checkpoint();
                        drag.recorded = true;
                        self.drag = Some(drag);
                    }
                    self.shift(drag.atom, target);
                }
            } else if released {
                match self.view.pick_atom(viewport, pointer) {
                    Some(end) if end != drag.atom => {
                        self.connect(drag.atom, end);
                    }
                    Some(_) => {}
                    None => {
                        self.attach_from(drag.atom, target);
                    }
                }
            } else if let Some((start, _)) = camera.project(vector(from), viewport) {
                let color = ui.visuals().selection.stroke.color;
                ui.painter_at(viewport)
                    .line_segment([start, pointer], Stroke::new(2.0, color));
            }
            if released {
                self.drag = None;
            }
        }
        if response.clicked_by(PointerButton::Primary)
            && let Some(pointer) = pointer
        {
            self.click(camera, viewport, pointer);
        }
    }

    /// Grow from `atom`; from a hydrogen, grow from its parent in its place.
    fn attach_from(&mut self, atom: AtomId, toward: Option<[f64; 3]>) {
        let parent = self.hydrogen_parent(atom).unwrap_or(atom);
        self.attach(parent, toward);
    }

    fn click(&mut self, camera: Camera3D, viewport: Rect, pointer: egui::Pos2) {
        let atom = self.view.pick_atom(viewport, pointer);
        let bond = self.view.scene.pick_bond(camera, viewport, pointer, 7.0);
        match (self.tool, atom, bond) {
            (BuildTool::Draw, Some(atom), _) => {
                self.set_element(atom);
            }
            (BuildTool::Draw, None, Some(bond)) => {
                self.cycle_bond(bond);
            }
            (BuildTool::Draw, None, None) => {
                if let Some(position) = on_view_plane(
                    camera,
                    viewport,
                    pointer,
                    [camera.target.x, camera.target.y, camera.target.z],
                ) {
                    self.add_atom_at(position);
                }
            }
            (BuildTool::Erase, Some(atom), _) => {
                self.erase_atom(atom);
            }
            (BuildTool::Erase, None, Some(bond)) => {
                self.erase_bond(bond);
            }
            _ => {}
        }
    }

    fn keyboard(&mut self, ui: &mut Ui, shown: &Mol3dResponse) {
        if !shown.response.contains_pointer() {
            return;
        }
        let (undo, redo, delete, up, down) = ui.input(|input| {
            let command = input.modifiers.command;
            let z = command && input.key_pressed(Key::Z);
            (
                z && !input.modifiers.shift,
                (command && input.key_pressed(Key::Y)) || (z && input.modifiers.shift),
                input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace),
                input.key_pressed(Key::Plus),
                input.key_pressed(Key::Minus),
            )
        });
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if delete {
            let selected = self.view.selection.atoms().iter().copied().collect::<Vec<_>>();
            for atom in selected {
                self.erase_atom(atom);
            }
        }
        if let Some(atom) = shown.hovered {
            if up {
                self.change_charge(atom, 1);
            }
            if down {
                self.change_charge(atom, -1);
            }
        }
        let typed = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Text(text) => Element::from_symbol(&text.to_uppercase()),
                _ => None,
            })
        });
        if let Some(element) = typed {
            self.element = element;
        }
    }
}

fn vector(point: [f64; 3]) -> crate::math::Vec3 {
    crate::math::Vec3::new(point[0], point[1], point[2])
}

/// Where the ray under `pointer` crosses the plane facing the camera through `through`.
pub(super) fn on_view_plane(
    camera: Camera3D,
    viewport: Rect,
    pointer: egui::Pos2,
    through: [f64; 3],
) -> Option<[f64; 3]> {
    let ray = camera.ray(pointer, viewport);
    let normal = camera.forward();
    let denominator = ray.direction.dot(normal);
    if denominator.abs() < 1e-9 {
        return None;
    }
    let distance = (vector(through) - ray.origin).dot(normal) / denominator;
    let point = ray.origin + ray.direction * distance;
    Some([point.x, point.y, point.z])
}
