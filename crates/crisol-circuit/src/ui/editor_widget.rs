//! Main [`CircuitEditorUi`] widget implementation combining canvas, interactions, toolbar, popovers, and sidebar.

use egui::{Key, PointerButton, Rect};

use super::canvas::{CanvasOutput, ElementDragPreview, drop_target_at_pointer, hit_test_element, paint_circuit_canvas};
use super::grid_view::show_circuit_grid;
use super::palette::UiPalette;
use super::plugins::{CircuitEditorUi, ContextMenuState, ElementPickerState};
use super::popovers::{show_popovers, show_zoom_pill};
use super::sidebar::show_sidebar;
use super::toolbar::show_toolbar;
use crate::render::{ViewportController, zoom_level_label};

impl CircuitEditorUi {
    /// Render the circuit editor into `ui` and handle all interactions for the active preset.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let palette = UiPalette::for_mode(self.config.theme_mode);
        ui.scope(|ui| {
            palette.apply(ui, self.config.theme_mode);
            self.show_themed(ui, &palette);
        });
    }

    fn show_themed(&mut self, ui: &mut egui::Ui, palette: &UiPalette) {
        let widget = ui.available_rect_before_wrap();
        if let Some(pressed) = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()) {
            self.in_use = widget.contains(pressed);
        }

        if self.config.plugins.toolbar {
            show_toolbar(ui, self, palette);
        }

        if self.config.plugins.grid_view && self.grid_view_open {
            if let Some(dsl) =
                show_circuit_grid(ui, &mut self.grid_state, self.config.theme_mode, self.config.color_mode)
            {
                self.editor.set_value(&dsl);
                self.sync_dsl_draft();
                self.grid_view_open = false;
                self.fit_to_view();
            }
            return;
        }

        let avail = ui.available_rect_before_wrap();
        let show_sidebar_panel = self.config.plugins.has_sidebar() && self.sidebar_open && !self.grid_view_open;
        let sidebar_w = if show_sidebar_panel {
            (avail.width() * 0.30).clamp(240.0, 340.0)
        } else {
            0.0
        };

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            let canvas_w = (avail.width() - sidebar_w).max(120.0);
            let canvas_h = avail.height().max(120.0);

            ui.allocate_ui(egui::vec2(canvas_w, canvas_h), |ui| {
                self.last_canvas_size = egui::vec2(canvas_w, canvas_h);
                if !self.initial_fit_done {
                    self.fit_to_view();
                    self.initial_fit_done = true;
                }

                let mut options = self.canvas_options();
                if let Some(source_id) = &self.drag_element
                    && let Some(pointer_pos) = ui.input(|i| i.pointer.hover_pos())
                    && let Some(elem) = self
                        .editor
                        .ast()
                        .elements()
                        .into_iter()
                        .find(|e| &e.name() == source_id)
                {
                    let canvas = Rect::from_min_size(ui.next_widget_position(), egui::vec2(canvas_w, canvas_h));
                    let drop_target = drop_target_at_pointer(&self.editor, canvas, source_id, pointer_pos);
                    options.drag_preview = Some(ElementDragPreview {
                        source_id: source_id.clone(),
                        source_kind: elem.kind,
                        pointer_pos,
                        drop_target,
                    });
                }
                let output = paint_circuit_canvas(ui, &self.editor, &options);
                self.hovered_element_id = output.hovered_element.clone();
                self.handle_canvas_interactions(ui, &output);
                show_zoom_pill(
                    ui,
                    output.canvas_rect,
                    &zoom_level_label(self.editor.viewport().zoom),
                    palette,
                );
                show_popovers(ui, self, output.canvas_rect, palette);
            });

            if show_sidebar_panel {
                // The row is horizontal; without its own layout the panel would be one too.
                let column = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(egui::vec2(sidebar_w, canvas_h), column, |ui| {
                    show_sidebar(ui, self, palette);
                });
            }
        });
    }

    fn handle_canvas_interactions(&mut self, ui: &mut egui::Ui, output: &CanvasOutput) {
        let rect = output.canvas_rect;

        if self.config.plugins.selection {
            if let Some(clicked) = &output.clicked_element {
                self.editor.select(clicked);
                self.active_param_element = Some(clicked.clone());
                self.context_menu = None;
                self.element_picker = None;
            } else if let Some(conn) = &output.clicked_connection {
                if self.config.plugins.element_picker {
                    self.element_picker = Some(ElementPickerState {
                        anchor: conn.midpoint,
                        target_id: conn.insert_target_id.clone(),
                        branch_members: conn.branch_members.clone(),
                        mode: conn.insert_mode,
                    });
                    self.context_menu = None;
                }
            } else if output.response.clicked() {
                self.editor.deselect();
                self.active_param_element = None;
                self.close_popups();
            }

            if let Some(dbl) = &output.double_clicked_element {
                if self.config.plugins.param_editor
                    && let Some(pos) = output.response.interact_pointer_pos()
                {
                    self.editor.select(dbl);
                    self.open_param_editor(dbl, pos);
                }
            } else if output.response.double_clicked() && self.config.plugins.pan_zoom {
                self.fit_to_view();
            }
        }

        if self.config.plugins.context_menu && output.response.secondary_clicked() {
            let anchor = output.response.interact_pointer_pos().unwrap_or_else(|| rect.center());
            if let Some(target) = &output.secondary_clicked_element {
                self.editor.select(target);
            }
            self.element_picker = None;
            self.param_editor = None;
            self.context_menu = Some(ContextMenuState {
                anchor,
                target_id: output.secondary_clicked_element.clone(),
            });
        }

        if self.config.plugins.pan_zoom {
            self.handle_pan_zoom(ui, output, rect);
        }

        if self.config.plugins.keyboard && self.in_use {
            self.handle_keyboard(ui);
        }
    }

    fn handle_pan_zoom(&mut self, ui: &mut egui::Ui, output: &CanvasOutput, rect: Rect) {
        if ui.input(|i| i.pointer.button_pressed(PointerButton::Primary))
            && let Some(pos) = ui.input(|i| i.pointer.press_origin().or_else(|| i.pointer.interact_pos()))
            && rect.contains(pos)
        {
            self.pending_drag_element = hit_test_element(&self.editor, rect, pos);
        }

        if output.response.drag_started_by(PointerButton::Primary)
            && let Some(hit) = self.pending_drag_element.take()
        {
            self.drag_element = Some(hit.clone());
            self.editor.select(&hit);
            self.close_popups();
        }

        if ui.input(|i| i.pointer.button_released(PointerButton::Primary)) {
            self.pending_drag_element = None;
        }

        if let Some(source_id) = self.drag_element.clone() {
            if output.response.drag_stopped() {
                self.drag_element = None;
                if let Some(pos) = output
                    .response
                    .interact_pointer_pos()
                    .or_else(|| ui.input(|i| i.pointer.hover_pos()))
                    && let Some((target_id, rel)) = drop_target_at_pointer(&self.editor, rect, &source_id, pos)
                {
                    self.editor.move_element_relative(&source_id, &target_id, rel);
                    self.sync_dsl_draft();
                }
            }
        } else {
            let dragging =
                output.response.dragged_by(PointerButton::Primary) || output.response.dragged_by(PointerButton::Middle);
            if dragging {
                let delta = output.response.drag_delta();
                if delta != egui::Vec2::ZERO {
                    let vp = self.editor.viewport();
                    let zoom = vp.zoom.max(0.01);
                    let mut vc = ViewportController::new(vp);
                    vc.pan(f64::from(delta.x) / zoom, f64::from(delta.y) / zoom);
                    self.editor.set_viewport(vc.state());
                }
            }
        }

        // Prevent canvas zoom when scrolling over any open selector/popover or outside the canvas.
        if !output.response.hovered() || self.has_open_popover() {
            return;
        }
        let hover_pos = ui.input(|i| i.pointer.hover_pos());
        if hover_pos.is_some_and(|p| rect.contains(p)) {
            let anchor = hover_pos.unwrap_or_else(|| rect.center());
            let cx = f64::from(anchor.x - rect.min.x);
            let cy = f64::from(anchor.y - rect.min.y);
            let wheel_events: Vec<(egui::MouseWheelUnit, f32)> = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { unit, delta, .. } if delta.y.abs() > f32::EPSILON => {
                            Some((*unit, delta.y))
                        }
                        _ => None,
                    })
                    .collect()
            });
            // The wheel and the pinch are used up here: a scroll area around the editor must
            // not move too.
            let pinch = ui.input(|i| i.events.iter().filter_map(pinch_factor).product::<f64>());
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
            if (pinch - 1.0).abs() > f64::EPSILON {
                let mut vc = ViewportController::new(self.editor.viewport());
                vc.zoom(pinch, cx, cy);
                self.editor.set_viewport(vc.state());
            }
            for (unit, dy) in wheel_events {
                let factor = match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        1.08_f64.powf(f64::from(dy).clamp(-3.0, 3.0))
                    }
                    egui::MouseWheelUnit::Point => (1.0 + f64::from(dy) * 0.0025).clamp(0.85, 1.15),
                };
                let mut vc = ViewportController::new(self.editor.viewport());
                vc.zoom(factor, cx, cy);
                self.editor.set_viewport(vc.state());
            }
        }
    }

    fn handle_keyboard(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let input = ui.input(|i| i.clone());
        let cmd = input.modifiers.command || input.modifiers.ctrl;

        if input.key_pressed(Key::Escape) {
            if self.element_picker.is_some() || self.context_menu.is_some() || self.param_editor.is_some() {
                self.close_popups();
            } else {
                self.editor.deselect();
            }
            return;
        }

        if cmd && input.key_pressed(Key::Z) {
            if input.modifiers.shift {
                self.editor.redo();
            } else {
                self.editor.undo();
            }
            self.sync_dsl_draft();
            return;
        }
        if cmd && input.key_pressed(Key::Y) {
            self.editor.redo();
            self.sync_dsl_draft();
            return;
        }

        if (input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace))
            && let Some(selected) = self.editor.selected_id().map(str::to_owned)
        {
            self.editor.delete_element(&selected);
            self.sync_dsl_draft();
            return;
        }

        if self.config.plugins.pan_zoom {
            if input.key_pressed(Key::Plus) || input.key_pressed(Key::Equals) {
                self.zoom_by(1.08);
            } else if input.key_pressed(Key::Minus) {
                self.zoom_by(0.92);
            } else if input.key_pressed(Key::Num0) {
                self.reset_zoom();
            } else if input.key_pressed(Key::F) {
                self.fit_to_view();
            }
        }

        if let Some(selected) = self.editor.selected_id().map(str::to_owned) {
            if input.key_pressed(Key::ArrowLeft) {
                self.editor.move_left(&selected);
                self.sync_dsl_draft();
            } else if input.key_pressed(Key::ArrowRight) {
                self.editor.move_right(&selected);
                self.sync_dsl_draft();
            }
        }
    }
}

/// The zoom of a trackpad or touch pinch.
fn pinch_factor(event: &egui::Event) -> Option<f64> {
    match event {
        egui::Event::Zoom(factor) => Some(f64::from(*factor)),
        _ => None,
    }
}
