//! The element picker, context menu and parameter editor popovers.

use super::*;

pub(super) fn show_element_picker(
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
                palette.apply(ui, app.config.theme_mode);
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

pub(super) fn show_context_menu(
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
                palette.apply(ui, app.config.theme_mode);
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

pub(super) fn show_param_editor(ui: &mut egui::Ui, app: &mut CircuitEditorUi, canvas_rect: Rect, palette: &UiPalette) {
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
                palette.apply(ui, app.config.theme_mode);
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
            app.editor.edit_params(&state.target_id, &parsed, false);
            app.sync_dsl_draft();
        }
    } else {
        app.param_editor = Some(state);
    }
}
