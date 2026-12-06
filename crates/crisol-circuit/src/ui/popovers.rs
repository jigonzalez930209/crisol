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
    let mut open_picker: Option<(Pos2, PickerTargetMode)> = None;
    let mut move_dir: Option<i8> = None;
    let mut do_delete = false;

    Area::new(ui.scope_id().with("ce_floating_toolbar"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            popover_frame(palette).show(ui, |ui| {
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
                app.editor.update_params(&selected_id, &parsed);
                app.dsl_draft = app.editor.value();
            }
        }
    }
}

fn show_element_picker(
    ui: &mut egui::Ui,
    app: &mut CircuitEditorUi,
    picker: &ElementPickerState,
    canvas_rect: Rect,
    palette: &UiPalette,
) {
    let pos = clamp_anchor(picker.anchor, vec2(260.0, 175.0), canvas_rect);
    let mut chosen: Option<ElementKind> = None;
    let mut close = false;

    Area::new(ui.scope_id().with("ce_element_picker"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            popover_frame(palette).show(ui, |ui| {
                ui.set_width(248.0);
                ui.horizontal(|ui| {
                    let title = match picker.mode {
                        PickerTargetMode::Replace => "Change element type",
                        _ => "Select element",
                    };
                    ui.label(RichText::new(title).small().strong().color(palette.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(4.0);

                // 4-column grid matching velo-circuit's `.ce-ep-grid` (no scroll).
                for row in ElementKind::ALL.chunks(4) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for &kind in row {
                            let color = palette.symbol_color(kind, app.config.theme_mode, app.config.color_mode);
                            let tint = palette.element_tint_bg(kind, app.config.theme_mode);
                            let (rect, resp) = ui.allocate_exact_size(vec2(58.0, 38.0), Sense::click());
                            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, kind.label()));
                            let resp = resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(kind.label());

                            if ui.is_rect_visible(rect) {
                                let fill = if resp.hovered() { tint } else { palette.surface };
                                let painter = ui.painter();
                                painter.rect_filled(rect, CornerRadius::same(5), fill);
                                painter.rect_stroke(
                                    rect,
                                    CornerRadius::same(5),
                                    Stroke::new(1.5, color),
                                    StrokeKind::Inside,
                                );
                                let icon_rect = Rect::from_min_size(
                                    pos2(rect.center().x - 16.0, rect.min.y + 4.0),
                                    vec2(32.0, 16.0),
                                );
                                paint_element_icon(painter, icon_rect, kind, color);
                                painter.text(
                                    pos2(rect.center().x, rect.max.y - 4.0),
                                    Align2::CENTER_BOTTOM,
                                    kind.code(),
                                    FontId::monospace(10.5),
                                    color,
                                );
                            }
                            if resp.clicked() {
                                chosen = Some(kind);
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            });
        });

    if let Some(kind) = chosen {
        match (picker.mode, &picker.target_id) {
            (PickerTargetMode::Replace, Some(target)) => {
                app.editor.change_element_kind(target, kind);
            }
            (PickerTargetMode::Before, Some(target)) => {
                app.editor.insert_relative(target, kind, RelativePosition::Before);
            }
            (PickerTargetMode::After, Some(target)) => {
                app.editor.insert_relative(target, kind, RelativePosition::After);
            }
            (PickerTargetMode::Parallel, Some(target)) => {
                app.editor.insert_relative(target, kind, RelativePosition::Parallel);
            }
            (PickerTargetMode::BeforeParallel, _) => {
                app.editor
                    .insert_adjacent_to_parallel(&picker.branch_members, kind, false);
            }
            (PickerTargetMode::AfterParallel, _) => {
                app.editor
                    .insert_adjacent_to_parallel(&picker.branch_members, kind, true);
            }
            _ => {
                app.editor.insert_element(kind, Some(app.editor.insert_mode()));
            }
        }
        app.sync_dsl_draft();
        app.element_picker = None;
    } else if close || ui.input(|i| i.key_pressed(Key::Escape)) {
        app.element_picker = None;
    }
}

fn show_context_menu(
    ui: &mut egui::Ui,
    app: &mut CircuitEditorUi,
    menu: &ContextMenuState,
    canvas_rect: Rect,
    palette: &UiPalette,
) {
    let pos = clamp_anchor(menu.anchor, vec2(195.0, 230.0), canvas_rect);
    let mut close = false;

    Area::new(ui.scope_id().with("ce_context_menu"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            popover_frame(palette).show(ui, |ui| {
                ui.set_width(185.0);
                if let Some(target) = &menu.target_id {
                    let ctx = app.editor.context(target);
                    ui.label(RichText::new(target).strong().monospace().color(palette.accent));
                    ui.separator();
                    if icon_action_button(
                        ui,
                        "Add Before (Series)",
                        paint_series_icon,
                        palette,
                        "Insert before",
                        178.0,
                    )
                    .clicked()
                    {
                        app.element_picker = Some(ElementPickerState {
                            anchor: pos,
                            target_id: Some(target.clone()),
                            branch_members: Vec::new(),
                            mode: PickerTargetMode::Before,
                        });
                        close = true;
                    }
                    if icon_action_button(
                        ui,
                        "Add After (Series)",
                        paint_series_icon,
                        palette,
                        "Insert after",
                        178.0,
                    )
                    .clicked()
                    {
                        app.element_picker = Some(ElementPickerState {
                            anchor: pos,
                            target_id: Some(target.clone()),
                            branch_members: Vec::new(),
                            mode: PickerTargetMode::After,
                        });
                        close = true;
                    }
                    if icon_action_button(
                        ui,
                        "Add in Parallel",
                        paint_parallel_icon,
                        palette,
                        "Insert in parallel",
                        178.0,
                    )
                    .clicked()
                    {
                        app.element_picker = Some(ElementPickerState {
                            anchor: pos,
                            target_id: Some(target.clone()),
                            branch_members: Vec::new(),
                            mode: PickerTargetMode::Parallel,
                        });
                        close = true;
                    }
                    if ui.button("Change Type…").clicked() {
                        app.element_picker = Some(ElementPickerState {
                            anchor: pos,
                            target_id: Some(target.clone()),
                            branch_members: Vec::new(),
                            mode: PickerTargetMode::Replace,
                        });
                        close = true;
                    }
                    ui.separator();
                    if ui
                        .add_enabled(ctx.can_move_left, egui::Button::new("<  Move Left"))
                        .clicked()
                    {
                        app.editor.move_left(target);
                        app.sync_dsl_draft();
                        close = true;
                    }
                    if ui
                        .add_enabled(ctx.can_move_right, egui::Button::new(">  Move Right"))
                        .clicked()
                    {
                        app.editor.move_right(target);
                        app.sync_dsl_draft();
                        close = true;
                    }
                    ui.separator();
                    if ui.button(RichText::new("Delete").color(palette.error)).clicked() {
                        app.editor.delete_element(target);
                        app.sync_dsl_draft();
                        close = true;
                    }
                } else {
                    ui.label(RichText::new("Canvas").strong().color(palette.text));
                    ui.separator();
                    if app.config.plugins.element_picker && ui.button("+ Add Element…").clicked() {
                        app.element_picker = Some(ElementPickerState {
                            anchor: pos,
                            target_id: None,
                            branch_members: Vec::new(),
                            mode: PickerTargetMode::Append,
                        });
                        close = true;
                    }
                    ui.separator();
                    if ui.button("Fit to View").clicked() {
                        app.fit_to_view();
                        close = true;
                    }
                    if ui.button("Reset View").clicked() {
                        app.reset_zoom();
                        close = true;
                    }
                    if ui.button("Toggle Grid").clicked() {
                        app.config.show_grid = !app.config.show_grid;
                        close = true;
                    }
                    if ui.button("Toggle Theme").clicked() {
                        app.toggle_theme();
                        close = true;
                    }
                }
            });
        });

    if close {
        app.context_menu = None;
    }
}

fn show_param_editor(ui: &mut egui::Ui, app: &mut CircuitEditorUi, canvas_rect: Rect, palette: &UiPalette) {
    let Some(mut state) = app.param_editor.take() else {
        return;
    };
    let elem_opt = app
        .editor
        .ast()
        .elements()
        .into_iter()
        .find(|e| e.name() == state.target_id)
        .cloned();
    let Some(elem) = elem_opt else {
        return;
    };

    let param_defs = elem.kind.def().params;
    let pos = clamp_anchor(state.anchor, vec2(230.0, 170.0), canvas_rect);
    let mut commit = false;
    let mut cancel = false;

    Area::new(ui.scope_id().with("ce_param_editor"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            popover_frame(palette).show(ui, |ui| {
                ui.set_width(220.0);
                ui.label(
                    RichText::new(format!("{} ({})", state.target_id, elem.kind.label()))
                        .strong()
                        .color(palette.text),
                );
                ui.separator();

                for (idx, draft) in state.drafts.iter_mut().enumerate() {
                    let p_label = param_defs.get(idx).map(|d| d.short).unwrap_or("param");
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(p_label).monospace().color(palette.text_muted));
                        let resp = ui.add(
                            egui::TextEdit::singleline(draft)
                                .hint_text(p_label)
                                .desired_width(120.0)
                                .font(egui::TextStyle::Monospace),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            commit = true;
                        }
                    });
                }

                if let Some(err) = &state.error {
                    ui.label(RichText::new(err).small().color(palette.error));
                }

                ui.horizontal(|ui| {
                    if ui.button("Apply").clicked() {
                        commit = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        });

    if ui.input(|i| i.key_pressed(Key::Escape)) {
        cancel = true;
    }

    if cancel {
        return;
    }

    if commit {
        let mut parsed = Vec::with_capacity(state.drafts.len());
        let mut parse_err = None;
        for (idx, draft) in state.drafts.iter().enumerate() {
            match draft.trim().parse::<f64>() {
                Ok(v) if v.is_finite() => parsed.push(v),
                _ => {
                    parse_err = Some(format!("Invalid number for parameter {}", idx + 1));
                    break;
                }
            }
        }
        if let Some(err) = parse_err {
            state.error = Some(err);
            app.param_editor = Some(state);
        } else {
            app.editor.update_params(&state.target_id, &parsed);
            app.sync_dsl_draft();
        }
    } else {
        app.param_editor = Some(state);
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
