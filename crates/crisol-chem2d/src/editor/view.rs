//! The editor widget interaction and overlays.

use crisol_chem_core::{AtomId, BondOrder, BondStereo, Element, SelectionMode};
use egui::{CursorIcon, Event, Key, PointerButton, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::{AtomEditorState, Chem2dEditor, Chem2dResponse, Drag, EditorTool, normalized_label, selection_mode};
use crate::history::{Command, is_single_only};
use crate::interact::{Hit, hit_test, select_lasso, select_rect};
use crate::paint;
use crate::templates::snap_angle;

/// Bond length used by the drag-to-draw gesture, in Angstrom.
const DRAW_BOND_LENGTH: f64 = 1.5;
/// Pointer travel in Angstrom before a press becomes a drawn bond.
const DRAW_THRESHOLD: f64 = 0.35;
/// How long two typed letters still form one element symbol.
const ELEMENT_TYPING_WINDOW: f64 = 0.9;
/// Padding around a selection, in screen points.
const SELECTION_PADDING: f32 = 8.0;
/// Distance from the top of the selection box to the rotation handle.
const ROTATION_HANDLE_OFFSET: f32 = 24.0;
/// Screen-space radius for hitting the rotation handle.
const ROTATION_HANDLE_HIT: f32 = 11.0;
/// Screen-space radius drawn for the rotation handle.
const ROTATION_HANDLE_RADIUS: f32 = 5.0;

impl Chem2dEditor {
    /// Draw and interact with the editor.
    pub fn show(&mut self, ui: &mut Ui) -> Chem2dResponse {
        if let EditorTool::AddAtom(element) = self.tool {
            self.draw_element = element;
        }

        let available = ui.available_size();
        let size = vec2(available.x.max(240.0), available.y.max(200.0));
        let (viewport, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        self.viewport = viewport;
        // A press on Space or Enter also counts as a click of a focused widget: only the
        // mouse draws.
        let clicked = response.clicked_by(PointerButton::Primary);
        if clicked || response.drag_started() {
            response.request_focus();
        }
        if response.has_focus() {
            // The arrows move the selection and Escape clears it: keep egui from using them
            // to leave the editor.
            let filter = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
                ..Default::default()
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
        }
        let mut changed = false;
        let mut selection_changed = false;
        let pointer = response.hover_pos();
        let world = pointer.map(|pointer| self.camera.screen_to_world(pointer, viewport));
        let tolerance = 10.0 / self.camera.zoom;
        let hovered = world.and_then(|point| hit_test(&self.document.molecule, point, tolerance));
        if self.tool == EditorTool::Select {
            if let Some(pointer) = pointer
                && let Some(rect) = self.selection_screen_bounds(viewport)
            {
                if pointer.distance(rotation_handle(rect)) <= ROTATION_HANDLE_HIT {
                    ui.ctx()
                        .set_cursor_icon(if matches!(self.drag.as_ref(), Some(Drag::Rotate { .. })) {
                            CursorIcon::Grabbing
                        } else {
                            CursorIcon::Grab
                        });
                } else if rect.contains(pointer) {
                    ui.ctx().set_cursor_icon(CursorIcon::Move);
                }
            }
            if matches!(self.drag.as_ref(), Some(Drag::Move { .. } | Drag::Rotate { .. })) {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
        }

        if let Some(pointer) = pointer {
            let (scroll, pinch) = ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
            if pinch != 1.0 {
                self.camera.zoom_at(f64::from(pinch), pointer, viewport);
            } else if scroll != 0.0 {
                self.camera
                    .zoom_at((f64::from(scroll) * 0.002).exp(), pointer, viewport);
                ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
            }
        }

        if response.drag_started() {
            let press = ui
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            let press_world = press.map(|press| self.camera.screen_to_world(press, viewport));
            let selection_drag = if self.tool == EditorTool::Select {
                self.selection_drag_start(press, press_world.or(world), viewport)
            } else {
                None
            };
            self.drag = Some(if let Some(drag) = selection_drag {
                drag
            } else {
                match self.tool {
                    EditorTool::Pan => Drag::Pan,
                    _ if response.drag_started_by(PointerButton::Middle) => Drag::Pan,
                    EditorTool::Lasso => Drag::Lasso { points: Vec::new() },
                    EditorTool::AddBond => {
                        // The bond starts where the button went down: by the time the drag
                        // is recognised the pointer has already left the atom.
                        let start = press_world.or(world);
                        let from = match start.and_then(|point| hit_test(&self.document.molecule, point, tolerance)) {
                            Some(Hit::Atom(atom)) => Some(atom),
                            _ => None,
                        };
                        let from_position = from
                            .and_then(|atom| self.document.molecule.position_2d(atom))
                            .or(start)
                            .unwrap_or([0.0; 2]);
                        Drag::DrawBond {
                            from,
                            from_position,
                            to: None,
                            current: from_position,
                            moved: false,
                        }
                    }
                    EditorTool::Select => match press_world
                        .or(world)
                        .and_then(|point| hit_test(&self.document.molecule, point, tolerance))
                    {
                        Some(Hit::Atom(atom)) => {
                            let ids = if self.selection.atoms().contains(&atom) {
                                self.selection.atoms().iter().copied().collect::<Vec<_>>()
                            } else {
                                vec![atom]
                            };
                            let atoms = ids
                                .into_iter()
                                .filter_map(|id| self.document.molecule.position_2d(id).map(|position| (id, position)))
                                .collect();
                            Drag::Move {
                                atoms,
                                start: press_world.or(world).unwrap_or([0.0; 2]),
                                delta: [0.0; 2],
                            }
                        }
                        _ => Drag::Rect {
                            start: world.unwrap_or([0.0; 2]),
                            current: world.unwrap_or([0.0; 2]),
                        },
                    },
                    _ => Drag::Rect {
                        start: world.unwrap_or([0.0; 2]),
                        current: world.unwrap_or([0.0; 2]),
                    },
                }
            });
        }

        if response.dragged()
            && let Some(drag) = &mut self.drag
        {
            match drag {
                Drag::Pan => self.camera.pan(response.drag_delta()),
                Drag::Move { atoms, start, delta } => {
                    if let Some(current) = world {
                        *delta = [current[0] - start[0], current[1] - start[1]];
                        for (id, origin) in atoms {
                            self.document
                                .molecule
                                .set_position_2d(*id, [origin[0] + delta[0], origin[1] + delta[1]]);
                        }
                    }
                }
                Drag::Rotate {
                    atoms,
                    center,
                    last_angle,
                    angle,
                } => {
                    if let Some(current) = world {
                        let current_angle = (current[1] - center[1]).atan2(current[0] - center[0]);
                        *angle += wrap_signed(current_angle - *last_angle);
                        *last_angle = current_angle;
                        let (sine, cosine) = angle.sin_cos();
                        for (id, origin) in atoms {
                            let x = origin[0] - center[0];
                            let y = origin[1] - center[1];
                            self.document.molecule.set_position_2d(
                                *id,
                                [center[0] + x * cosine - y * sine, center[1] + x * sine + y * cosine],
                            );
                        }
                    }
                }
                Drag::Rect { current, .. } => {
                    if let Some(point) = world {
                        *current = point;
                    }
                }
                Drag::Lasso { points } => {
                    if let Some(current) = world
                        && points
                            .last()
                            .is_none_or(|last| (last[0] - current[0]).abs() + (last[1] - current[1]).abs() > 0.02)
                    {
                        points.push(current);
                    }
                }
                Drag::DrawBond {
                    from,
                    from_position,
                    to,
                    current,
                    moved,
                } => {
                    if let Some(pointer) = world {
                        let target = match hit_test(&self.document.molecule, pointer, tolerance) {
                            Some(Hit::Atom(atom)) if Some(atom) != *from => Some(atom),
                            _ => None,
                        };
                        *moved |= (pointer[0] - from_position[0]).hypot(pointer[1] - from_position[1]) > DRAW_THRESHOLD;
                        *to = target;
                        *current = target
                            .and_then(|atom| self.document.molecule.position_2d(atom))
                            .unwrap_or_else(|| snapped_endpoint(*from_position, pointer));
                    }
                }
            }
        }

        if response.drag_stopped()
            && let Some(drag) = self.drag.take()
        {
            match drag {
                Drag::Pan => {}
                Drag::Move { atoms, delta, .. } => {
                    if delta[0].abs() + delta[1].abs() > 1.0e-6 {
                        let ids = atoms.iter().map(|(id, _)| *id).collect::<Vec<_>>();
                        for (id, origin) in &atoms {
                            self.document.molecule.set_position_2d(*id, *origin);
                        }
                        if self
                            .history
                            .execute(
                                &mut self.document,
                                &mut self.selection,
                                &Command::TranslateFragment { atoms: ids, delta },
                            )
                            .is_ok()
                        {
                            changed = true;
                        }
                    }
                }
                Drag::Rotate {
                    atoms, center, angle, ..
                } => {
                    for (id, origin) in &atoms {
                        self.document.molecule.set_position_2d(*id, *origin);
                    }
                    if angle.abs() > 1.0e-6 {
                        let ids = atoms.iter().map(|(id, _)| *id).collect::<Vec<_>>();
                        if self
                            .execute(&Command::RotateFragment {
                                atoms: ids,
                                center,
                                radians: angle,
                            })
                            .is_ok()
                        {
                            changed = true;
                        }
                    }
                }
                Drag::Rect { start, current } => {
                    let mode = selection_mode(ui);
                    let before = self.selection.clone();
                    select_rect(&self.document.molecule, &mut self.selection, start, current, mode);
                    selection_changed = self.selection != before;
                }
                Drag::Lasso { points } => {
                    let mode = selection_mode(ui);
                    let before = self.selection.clone();
                    select_lasso(&self.document.molecule, &mut self.selection, &points, mode);
                    selection_changed = self.selection != before;
                }
                Drag::DrawBond {
                    from,
                    from_position,
                    to,
                    current,
                    moved,
                } => {
                    if moved
                        && self
                            .execute(&Command::DrawBond {
                                from,
                                from_position,
                                to,
                                to_position: current,
                                order: self.bond_order,
                                element: self.draw_element,
                                stereo: self.tool_stereo(),
                            })
                            .is_ok()
                    {
                        changed = true;
                    }
                }
            }
        }

        if clicked && let Some(point) = world {
            let hit = hit_test(&self.document.molecule, point, tolerance);
            match self.tool {
                EditorTool::Select => {
                    let before = self.selection.clone();
                    match hit {
                        Some(Hit::Atom(atom)) => self.selection.select_atom(atom, selection_mode(ui)),
                        Some(Hit::Bond(bond)) => self.selection.select_bond(bond, selection_mode(ui)),
                        None => {
                            let keep = pointer.is_some_and(|pointer| {
                                self.selection_screen_bounds(viewport).is_some_and(|rect| {
                                    rect.contains(pointer)
                                        || pointer.distance(rotation_handle(rect)) <= ROTATION_HANDLE_HIT
                                })
                            });
                            if !keep {
                                self.selection.clear();
                            }
                        }
                    }
                    selection_changed = self.selection != before;
                }
                EditorTool::AddAtom(element) => {
                    let before = self.selection.clone();
                    match hit {
                        Some(Hit::Atom(atom)) => {
                            self.selection.select_atom(atom, SelectionMode::Replace);
                            if self.set_selected_element(element).unwrap_or(false) {
                                changed = true;
                            }
                        }
                        Some(Hit::Bond(bond)) => {
                            self.selection.select_bond(bond, SelectionMode::Replace);
                        }
                        None => {
                            if self.add_atom(element, point).is_ok() {
                                changed = true;
                            }
                        }
                    }
                    selection_changed |= self.selection != before;
                }
                EditorTool::AddBond => match hit {
                    Some(Hit::Atom(atom)) => {
                        let before = self.selection.clone();
                        let from_position = self.document.molecule.position_2d(atom).unwrap_or([0.0; 2]);
                        if let Some(to_position) = sprout_endpoint(&self.document.molecule, atom)
                            && self
                                .execute(&Command::DrawBond {
                                    from: Some(atom),
                                    from_position,
                                    to: None,
                                    to_position,
                                    order: self.bond_order,
                                    element: self.draw_element,
                                    stereo: self.tool_stereo(),
                                })
                                .is_ok()
                        {
                            changed = true;
                        }
                        selection_changed |= self.selection != before;
                    }
                    Some(Hit::Bond(bond)) => {
                        let before = self.selection.clone();
                        self.selection.select_bond(bond, SelectionMode::Replace);
                        let drawn = self
                            .document
                            .molecule
                            .bond(bond)
                            .map(|entry| (entry.order, entry.stereo));
                        let stereo = self.tool_stereo();
                        let edited = match drawn {
                            // The same wedge again turns it around.
                            Some((order, now))
                                if stereo != BondStereo::None && now == stereo && order == self.bond_order =>
                            {
                                self.execute(&Command::ReverseBond { bond }).is_ok()
                            }
                            Some((order, _)) => {
                                let order = match (order, self.bond_order) {
                                    // A plain bond tool goes from single to double and back.
                                    (BondOrder::Single, BondOrder::Single) if stereo == BondStereo::None => {
                                        BondOrder::Double
                                    }
                                    (BondOrder::Double, BondOrder::Double) => BondOrder::Single,
                                    (_, chosen) => chosen,
                                };
                                let ordered = self.set_selected_bond_order(order).unwrap_or(false);
                                self.set_selected_bond_stereo(stereo).unwrap_or(false) || ordered
                            }
                            None => false,
                        };
                        changed |= edited;
                        selection_changed |= self.selection != before;
                    }
                    None => {
                        let before = self.selection.clone();
                        if self
                            .execute(&Command::DrawBond {
                                from: None,
                                from_position: point,
                                to: None,
                                to_position: [point[0] + DRAW_BOND_LENGTH, point[1]],
                                order: self.bond_order,
                                element: self.draw_element,
                                stereo: self.tool_stereo(),
                            })
                            .is_ok()
                        {
                            changed = true;
                        }
                        selection_changed |= self.selection != before;
                    }
                },
                EditorTool::Charge { delta } => {
                    let before = self.selection.clone();
                    if let Some(Hit::Atom(atom)) = hit {
                        self.selection.select_atom(atom, SelectionMode::Replace);
                        if self.adjust_selected_charge(delta).unwrap_or(false) {
                            changed = true;
                        }
                    }
                    selection_changed |= self.selection != before;
                }
                EditorTool::AttachFragment => {
                    let smiles = self.fragment_smiles.clone();
                    if !smiles.trim().is_empty() {
                        let result = if let Some(Hit::Atom(atom)) = hit {
                            self.attach_smiles(&smiles, atom)
                        } else {
                            self.insert_smiles(&smiles, point)
                        };
                        if result.is_ok() {
                            changed = true;
                        }
                    }
                }
                EditorTool::Erase => {
                    if let Some(hit) = hit {
                        self.selection.clear();
                        match hit {
                            Hit::Atom(atom) => {
                                self.selection.select_atom(atom, SelectionMode::Replace);
                            }
                            Hit::Bond(bond) => {
                                self.selection.select_bond(bond, SelectionMode::Replace);
                            }
                        }
                        if self.delete_selection().is_ok() {
                            changed = true;
                            selection_changed = true;
                        }
                    }
                }
                EditorTool::AddRing(template) => {
                    let result = match hit {
                        Some(Hit::Atom(atom)) => self.attach_ring(template, atom),
                        Some(Hit::Bond(bond)) => self.fuse_ring(template, bond),
                        None => self.add_ring(template, point, 0.0),
                    };
                    if result.is_ok() {
                        changed = true;
                    }
                }
                EditorTool::AddChain { count } => {
                    // On an atom the chain grows from it; elsewhere it starts a new one.
                    let result = if let Some(Hit::Atom(atom)) = hit {
                        self.attach_chain(atom, count)
                    } else {
                        self.add_chain(point, count, 0.0)
                    };
                    if result.is_ok() {
                        changed = true;
                    }
                }
                EditorTool::Pan | EditorTool::Lasso => {}
            }
        }

        if response.double_clicked()
            && self.tool == EditorTool::Select
            && let Some(Hit::Atom(atom)) = world.and_then(|point| hit_test(&self.document.molecule, point, tolerance))
            && let Some(entry) = self.document.molecule.atom(atom)
        {
            self.atom_editor = Some(AtomEditorState {
                atom,
                symbol: entry.element.symbol().to_owned(),
                isotope: self.document.molecule.isotope(atom).unwrap_or(0),
                charge: i32::from(entry.charge),
                label: entry.label.clone().unwrap_or_default(),
            });
            let before = self.selection.clone();
            self.selection.select_atom(atom, SelectionMode::Replace);
            selection_changed |= self.selection != before;
        }

        let other_widget_focused = ui.memory(|memory| memory.focused().is_some_and(|id| id != response.id));
        if !ui.ctx().text_edit_focused() && !other_widget_focused && (response.has_focus() || response.hovered()) {
            let (edited, selection_delta) = self.handle_keyboard(ui, hovered, world, viewport);
            changed |= edited;
            selection_changed |= selection_delta;
        }

        paint::paint(
            ui,
            viewport,
            &self.document,
            self.camera,
            &self.selection,
            self.grid,
            hovered,
        );
        self.paint_overlay(ui, viewport, hovered);
        if self.show_atom_editor(ui, viewport) {
            changed = true;
        }
        Chem2dResponse {
            response,
            changed,
            selection_changed,
            hovered,
        }
    }

    /// The drawing the bond tool gives. Only a single bond takes a wedge.
    fn tool_stereo(&self) -> BondStereo {
        if self.bond_order != BondOrder::Single && is_single_only(self.bond_stereo) {
            BondStereo::None
        } else {
            self.bond_stereo
        }
    }

    fn selected_geometry_atoms(&self) -> Vec<AtomId> {
        let mut atoms = std::collections::BTreeSet::new();
        for atom in self.selection.atoms() {
            if self.document.molecule.atom(*atom).is_some() {
                atoms.insert(*atom);
            }
        }
        for bond in self.selection.bonds() {
            if let Some(entry) = self.document.molecule.bonds.iter().find(|entry| entry.id == *bond) {
                atoms.insert(entry.a);
                atoms.insert(entry.b);
            }
        }
        atoms.into_iter().collect()
    }

    fn selected_center(&self, atoms: &[AtomId]) -> Option<[f64; 2]> {
        let mut sum = [0.0; 2];
        let mut count = 0.0;
        for atom in atoms {
            if let Some(position) = self.document.molecule.position_2d(*atom) {
                sum[0] += position[0];
                sum[1] += position[1];
                count += 1.0;
            }
        }
        (count > 0.0).then(|| [sum[0] / count, sum[1] / count])
    }

    fn selection_screen_bounds(&self, viewport: Rect) -> Option<Rect> {
        let mut bounds: Option<Rect> = None;
        for atom in self.selected_geometry_atoms() {
            let Some(position) = self.document.molecule.position_2d(atom) else {
                continue;
            };
            let point = self.camera.world_to_screen(position, viewport);
            let point_rect = Rect::from_min_size(point, Vec2::ZERO);
            bounds = Some(bounds.map_or(point_rect, |current| current.union(point_rect)));
        }
        bounds.map(|rect| rect.expand(SELECTION_PADDING))
    }

    fn selection_drag_start(
        &self,
        pointer: Option<egui::Pos2>,
        world: Option<[f64; 2]>,
        viewport: Rect,
    ) -> Option<Drag> {
        let pointer = pointer?;
        let rect = self.selection_screen_bounds(viewport)?;
        let atoms = self.selected_geometry_atoms();
        let origins = atoms
            .iter()
            .filter_map(|id| self.document.molecule.position_2d(*id).map(|position| (*id, position)))
            .collect::<Vec<_>>();
        if origins.is_empty() {
            return None;
        }
        if pointer.distance(rotation_handle(rect)) <= ROTATION_HANDLE_HIT {
            let center = self.selected_center(&atoms)?;
            let start_world = world.unwrap_or_else(|| self.camera.screen_to_world(pointer, viewport));
            let start_angle = (start_world[1] - center[1]).atan2(start_world[0] - center[0]);
            return Some(Drag::Rotate {
                atoms: origins,
                center,
                last_angle: start_angle,
                angle: 0.0,
            });
        }
        if rect.contains(pointer) {
            return Some(Drag::Move {
                atoms: origins,
                start: world.unwrap_or([0.0; 2]),
                delta: [0.0; 2],
            });
        }
        None
    }

    fn handle_keyboard(
        &mut self,
        ui: &Ui,
        hovered: Option<Hit>,
        world: Option<[f64; 2]>,
        viewport: Rect,
    ) -> (bool, bool) {
        let mut changed = false;
        let mut selection_changed = false;
        let hovered_atom = match hovered {
            Some(Hit::Atom(atom)) => Some(atom),
            _ => None,
        };
        let (undo, redo, delete, select_all, escape, clean) = ui.input(|input| {
            let command = input.modifiers.command;
            (
                command && input.key_pressed(Key::Z) && !input.modifiers.shift,
                command && ((input.key_pressed(Key::Z) && input.modifiers.shift) || input.key_pressed(Key::Y)),
                input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace),
                command && input.key_pressed(Key::A),
                input.key_pressed(Key::Escape),
                command && input.modifiers.shift && input.key_pressed(Key::K),
            )
        });
        if escape {
            let had_editor = self.atom_editor.take().is_some();
            if !self.selection.is_empty() || had_editor {
                self.selection.clear();
                selection_changed = true;
            }
        }
        if undo && self.undo() {
            changed = true;
            selection_changed = true;
        }
        if redo && self.redo() {
            changed = true;
            selection_changed = true;
        }
        if select_all && self.select_all() {
            selection_changed = true;
        }
        if delete && !self.selection.is_empty() && self.delete_selection().is_ok() {
            changed = true;
            selection_changed = true;
        }
        if clean && self.clean_layout().is_ok() {
            changed = true;
        }

        let (command, alt, shift) =
            ui.input(|input| (input.modifiers.command, input.modifiers.alt, input.modifiers.shift));
        if !command && !alt {
            let (order, rotate, nudge, stereo, events) = ui.input(|input| {
                let order = if input.key_pressed(Key::Num1) {
                    Some(BondOrder::Single)
                } else if input.key_pressed(Key::Num2) {
                    Some(BondOrder::Double)
                } else if input.key_pressed(Key::Num3) {
                    Some(BondOrder::Triple)
                } else if input.key_pressed(Key::Num4) {
                    Some(BondOrder::Aromatic)
                } else {
                    None
                };
                let nudge = if input.key_pressed(Key::ArrowLeft) {
                    Some([-1.0, 0.0])
                } else if input.key_pressed(Key::ArrowRight) {
                    Some([1.0, 0.0])
                } else if input.key_pressed(Key::ArrowUp) {
                    Some([0.0, 1.0])
                } else if input.key_pressed(Key::ArrowDown) {
                    Some([0.0, -1.0])
                } else {
                    None
                };
                let stereo = if input.key_pressed(Key::W) {
                    Some(BondStereo::Wedge)
                } else if input.key_pressed(Key::H) {
                    Some(BondStereo::Hash)
                } else {
                    None
                };
                (
                    order,
                    input.key_pressed(Key::Space),
                    nudge,
                    stereo,
                    input.events.clone(),
                )
            });
            if let Some(order) = order {
                self.bond_order = order;
                if !self.selection.bonds().is_empty() {
                    if self.set_selected_bond_order(order).unwrap_or(false) {
                        changed = true;
                    }
                } else if let Some(Hit::Bond(bond)) = hovered
                    && self
                        .document
                        .molecule
                        .bonds
                        .iter()
                        .any(|entry| entry.id == bond && entry.order != order)
                    && self
                        .execute(&Command::SetBondOrders {
                            bonds: vec![bond],
                            order,
                        })
                        .is_ok()
                {
                    changed = true;
                }
            }
            if rotate && self.rotate_selection(std::f64::consts::FRAC_PI_6).is_ok() {
                changed = true;
            }
            if let Some(direction) = nudge {
                let step = if shift { 1.0 } else { 0.1 };
                if self
                    .nudge_selection([direction[0] * step, direction[1] * step])
                    .unwrap_or(false)
                {
                    changed = true;
                }
            }
            let mut stereo_applied = false;
            // Over no bond, `H` and `W` are the elements hydrogen and tungsten.
            if let Some(stereo) = stereo {
                if !self.selection.bonds().is_empty() {
                    if self.set_selected_bond_stereo(stereo).unwrap_or(false) {
                        changed = true;
                    }
                    stereo_applied = true;
                } else if let Some(Hit::Bond(bond)) = hovered {
                    stereo_applied = true;
                    if self
                        .document
                        .molecule
                        .bonds
                        .iter()
                        .any(|entry| entry.id == bond && entry.stereo != stereo)
                        && self
                            .execute(&Command::SetBondStereos {
                                bonds: vec![bond],
                                stereo,
                            })
                            .is_ok()
                    {
                        changed = true;
                    }
                }
            }
            let now = ui.input(|input| input.time);
            for event in events {
                match event {
                    Event::Text(text) if !stereo_applied => {
                        if text == "+" {
                            changed |= self.adjust_charge_around(hovered_atom, 1);
                        } else if text == "-" || text == "−" {
                            changed |= self.adjust_charge_around(hovered_atom, -1);
                        } else if text.chars().all(|character| character.is_ascii_alphabetic()) {
                            changed |= self.type_element(&text, hovered_atom, now);
                        }
                    }
                    other => changed |= self.clipboard_event(ui, &other, hovered_atom, world, viewport),
                }
            }
        } else {
            // Command shortcuts still reach the clipboard.
            let events = ui.input(|input| input.events.clone());
            for event in events {
                changed |= self.clipboard_event(ui, &event, hovered_atom, world, viewport);
            }
        }
        (changed, selection_changed)
    }

    fn type_element(&mut self, text: &str, hovered: Option<AtomId>, now: f64) -> bool {
        if now - self.element_buffer_time > ELEMENT_TYPING_WINDOW {
            self.element_buffer.clear();
        }
        self.element_buffer_time = now;
        self.element_buffer.push_str(text);
        let chars = self.element_buffer.chars().collect::<Vec<_>>();
        if chars.len() > 2 {
            self.element_buffer = chars[chars.len() - 2..].iter().collect();
        }
        let buffer = self.element_buffer.clone();
        let element = match Element::from_symbol(&buffer) {
            Some(element) => element,
            None => {
                let Some(last) = buffer.chars().last().map(|character| character.to_string()) else {
                    return false;
                };
                self.element_buffer = last.clone();
                let Some(element) = Element::from_symbol(&last) else {
                    self.element_buffer.clear();
                    return false;
                };
                element
            }
        };
        if !self.selection.atoms().is_empty() {
            return self.set_selected_element(element).unwrap_or(false);
        }
        if let Some(atom) = hovered
            && self.document.molecule.atom(atom).is_some()
            && self
                .execute(&Command::SetAtomElements {
                    atoms: vec![atom],
                    element,
                })
                .is_ok()
        {
            return true;
        }
        self.draw_element = element;
        if !matches!(self.tool, EditorTool::AddBond) {
            self.tool = EditorTool::AddAtom(element);
        }
        false
    }

    fn adjust_charge_around(&mut self, hovered: Option<AtomId>, delta: i8) -> bool {
        if !self.selection.atoms().is_empty() {
            return self.adjust_selected_charge(delta).unwrap_or(false);
        }
        let Some(atom) = hovered else {
            return false;
        };
        if self.document.molecule.atom(atom).is_none() {
            return false;
        }
        self.execute(&Command::AdjustAtomCharges {
            atoms: vec![atom],
            delta,
        })
        .is_ok()
    }

    fn paint_overlay(&self, ui: &Ui, viewport: Rect, hovered: Option<Hit>) {
        let painter = ui.painter_at(viewport);
        let selection = ui.visuals().selection.stroke.color;
        if self.drag.is_none()
            && self.tool == EditorTool::AddBond
            && let Some(Hit::Atom(atom)) = hovered
            && let (Some(from), Some(to)) = (
                self.document.molecule.position_2d(atom),
                sprout_endpoint(&self.document.molecule, atom),
            )
        {
            self.paint_draft_bond(ui, &painter, viewport, from, to, true);
        }
        match &self.drag {
            Some(Drag::Rect { start, current }) => {
                let a = self.camera.world_to_screen(*start, viewport);
                let b = self.camera.world_to_screen(*current, viewport);
                painter.rect(
                    Rect::from_two_pos(a, b),
                    0.0,
                    selection.gamma_multiply(0.06),
                    Stroke::new(1.0, selection),
                    egui::StrokeKind::Inside,
                );
            }
            Some(Drag::Lasso { points }) if points.len() > 1 => {
                let points = points
                    .iter()
                    .map(|point| self.camera.world_to_screen(*point, viewport))
                    .collect::<Vec<_>>();
                painter.add(egui::Shape::line(points, Stroke::new(1.0, selection)));
            }
            Some(Drag::DrawBond {
                from_position,
                to,
                current,
                ..
            }) => {
                self.paint_draft_bond(ui, &painter, viewport, *from_position, *current, to.is_none());
            }
            _ => {}
        }
        if !matches!(self.drag.as_ref(), Some(Drag::Rect { .. } | Drag::Lasso { .. })) {
            self.paint_selection_box(
                &painter,
                viewport,
                ui.visuals().selection.stroke.color,
                ui.visuals().panel_fill,
            );
        }
    }

    fn paint_selection_box(&self, painter: &egui::Painter, viewport: Rect, color: egui::Color32, fill: egui::Color32) {
        let Some(rect) = self.selection_screen_bounds(viewport) else {
            return;
        };
        let stroke = Stroke::new(1.2, color);
        let outline = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
            rect.left_top(),
        ];
        painter.extend(egui::Shape::dashed_line(&outline, stroke, 5.0, 3.0));
        let handle = rotation_handle(rect);
        painter.line_segment([pos2(rect.center().x, rect.top()), handle], Stroke::new(1.0, color));
        painter.circle(handle, ROTATION_HANDLE_RADIUS, fill, Stroke::new(1.5, color));
    }

    fn paint_draft_bond(
        &self,
        ui: &Ui,
        painter: &egui::Painter,
        viewport: Rect,
        from: [f64; 2],
        to: [f64; 2],
        ghost: bool,
    ) {
        let color = ui.visuals().selection.stroke.color;
        let start = self.camera.world_to_screen(from, viewport);
        let end = self.camera.world_to_screen(to, viewport);
        if !start.is_finite() || !end.is_finite() {
            return;
        }
        if start.distance(end) > 1.0 {
            painter.extend(egui::Shape::dashed_line(
                &[start, end],
                Stroke::new(1.5, color),
                5.0,
                3.0,
            ));
        }
        if ghost {
            let [r, g, b] = self.draw_element.cpk_color();
            let fill = egui::Color32::from_rgb(r, g, b).gamma_multiply(0.45);
            painter.circle(end, 8.0, fill, Stroke::new(1.5, color));
            painter.text(
                end,
                egui::Align2::CENTER_CENTER,
                self.draw_element.symbol(),
                egui::FontId::proportional(10.0),
                ui.visuals().text_color(),
            );
        }
    }

    fn show_atom_editor(&mut self, ui: &Ui, viewport: Rect) -> bool {
        let Some(mut state) = self.atom_editor.clone() else {
            return false;
        };
        let Some(atom) = self.document.molecule.atom(state.atom) else {
            self.atom_editor = None;
            return false;
        };
        let anchor = self
            .camera
            .world_to_screen([atom.position[0], atom.position[1]], viewport);
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Atom properties")
            .id(ui.scope_id().with("chem2d_atom_editor"))
            .collapsible(false)
            .resizable(false)
            .default_pos(anchor + vec2(14.0, 14.0))
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                egui::Grid::new("chem2d_atom_fields")
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        let name = ui.label("Element").id;
                        ui.text_edit_singleline(&mut state.symbol).labelled_by(name);
                        ui.end_row();
                        let name = ui.label("Isotope").id;
                        ui.add(egui::DragValue::new(&mut state.isotope).range(0..=999))
                            .labelled_by(name)
                            .on_hover_text("Mass number; 0 is the natural mixture");
                        ui.end_row();
                        let name = ui.label("Charge").id;
                        ui.add(egui::DragValue::new(&mut state.charge).range(-15..=15))
                            .labelled_by(name);
                        ui.end_row();
                        let name = ui.label("Label").id;
                        ui.text_edit_singleline(&mut state.label).labelled_by(name);
                        ui.end_row();
                    });
                if Element::from_symbol(state.symbol.trim()).is_none() {
                    ui.colored_label(ui.visuals().error_fg_color, "Unknown element symbol");
                }
                ui.horizontal(|ui| {
                    if ui.button("Apply").clicked() {
                        apply = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if !open || cancel {
            self.atom_editor = None;
            return false;
        }
        if apply && let Some(element) = Element::from_symbol(state.symbol.trim()) {
            let label = normalized_label(Some(state.label.as_str()));
            let charge = state.charge.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8;
            let result = self.execute(&Command::SetAtomIdentity {
                atom: state.atom,
                element,
                charge,
                label,
                isotope: (state.isotope > 0).then_some(state.isotope),
            });
            self.atom_editor = None;
            return result.is_ok();
        }
        self.atom_editor = Some(state);
        false
    }
}

/// Where a click on `atom` sprouts its next bond.
///
/// The direction is 120 degrees from an existing bond, which keeps a chain zigzagging
/// the way the bond tools in ChemDraw and MolView do. With no neighbours the bond grows
/// to the right, and a new direction is chosen to leave the largest gap between bonds.
fn sprout_endpoint(molecule: &crate::document::Molecule2D, atom: AtomId) -> Option<[f64; 2]> {
    let entry = molecule.atom(atom)?;
    let angle = crate::templates::sprout_angle(molecule, atom, DRAW_BOND_LENGTH)?;
    Some([
        entry.position[0] + DRAW_BOND_LENGTH * angle.cos(),
        entry.position[1] + DRAW_BOND_LENGTH * angle.sin(),
    ])
}

fn rotation_handle(rect: Rect) -> egui::Pos2 {
    pos2(rect.center().x, rect.top() - ROTATION_HANDLE_OFFSET)
}

fn wrap_signed(angle: f64) -> f64 {
    let mut angle = angle.rem_euclid(std::f64::consts::TAU);
    if angle > std::f64::consts::PI {
        angle -= std::f64::consts::TAU;
    }
    angle
}

fn snapped_endpoint(start: [f64; 2], pointer: [f64; 2]) -> [f64; 2] {
    let delta = [pointer[0] - start[0], pointer[1] - start[1]];
    if delta[0].hypot(delta[1]) <= f64::EPSILON {
        return start;
    }
    let angle = snap_angle(delta[1].atan2(delta[0]), 30.0);
    [
        start[0] + DRAW_BOND_LENGTH * angle.cos(),
        start[1] + DRAW_BOND_LENGTH * angle.sin(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crisol_chem_core::{ChemSelection, DocumentId};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    use crate::ChemDocument;
    use crate::templates::RingTemplate;

    fn pointer_button(position: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        }
    }

    fn run_editor(context: &egui::Context, editor: &mut Chem2dEditor, events: Vec<Event>) -> Chem2dResponse {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };
        input.events = events;
        let mut response = None;
        let mut output = context.run_ui(input, |ui| {
            response = Some(editor.show(ui));
        });
        output.textures_delta.clear();
        response.expect("a response")
    }

    fn click_editor(context: &egui::Context, editor: &mut Chem2dEditor, position: Pos2) {
        run_editor(context, editor, vec![Event::PointerMoved(position)]);
        run_editor(context, editor, vec![pointer_button(position, true)]);
        run_editor(context, editor, vec![pointer_button(position, false)]);
    }

    #[test]
    fn the_attach_tool_grows_a_complex_fragment_from_a_clicked_atom() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(7), "attach"));
        editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        editor.fragment_smiles = "c1ccncc1".to_owned();
        editor.tool = EditorTool::AttachFragment;
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 7);
        assert_eq!(editor.document.molecule.bond_count(), 7);
    }

    #[test]
    fn the_attach_tool_places_a_fragment_on_empty_canvas() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(9), "place"));
        editor.fragment_smiles = "c1ccccc1".to_owned();
        editor.tool = EditorTool::AttachFragment;
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 6);
        assert_eq!(editor.document.molecule.bond_count(), 6);
    }

    #[test]
    fn the_charge_tool_repeats_on_click() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(6), "charge"));
        let atom = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("N").expect("N"), [0.0, 0.0, 0.0]);
        editor.tool = EditorTool::Charge { delta: 1 };
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom(atom).expect("atom").charge, 2);
    }

    fn drag_editor(context: &egui::Context, editor: &mut Chem2dEditor, from: Pos2, to: Pos2) {
        run_editor(context, editor, vec![Event::PointerMoved(from)]);
        run_editor(context, editor, vec![pointer_button(from, true)]);
        run_editor(context, editor, vec![Event::PointerMoved(from + (to - from) * 0.5)]);
        run_editor(context, editor, vec![Event::PointerMoved(to)]);
        run_editor(context, editor, vec![pointer_button(to, false)]);
    }

    #[test]
    fn the_selection_box_moves_the_whole_selected_part() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(10), "box move"));
        let a = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        let b = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [1.5, 0.0, 0.0]);
        editor.selection.select_atom(a, SelectionMode::Add);
        editor.selection.select_atom(b, SelectionMode::Add);
        drag_editor(&context, &mut editor, pos2(430.0, 300.0), pos2(470.0, 300.0));
        assert!((editor.document.molecule.atom(a).expect("a").position[0] - 1.0).abs() < 1.0e-9);
        assert!((editor.document.molecule.atom(b).expect("b").position[0] - 2.5).abs() < 1.0e-9);
        assert!(editor.undo());
        assert_eq!(editor.document.molecule.atom(a).expect("a").position[0], 0.0);
    }

    #[test]
    fn the_rotation_handle_rotates_the_selected_part() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(11), "box rotate"));
        let a = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        let b = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [1.5, 0.0, 0.0]);
        editor.selection.select_atom(a, SelectionMode::Add);
        editor.selection.select_atom(b, SelectionMode::Add);
        // The box is 76x76 screen points; its top-centre rotation handle is at (430, 268).
        drag_editor(&context, &mut editor, pos2(430.0, 268.0), pos2(460.0, 300.0));
        let position = editor.document.molecule.atom(a).expect("a").position;
        assert!(
            (position[0] - 0.75).abs() < 0.2 && (position[1] - 0.75).abs() < 0.2,
            "{position:?}"
        );
        assert!(editor.undo());
        assert_eq!(editor.document.molecule.atom(a).expect("a").position[0], 0.0);
    }

    #[test]
    fn a_click_draws_a_bond_and_clicking_its_end_grows_the_chain() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(4), "sprout"));
        editor.tool = EditorTool::AddBond;
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 2);
        assert_eq!(editor.document.molecule.bond_count(), 1);
        // The first click is world (0, 0); at 40 points/Angstrom the new atom sits at
        // screen x 460 and the next click sprouts from it.
        click_editor(&context, &mut editor, pos2(460.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 3);
        assert_eq!(editor.document.molecule.bond_count(), 2);
    }

    #[test]
    fn clicking_a_single_bond_with_the_single_tool_makes_it_double() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(5), "bond order"));
        editor.tool = EditorTool::AddBond;
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        let midpoint = pos2(430.0, 300.0);
        click_editor(&context, &mut editor, midpoint);
        assert_eq!(editor.document.molecule.bonds[0].order, BondOrder::Double);
        click_editor(&context, &mut editor, midpoint);
        assert_eq!(editor.document.molecule.bonds[0].order, BondOrder::Single);
    }

    #[test]
    fn dragging_with_the_bond_tool_creates_a_bond_and_its_endpoint() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(1), "drag"));
        editor.tool = EditorTool::AddBond;
        let start = pos2(200.0, 200.0);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(start)]);
        run_editor(&context, &mut editor, vec![pointer_button(start, true)]);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(pos2(230.0, 200.0))]);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(pos2(260.0, 200.0))]);
        run_editor(&context, &mut editor, vec![pointer_button(pos2(260.0, 200.0), false)]);
        assert_eq!(editor.document.molecule.atom_count(), 2);
        assert_eq!(editor.document.molecule.bond_count(), 1);
        assert!(editor.undo());
        assert_eq!(editor.document.molecule.atom_count(), 0);
    }

    #[test]
    fn typing_changes_the_selected_atom_and_plus_sets_its_charge() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(2), "type"));
        let atom = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        editor.selection = ChemSelection::new();
        editor.selection.select_atom(atom, SelectionMode::Replace);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(pos2(400.0, 300.0))]);
        run_editor(&context, &mut editor, vec![Event::Text("O".to_owned())]);
        assert_eq!(
            editor.document.molecule.atom(atom).expect("atom").element,
            Element::from_symbol("O").expect("O")
        );
        run_editor(&context, &mut editor, vec![Event::Text("+".to_owned())]);
        assert_eq!(editor.document.molecule.atom(atom).expect("atom").charge, 1);
        run_editor(&context, &mut editor, vec![Event::Text("C".to_owned())]);
        run_editor(&context, &mut editor, vec![Event::Text("l".to_owned())]);
        assert_eq!(
            editor.document.molecule.atom(atom).expect("atom").element,
            Element::from_symbol("Cl").expect("Cl")
        );
    }

    #[test]
    fn pasted_smiles_is_trimmed_and_inserted() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(3), "paste"));
        run_editor(&context, &mut editor, vec![Event::PointerMoved(pos2(400.0, 300.0))]);
        run_editor(&context, &mut editor, vec![Event::Paste("  CCO\n".to_owned())]);
        assert_eq!(editor.document.molecule.atom_count(), 3);
        assert_eq!(editor.document.molecule.bond_count(), 2);
        assert!(editor.undo());
        assert_eq!(editor.document.molecule.atom_count(), 0);
    }

    #[test]
    fn a_click_sprouts_a_bond_at_the_next_chain_angle() {
        let mut molecule = crate::document::Molecule2D::new();
        let a = molecule.add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        let b = molecule.add_atom(Element::from_symbol("C").expect("C"), [1.5, 0.0, 0.0]);
        molecule.add_bond(a, b, BondOrder::Single).expect("bond");
        let endpoint = sprout_endpoint(&molecule, b).expect("endpoint");
        let angle = (endpoint[1] - 0.0).atan2(endpoint[0] - 1.5).to_degrees();
        assert!((angle - 60.0).abs() < 1.0e-9, "{angle}");
        let next = sprout_endpoint(&molecule, a).expect("endpoint");
        let angle = next[1].atan2(next[0]).to_degrees();
        assert!((angle - 120.0).abs() < 1.0e-9, "{angle}");
    }

    #[test]
    fn pasting_smiles_over_an_atom_attaches_it_instead_of_inserting_a_copy() {
        let context = egui::Context::default();
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(8), "paste attach"));
        let anchor = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.0, 0.0, 0.0]);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(pos2(400.0, 300.0))]);
        run_editor(&context, &mut editor, vec![Event::Paste("c1ccncc1".to_owned())]);
        assert_eq!(editor.document.molecule.atom_count(), 7);
        assert_eq!(editor.document.molecule.neighbors(anchor).len(), 1);
    }

    #[test]
    fn drawing_snaps_the_endpoint_to_a_thirty_degree_step() {
        let start = [0.0, 0.0];
        let endpoint = snapped_endpoint(start, [1.49, 0.1]);
        assert!((endpoint[0] - DRAW_BOND_LENGTH).abs() < 1.0e-9);
        assert!(endpoint[1].abs() < 1.0e-9);
        let diagonal = snapped_endpoint(start, [1.0, 1.1]);
        let angle = diagonal[1].atan2(diagonal[0]).to_degrees();
        assert!(((angle / 30.0).round() * 30.0 - angle).abs() < 1.0e-9);
    }

    /// Ethane drawn along the x axis: world (0, 0) is screen (400, 300) and world (1.5, 0)
    /// is screen (460, 300).
    fn ethane(id: u64) -> (Chem2dEditor, AtomId, AtomId) {
        let mut editor = Chem2dEditor::new(ChemDocument::new(DocumentId::new(id), "tools"));
        let carbon = Element::from_symbol("C").expect("C");
        let a = editor.document.molecule.add_atom(carbon, [0.0, 0.0, 0.0]);
        let b = editor.document.molecule.add_atom(carbon, [1.5, 0.0, 0.0]);
        editor
            .document
            .molecule
            .add_bond(a, b, BondOrder::Single)
            .expect("bond");
        (editor, a, b)
    }

    /// No two atoms of the molecule sit on top of each other.
    fn assert_no_stacked_atoms(editor: &Chem2dEditor, what: &str) {
        let atoms = &editor.document.molecule.atoms;
        for (index, first) in atoms.iter().enumerate() {
            for second in &atoms[index + 1..] {
                let distance = (first.position[0] - second.position[0]).hypot(first.position[1] - second.position[1]);
                assert!(
                    distance > 0.6,
                    "{what}: atoms {:?} and {:?} are {distance:.3} Å apart",
                    first.id,
                    second.id
                );
            }
        }
    }

    /// How many separate connected pieces the drawing has.
    fn fragment_count(editor: &Chem2dEditor) -> usize {
        let molecule = &editor.document.molecule;
        let mut seen = std::collections::BTreeSet::new();
        let mut count = 0;
        for atom in &molecule.atoms {
            if !seen.insert(atom.id) {
                continue;
            }
            count += 1;
            let mut stack = vec![atom.id];
            while let Some(current) = stack.pop() {
                for neighbor in molecule.neighbors(current) {
                    if seen.insert(neighbor) {
                        stack.push(neighbor);
                    }
                }
            }
        }
        count
    }

    /// Every bond is close to the drawing bond length.
    fn assert_bond_lengths(editor: &Chem2dEditor, what: &str) {
        let molecule = &editor.document.molecule;
        for bond in &molecule.bonds {
            let (Some(a), Some(b)) = (molecule.position_2d(bond.a), molecule.position_2d(bond.b)) else {
                panic!("{what}: bond {:?} has a missing atom", bond.id);
            };
            let length = (a[0] - b[0]).hypot(a[1] - b[1]);
            assert!(
                (1.2..=1.8).contains(&length),
                "{what}: bond {:?} is {length:.3} Å long",
                bond.id
            );
        }
    }

    #[test]
    fn the_chain_tool_grows_a_chain_from_a_clicked_atom() {
        let context = egui::Context::default();
        let (mut editor, a, _) = ethane(20);
        editor.tool = EditorTool::AddChain { count: 3 };
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 5);
        assert_eq!(editor.document.molecule.bond_count(), 4);
        assert_eq!(editor.document.molecule.neighbors(a).len(), 2);
        assert_no_stacked_atoms(&editor, "chain on an atom");
        assert_bond_lengths(&editor, "chain on an atom");
        // The new chain is one connected piece: one fragment in the whole molecule.
        assert_eq!(fragment_count(&editor), 1);
        assert!(editor.undo());
        assert_eq!(editor.document.molecule.atom_count(), 2);
        assert!(editor.redo());
        assert_eq!(editor.document.molecule.atom_count(), 5);
    }

    #[test]
    fn the_chain_tool_grows_from_a_terminal_atom_and_again_from_the_same_atom() {
        let context = egui::Context::default();
        let (mut editor, _, b) = ethane(21);
        editor.tool = EditorTool::AddChain { count: 4 };
        click_editor(&context, &mut editor, pos2(460.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 6);
        assert_eq!(editor.document.molecule.neighbors(b).len(), 2);
        click_editor(&context, &mut editor, pos2(460.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 10);
        assert_eq!(editor.document.molecule.neighbors(b).len(), 3);
        assert_no_stacked_atoms(&editor, "two chains on one atom");
        assert_bond_lengths(&editor, "two chains on one atom");
    }

    #[test]
    fn the_chain_tool_starts_a_free_chain_on_empty_canvas() {
        let context = egui::Context::default();
        let (mut editor, a, _) = ethane(22);
        editor.tool = EditorTool::AddChain { count: 4 };
        click_editor(&context, &mut editor, pos2(200.0, 100.0));
        assert_eq!(editor.document.molecule.atom_count(), 6);
        assert_eq!(editor.document.molecule.neighbors(a).len(), 1);
        assert_eq!(fragment_count(&editor), 2);
        assert_no_stacked_atoms(&editor, "free chain");
    }

    #[test]
    fn the_ring_tool_on_an_atom_fuses_by_one_new_bond() {
        let context = egui::Context::default();
        for template in RingTemplate::ALL {
            let (mut editor, a, _) = ethane(23);
            editor.tool = EditorTool::AddRing(template);
            click_editor(&context, &mut editor, pos2(400.0, 300.0));
            let ring = template.atoms().len();
            assert_eq!(editor.document.molecule.atom_count(), 2 + ring, "{template:?}");
            assert_eq!(editor.document.molecule.neighbors(a).len(), 2, "{template:?}");
            assert_eq!(fragment_count(&editor), 1, "{template:?}");
            assert_no_stacked_atoms(&editor, &format!("{template:?} on an atom"));
            assert!(editor.undo());
            assert_eq!(editor.document.molecule.atom_count(), 2, "{template:?}");
        }
    }

    /// Every tool, clicked on an atom that is already drawn, edits that atom or grows from
    /// it and never stacks a new atom on top of it.
    #[test]
    fn every_tool_clicked_on_a_drawn_atom_keeps_the_drawing_clean() {
        let context = egui::Context::default();
        let nitrogen = Element::from_symbol("N").expect("N");
        let tools = [
            EditorTool::Select,
            EditorTool::AddAtom(nitrogen),
            EditorTool::AddBond,
            EditorTool::Charge { delta: 1 },
            EditorTool::Charge { delta: -1 },
            EditorTool::AttachFragment,
            EditorTool::AddRing(RingTemplate::Benzene),
            EditorTool::AddChain { count: 1 },
            EditorTool::AddChain { count: 6 },
        ];
        for tool in tools {
            for target in [pos2(400.0, 300.0), pos2(460.0, 300.0)] {
                let (mut editor, _, _) = ethane(24);
                editor.fragment_smiles = "CCO".to_owned();
                editor.tool = tool;
                click_editor(&context, &mut editor, target);
                let what = format!("{tool:?} at {target:?}");
                assert_no_stacked_atoms(&editor, &what);
                assert_bond_lengths(&editor, &what);
                assert_eq!(fragment_count(&editor), 1, "{what}");
                while editor.undo() {}
                assert_eq!(editor.document.molecule.atom_count(), 2, "{what}");
                assert_eq!(editor.document.molecule.bond_count(), 1, "{what}");
            }
        }
    }

    #[test]
    fn the_atom_tool_changes_a_drawn_atom_instead_of_adding_one() {
        let context = egui::Context::default();
        let (mut editor, a, _) = ethane(25);
        editor.tool = EditorTool::AddAtom(Element::from_symbol("O").expect("O"));
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 2);
        assert_eq!(
            editor.document.molecule.atom(a).expect("a").element,
            Element::from_symbol("O").expect("O")
        );
    }

    #[test]
    fn the_erase_tool_removes_an_atom_or_a_bond() {
        let context = egui::Context::default();
        let (mut editor, _, _) = ethane(26);
        editor.tool = EditorTool::Erase;
        click_editor(&context, &mut editor, pos2(430.0, 300.0));
        assert_eq!(editor.document.molecule.bond_count(), 0);
        assert_eq!(editor.document.molecule.atom_count(), 2);
        click_editor(&context, &mut editor, pos2(400.0, 300.0));
        assert_eq!(editor.document.molecule.atom_count(), 1);
        assert!(editor.undo());
        assert!(editor.undo());
        assert_eq!(editor.document.molecule.bond_count(), 1);
    }

    #[test]
    fn dragging_from_a_drawn_atom_to_another_connects_them() {
        let context = egui::Context::default();
        let (mut editor, a, _) = ethane(27);
        let c = editor
            .document
            .molecule
            .add_atom(Element::from_symbol("C").expect("C"), [0.75, 1.3, 0.0]);
        editor.tool = EditorTool::AddBond;
        let target = editor_screen(&context, &mut editor, [0.75, 1.3]);
        drag_editor(&context, &mut editor, pos2(400.0, 300.0), target);
        assert_eq!(editor.document.molecule.atom_count(), 3);
        assert!(editor.document.molecule.neighbors(a).contains(&c));
    }

    #[test]
    fn a_quick_drag_on_a_drawn_atom_moves_it_even_when_the_pointer_leaves_it_at_once() {
        let context = egui::Context::default();
        let (mut editor, a, _) = ethane(28);
        editor.tool = EditorTool::Select;
        let from = pos2(400.0, 300.0);
        let to = pos2(400.0, 220.0);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(from)]);
        run_editor(&context, &mut editor, vec![pointer_button(from, true)]);
        // The first motion the drag sees is already two Angstrom away from the atom.
        run_editor(&context, &mut editor, vec![Event::PointerMoved(to)]);
        run_editor(&context, &mut editor, vec![pointer_button(to, false)]);
        let position = editor.document.molecule.atom(a).expect("a").position;
        assert!((position[1].abs() - 2.0).abs() < 1.0e-6, "{position:?}");
        assert_eq!(editor.document.molecule.atom_count(), 2);
    }

    #[test]
    fn a_quick_bond_drag_from_a_drawn_atom_starts_at_that_atom() {
        let context = egui::Context::default();
        let (mut editor, a, _) = ethane(29);
        editor.tool = EditorTool::AddBond;
        let from = pos2(400.0, 300.0);
        let to = pos2(400.0, 220.0);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(from)]);
        run_editor(&context, &mut editor, vec![pointer_button(from, true)]);
        run_editor(&context, &mut editor, vec![Event::PointerMoved(to)]);
        run_editor(&context, &mut editor, vec![pointer_button(to, false)]);
        assert_eq!(editor.document.molecule.atom_count(), 3);
        assert_eq!(editor.document.molecule.neighbors(a).len(), 2);
        assert_no_stacked_atoms(&editor, "quick bond drag");
        assert_bond_lengths(&editor, "quick bond drag");
    }

    /// Where a world point lands on screen in the test viewport.
    fn editor_screen(context: &egui::Context, editor: &mut Chem2dEditor, world: [f64; 2]) -> Pos2 {
        let response = run_editor(context, editor, Vec::new());
        editor.camera.world_to_screen(world, response.response.rect)
    }
}
