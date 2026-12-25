//! In-canvas popovers: floating selection panel with inline params, 4-column element picker, and context menu.

use egui::{
    Align2, Area, Color32, CornerRadius, CursorIcon, FontId, Key, Order, Pos2, Rect, RichText, Role, Sense, Stroke,
    StrokeKind, Vec2, WidgetInfo, pos2, vec2,
};

use super::canvas::world_to_screen;
use super::palette::UiPalette;
use super::plugins::{CircuitEditorUi, ContextMenuState, ElementPickerState, PickerTargetMode};
use super::symbols::{paint_element_icon, paint_parallel_icon, paint_series_icon};
use crate::domain::ElementKind;
use crate::editor::RelativePosition;
use crate::layout::build_layout;
use crate::parser::invalid_parameter_reason;
use crate::units::{combine_value_and_prefix, param_unit_spec};

mod panels;
use panels::*;

/// Draw all active floating popovers (`Lite` and `Extended` presets).
pub fn show_popovers(ui: &mut egui::Ui, app: &mut CircuitEditorUi, canvas_rect: Rect, palette: &UiPalette) {
    if app.config.plugins.floating_toolbar
        && app.element_picker.is_none()
        && app.context_menu.is_none()
        && app.param_editor.is_none()
    {
        show_floating_toolbar(ui, app, canvas_rect, palette);
    }

    if app.config.plugins.element_picker
        && let Some(picker) = app.element_picker.clone()
    {
        show_element_picker(ui, app, &picker, canvas_rect, palette);
    }

    if app.config.plugins.context_menu
        && let Some(menu) = app.context_menu.clone()
    {
        show_context_menu(ui, app, &menu, canvas_rect, palette);
    }

    if app.config.plugins.param_editor && app.param_editor.is_some() {
        show_param_editor(ui, app, canvas_rect, palette);
    }
}

fn clamp_anchor(anchor: Pos2, size: Vec2, bounds: Rect) -> Pos2 {
    let x = anchor.x.clamp(
        bounds.min.x + 6.0,
        (bounds.max.x - size.x - 6.0).max(bounds.min.x + 6.0),
    );
    let y = anchor.y.clamp(
        bounds.min.y + 6.0,
        (bounds.max.y - size.y - 6.0).max(bounds.min.y + 6.0),
    );
    pos2(x, y)
}

fn popover_frame(palette: &UiPalette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
}

fn icon_action_button(
    ui: &mut egui::Ui,
    label: &str,
    paint_icon: impl FnOnce(&egui::Painter, Rect, Color32),
    palette: &UiPalette,
    tooltip: &str,
    width: f32,
) -> egui::Response {
    let size = vec2(width, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tooltip);

    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() { palette.hover } else { palette.surface };
        let border = if resp.hovered() { palette.accent } else { palette.border };
        let fg = if resp.hovered() {
            palette.accent
        } else {
            palette.text_muted
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(3), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let icon_rect = Rect::from_min_size(pos2(rect.min.x + 5.0, rect.center().y - 5.0), vec2(14.0, 10.0));
        paint_icon(painter, icon_rect, fg);
        painter.text(
            pos2(icon_rect.max.x + 4.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(10.5),
            fg,
        );
    }

    resp
}

fn show_floating_toolbar(ui: &mut egui::Ui, app: &mut CircuitEditorUi, canvas_rect: Rect, palette: &UiPalette) {
    let Some(selected_id) = app.editor.selected_id().map(str::to_owned) else {
        return;
    };
    app.sync_inline_params();

    let graph = build_layout(app.editor.ast());
    let Some(node) = graph
        .nodes()
        .iter()
        .find(|n| n.element_name().as_deref() == Some(selected_id.as_str()))
    else {
        return;
    };
    let elem_opt = app
        .editor
        .ast()
        .elements()
        .into_iter()
        .find(|e| e.name() == selected_id)
        .cloned();
    let Some(elem) = elem_opt else {
        return;
    };

    let ctx = app.editor.context(&selected_id);
    let viewport = app.editor.viewport();
    let zoom = viewport.zoom as f32;
    let top_left = world_to_screen(canvas_rect, viewport, node.visual_x, node.visual_y);
    let anchor_check = world_to_screen(canvas_rect, viewport, node.visual_x + node.width * 0.5, node.visual_y);
    if !canvas_rect.contains(anchor_check) {
        return;
    }

    let param_defs = elem.kind.def().params;
    let has_params = app.config.plugins.param_editor && !param_defs.is_empty();
    let panel_h = if has_params {
        36.0 + (param_defs.len() as f32) * 24.0
    } else {
        32.0
    };
    let pos = clamp_anchor(
        pos2(top_left.x - 2.0, top_left.y - 34.0 - 4.0 * zoom),
        vec2(310.0, panel_h),
        canvas_rect,
    );

    let mut commit_params = false;
    // A value is applied as it is typed; leaving the field ends the undo step.
    let (mut left_field, mut unit_changed) = (false, false);
    let mut open_picker: Option<(Pos2, PickerTargetMode)> = None;
    let mut move_dir: Option<i8> = None;
    let mut do_delete = false;

    Area::new(ui.scope_id().with("ce_floating_toolbar"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            popover_frame(palette).show(ui, |ui| {
                palette.apply(ui, app.config.theme_mode);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let id_btn = ui
                        .button(RichText::new(&selected_id).monospace().strong().color(palette.accent))
                        .on_hover_text("Change element type");
                    if id_btn.clicked() {
                        open_picker = Some((id_btn.rect.left_bottom() + vec2(0.0, 4.0), PickerTargetMode::Replace));
                    }

                    let before_resp =
                        icon_action_button(ui, "Before", paint_series_icon, palette, "Add before (series)", 62.0);
                    if before_resp.clicked() {
                        open_picker = Some((
                            before_resp.rect.left_bottom() + vec2(0.0, 4.0),
                            PickerTargetMode::Before,
                        ));
                    }

                    let after_resp =
                        icon_action_button(ui, "After", paint_series_icon, palette, "Add after (series)", 56.0);
                    if after_resp.clicked() {
                        open_picker = Some((after_resp.rect.left_bottom() + vec2(0.0, 4.0), PickerTargetMode::After));
                    }

                    let par_resp =
                        icon_action_button(ui, "Parallel", paint_parallel_icon, palette, "Add in parallel", 66.0);
                    if par_resp.clicked() {
                        open_picker = Some((par_resp.rect.left_bottom() + vec2(0.0, 4.0), PickerTargetMode::Parallel));
                    }

                    ui.separator();
                    if ui
                        .add_enabled(ctx.can_move_left, egui::Button::new("<").small())
                        .on_hover_text("Move left")
                        .clicked()
                    {
                        move_dir = Some(-1);
                    }
                    if ui
                        .add_enabled(ctx.can_move_right, egui::Button::new(">").small())
                        .on_hover_text("Move right")
                        .clicked()
                    {
                        move_dir = Some(1);
                    }

                    ui.separator();
                    if ui
                        .small_button(RichText::new("Del").color(palette.error))
                        .on_hover_text("Delete element")
                        .clicked()
                    {
                        do_delete = true;
                    }
                });

                if has_params {
                    ui.add_space(4.0);
                    ui.separator();
                    let strict = app.editor.strict();
                    let existing_vals = elem.params.clone().unwrap_or_else(|| vec![0.0; param_defs.len()]);
                    for (idx, param_def) in param_defs.iter().enumerate() {
                        let Some(draft) = app.inline_params_drafts.get_mut(idx) else {
                            continue;
                        };
                        let spec = param_unit_spec(elem.kind, idx);
                        let prefix = app
                            .inline_params_prefixes
                            .get(idx)
                            .copied()
                            .unwrap_or(crate::units::SiPrefix::Base);

                        let mut trial = existing_vals.clone();
                        let parsed_scaled = draft.trim().parse::<f64>();
                        if let Ok(v) = parsed_scaled
                            && let Some(slot) = trial.get_mut(idx)
                        {
                            *slot = combine_value_and_prefix(v, prefix);
                        }
                        let is_invalid = parsed_scaled.map_or(true, |v| !v.is_finite())
                            || (strict && invalid_parameter_reason(elem.kind, &trial).is_some());

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let lbl = ui.label(
                                RichText::new(param_def.short)
                                    .small()
                                    .monospace()
                                    .color(palette.text_muted),
                            );
                            let lbl_id = lbl.id;
                            lbl.on_hover_text(param_def.title);

                            let mut edit = egui::TextEdit::singleline(draft)
                                .hint_text(param_def.short)
                                .desired_width(68.0)
                                .font(egui::TextStyle::Monospace)
                                .align(egui::Align2::RIGHT_CENTER);
                            if is_invalid {
                                edit = edit.text_color(palette.error);
                            }
                            let resp = ui.add(edit).labelled_by(lbl_id);
                            if resp.has_focus() {
                                app.active_param_element = Some(selected_id.clone());
                            }
                            if resp.lost_focus() || resp.changed() {
                                commit_params = true;
                            }
                            left_field |= resp.lost_focus();

                            if spec.prefixes.len() > 1 || !spec.base_unit.is_empty() {
                                if spec.prefixes.len() > 1 {
                                    let current_unit = prefix.label(spec.base_unit);
                                    let unit_label = format!("{selected_id} {} unit", param_def.short);
                                    let cb_resp = egui::ComboBox::from_id_salt(("ce_inline_unit", &selected_id, idx))
                                        .width(46.0)
                                        .selected_text(RichText::new(current_unit).small().monospace())
                                        .show_ui(ui, |ui| {
                                            for &p in spec.prefixes {
                                                let u_label = p.label(spec.base_unit);
                                                if ui
                                                    .selectable_label(p == prefix, RichText::new(&u_label).monospace())
                                                    .clicked()
                                                {
                                                    if let Some(slot) = app.inline_params_prefixes.get_mut(idx) {
                                                        *slot = p;
                                                    }
                                                    commit_params = true;
                                                    unit_changed = true;
                                                }
                                            }
                                        })
                                        .response;
                                    cb_resp
                                        .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, unit_label.clone()));
                                } else {
                                    ui.label(
                                        RichText::new(spec.base_unit)
                                            .small()
                                            .monospace()
                                            .color(palette.text_muted),
                                    );
                                }
                            }
                        });
                    }
                }
            });
        });

    if let Some((anchor, mode)) = open_picker {
        app.element_picker = Some(ElementPickerState {
            anchor,
            target_id: Some(selected_id),
            branch_members: Vec::new(),
            mode,
        });
        return;
    }

    if let Some(dir) = move_dir {
        if dir < 0 {
            app.editor.move_left(&selected_id);
        } else {
            app.editor.move_right(&selected_id);
        }
        app.sync_dsl_draft();
        return;
    }

    if do_delete {
        app.editor.delete_element(&selected_id);
        app.sync_dsl_draft();
        return;
    }

    if commit_params {
        let mut parsed = Vec::with_capacity(app.inline_params_drafts.len());
        let mut all_valid = true;
        for (idx, draft) in app.inline_params_drafts.iter().enumerate() {
            let prefix = app
                .inline_params_prefixes
                .get(idx)
                .copied()
                .unwrap_or(crate::units::SiPrefix::Base);
            if let Ok(v) = draft.trim().parse::<f64>()
                && v.is_finite()
            {
                parsed.push(combine_value_and_prefix(v, prefix));
            } else {
                all_valid = false;
                break;
            }
        }
        if all_valid && parsed.len() == param_defs.len() {
            let changed = elem.params.as_deref() != Some(parsed.as_slice());
            if changed {
                app.editor
                    .edit_params(&selected_id, &parsed, app.typing_param && !unit_changed);
                app.inline_params_seen = Some(parsed);
                app.typing_param = true;
                app.dsl_draft = app.editor.value();
            }
        }
    }
    if left_field || unit_changed {
        app.typing_param = false;
    }
}

/// Draw the bottom-left zoom pill on the canvas.
pub fn show_zoom_pill(ui: &mut egui::Ui, canvas_rect: Rect, label: &str, palette: &UiPalette) {
    let pos = pos2(canvas_rect.min.x + 8.0, canvas_rect.max.y - 26.0);
    Area::new(ui.scope_id().with("ce_zoom_pill"))
        .order(Order::Middle)
        .fixed_pos(pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(label).small().monospace().color(palette.text_muted));
                });
        });
}
