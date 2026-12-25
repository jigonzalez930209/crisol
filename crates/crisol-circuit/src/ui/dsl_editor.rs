//! `egui` DSL editor widget: syntax-highlighted text mode with autocomplete, and equation chips mode.

use egui::{Color32, CornerRadius, FontId, Key, RichText, Stroke, TextFormat, text::LayoutJob};

use super::palette::UiPalette;
use super::plugins::CircuitEditorUi;
use super::symbols::paint_element_icon;
use crate::domain::ElementKind;
use crate::dsl_editor::{
    CompletionItem, EquationChip, HighlightKind, apply_completion, build_equation_chips, compute_completions,
    find_element_dsl_span, highlight_dsl,
};
use crate::editor::InsertMode;
use crate::parser::lint_dsl_document;
use crate::render::{SymbolColorMode, ThemeMode};
use crate::units::{SiPrefix, combine_value_and_prefix, param_unit_spec, split_value_and_prefix};

/// Display mode of the DSL editor panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DslEditorMode {
    /// Syntax-highlighted multiline text editor with autocomplete.
    #[default]
    RawText,
    /// Visual equation-chip strip with symbol icons.
    EquationChips,
}

/// Persistent UI state for [`show_dsl_editor`].
#[derive(Clone, Debug, Default)]
pub struct DslEditorState {
    /// Active editor mode.
    pub mode: DslEditorMode,
    /// Autocomplete popup visibility.
    pub completion_open: bool,
    /// Highlighted completion item index.
    pub selected_completion: usize,
    /// Last known cursor byte offset in `app.dsl_draft`.
    pub cursor_byte: usize,
}

/// Build an [`egui::text::LayoutJob`] with syntax highlighting and optional active-element emphasis.
pub fn build_dsl_layout_job(
    dsl: &str,
    theme_mode: ThemeMode,
    wrap_width: f32,
    highlighted_element: Option<&str>,
) -> LayoutJob {
    let palette = UiPalette::for_mode(theme_mode);
    let spans = highlight_dsl(dsl);
    let active_span = highlighted_element.and_then(|id| find_element_dsl_span(dsl, id));
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let base_fmt = TextFormat {
        font_id: FontId::monospace(13.0),
        color: palette.text,
        ..Default::default()
    };

    let mut pos = 0usize;
    for span in spans {
        if span.start > pos
            && let Some(gap) = dsl.get(pos..span.start)
        {
            job.append(gap, 0.0, base_fmt.clone());
        }
        if let Some(text) = dsl.get(span.start..span.end) {
            let color = span_color(span.kind, theme_mode, &palette);
            let mut fmt = base_fmt.clone();
            fmt.color = color;
            if span.kind == HighlightKind::Error {
                fmt.underline = Stroke::new(1.5, palette.error);
            } else if let Some((hs, he)) = active_span
                && span.start >= hs
                && span.end <= he
            {
                fmt.background = palette.accent_subtle;
                fmt.underline = Stroke::new(1.5, palette.accent);
            }
            job.append(text, 0.0, fmt);
        }
        pos = pos.max(span.end);
    }
    if pos < dsl.len()
        && let Some(tail) = dsl.get(pos..)
    {
        job.append(tail, 0.0, base_fmt);
    }
    job
}

fn span_color(kind: HighlightKind, mode: ThemeMode, palette: &UiPalette) -> Color32 {
    match (mode, kind) {
        (_, HighlightKind::Error) => palette.error,
        (ThemeMode::Light, HighlightKind::Element) => Color32::from_rgb(0x25, 0x63, 0xeb),
        (ThemeMode::Dark, HighlightKind::Element) => Color32::from_rgb(0x60, 0xa5, 0xfa),
        (ThemeMode::Light, HighlightKind::ElementId) => Color32::from_rgb(0x0f, 0x76, 0x6e),
        (ThemeMode::Dark, HighlightKind::ElementId) => Color32::from_rgb(0x2d, 0xd4, 0xbf),
        (ThemeMode::Light, HighlightKind::Number) => Color32::from_rgb(0xd9, 0x77, 0x06),
        (ThemeMode::Dark, HighlightKind::Number) => Color32::from_rgb(0xfb, 0xbf, 0x24),
        (_, HighlightKind::Operator) => palette.accent,
        (ThemeMode::Light, HighlightKind::Parallel) => Color32::from_rgb(0x7c, 0x3a, 0xed),
        (ThemeMode::Dark, HighlightKind::Parallel) => Color32::from_rgb(0xa7, 0x8b, 0xfa),
        (_, HighlightKind::ParamDelimiter | HighlightKind::Punctuation) => palette.text_muted,
    }
}

/// Render the DSL editor panel (Raw Text + Equation Chips + autocomplete + lint summary).
pub fn show_dsl_editor(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Boukamp DSL").strong().color(palette.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .selectable_label(app.dsl_editor.mode == DslEditorMode::EquationChips, "Chips")
                .clicked()
            {
                app.dsl_editor.mode = DslEditorMode::EquationChips;
                app.dsl_editor.completion_open = false;
            }
            if ui
                .selectable_label(app.dsl_editor.mode == DslEditorMode::RawText, "Text")
                .clicked()
            {
                app.dsl_editor.mode = DslEditorMode::RawText;
            }
        });
    });
    ui.add_space(4.0);

    match app.dsl_editor.mode {
        DslEditorMode::RawText => show_raw_text_editor(ui, app, palette),
        DslEditorMode::EquationChips => show_equation_chips_editor(ui, app, palette),
    }

    ui.add_space(6.0);
    let lint = lint_dsl_document(&app.dsl_draft);
    if lint.diagnostics.is_empty() {
        ui.label(RichText::new("Valid DSL").small().color(palette.ok));
    } else if let Some(first) = lint.diagnostics.first() {
        ui.label(
            RichText::new(format!("{} diagnostic(s): {}", lint.diagnostics.len(), first.message))
                .small()
                .color(palette.error),
        );
    }

    ui.add_space(6.0);
    ui.separator();
    show_elements_parameter_list(ui, app, palette);
}

fn show_elements_parameter_list(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    ui.label(RichText::new("Elements & Parameters").strong().color(palette.text));
    ui.add_space(4.0);

    let elements: Vec<_> = app.editor.ast().elements().into_iter().cloned().collect();
    let selected_id = app.editor.selected_id().map(str::to_owned);
    let active_id = app.active_param_element.clone().or_else(|| selected_id.clone());

    let mut select_elem: Option<String> = None;
    let mut param_update: Option<(String, Vec<f64>)> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        for elem in &elements {
            let elem_name = elem.name();
            let is_active = active_id.as_deref() == Some(elem_name.as_str());
            let border = if is_active { palette.accent } else { palette.border };
            let fill = if is_active {
                palette.accent_subtle
            } else {
                palette.surface_2
            };
            let color = palette.symbol_color(elem.kind, app.config.theme_mode, app.config.color_mode);

            egui::Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0, border))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 14.0), egui::Sense::hover());
                        paint_element_icon(ui.painter(), icon_rect, elem.kind, color);
                        if ui
                            .selectable_label(is_active, RichText::new(&elem_name).monospace().strong().color(color))
                            .clicked()
                        {
                            select_elem = Some(elem_name.clone());
                        }
                        ui.label(RichText::new(elem.kind.label()).small().color(palette.text_muted));
                    });

                    let param_defs = elem.kind.def().params;
                    if !param_defs.is_empty() {
                        let mut current_vals = elem.params.clone().unwrap_or_else(|| vec![0.0; param_defs.len()]);
                        if current_vals.len() < param_defs.len() {
                            current_vals.resize(param_defs.len(), 0.0);
                        }

                        for (idx, pdef) in param_defs.iter().enumerate() {
                            let spec = param_unit_spec(elem.kind, idx);
                            let base_val = current_vals.get(idx).copied().unwrap_or(0.0);
                            let (scaled, mut prefix) = split_value_and_prefix(base_val, &spec);
                            let shown = crate::units::mantissa_text(scaled);
                            let field = ui.scope_id().with(("ce_list_param", &elem_name, idx));
                            // What is being typed is kept until the field is left: `1.` and
                            // `4e-` are on the way to a number, not one yet.
                            let typed = ui.data(|data| data.get_temp::<String>(field));
                            let mut draft = typed.clone().unwrap_or_else(|| shown.clone());

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let lbl =
                                    ui.label(RichText::new(pdef.short).small().monospace().color(palette.text_muted));
                                let lbl_id = lbl.id;
                                lbl.on_hover_text(pdef.title);

                                let resp = ui
                                    .add(
                                        egui::TextEdit::singleline(&mut draft)
                                            .id(field)
                                            .hint_text(pdef.short)
                                            .desired_width(64.0)
                                            .font(egui::TextStyle::Monospace)
                                            .align(egui::Align2::RIGHT_CENTER),
                                    )
                                    .labelled_by(lbl_id);

                                if resp.has_focus() || resp.clicked() {
                                    select_elem = Some(elem_name.clone());
                                }
                                if resp.has_focus() {
                                    ui.data_mut(|data| data.insert_temp(field, draft.clone()));
                                } else if typed.is_some() {
                                    ui.data_mut(|data| data.remove::<String>(field));
                                }
                                if resp.lost_focus()
                                    && draft != shown
                                    && !ui.input(|input| input.key_pressed(Key::Escape))
                                    && let Ok(v) = draft.trim().parse::<f64>()
                                    && v.is_finite()
                                    && let Some(slot) = current_vals.get_mut(idx)
                                {
                                    *slot = combine_value_and_prefix(v, prefix);
                                    param_update = Some((elem_name.clone(), current_vals.clone()));
                                }

                                if spec.prefixes.len() > 1 {
                                    let cur_u = prefix.label(spec.base_unit);
                                    let unit_label = format!("{elem_name} {} unit", pdef.short);
                                    let cb_resp = egui::ComboBox::from_id_salt(("ce_list_unit", &elem_name, idx))
                                        .width(46.0)
                                        .selected_text(RichText::new(cur_u).small().monospace())
                                        .show_ui(ui, |ui| {
                                            for &p in spec.prefixes {
                                                let u_lbl = p.label(spec.base_unit);
                                                if ui
                                                    .selectable_label(p == prefix, RichText::new(&u_lbl).monospace())
                                                    .clicked()
                                                {
                                                    prefix = p;
                                                    if let Some(slot) = current_vals.get_mut(idx) {
                                                        *slot = combine_value_and_prefix(scaled, prefix);
                                                    }
                                                    select_elem = Some(elem_name.clone());
                                                    param_update = Some((elem_name.clone(), current_vals.clone()));
                                                }
                                            }
                                        })
                                        .response;
                                    cb_resp.widget_info(|| {
                                        egui::WidgetInfo::labeled(egui::Role::ComboBox, true, unit_label.clone())
                                    });
                                } else if !spec.base_unit.is_empty() {
                                    ui.label(
                                        RichText::new(spec.base_unit)
                                            .small()
                                            .monospace()
                                            .color(palette.text_muted),
                                    );
                                } else {
                                    let _ = SiPrefix::Base;
                                }
                            });
                        }
                    }
                });
            ui.add_space(4.0);
        }
    });

    if let Some(id) = select_elem {
        app.editor.select(&id);
        app.active_param_element = Some(id);
    }
    if let Some((id, vals)) = param_update {
        app.editor.edit_params(&id, &vals, false);
        app.active_param_element = Some(id);
        app.sync_dsl_draft();
    }
}

fn show_raw_text_editor(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    let theme_mode = app.config.theme_mode;
    let highlighted = app
        .active_param_element
        .clone()
        .or_else(|| app.editor.selected_id().map(str::to_owned));
    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
        let job = build_dsl_layout_job(text.as_str(), theme_mode, wrap_width, highlighted.as_deref());
        ui.fonts_mut(|f| f.layout_job(job))
    };

    let output = egui::TextEdit::multiline(&mut app.dsl_draft)
        .hint_text("Enter Boukamp DSL (e.g. R0-p(R1,C1))")
        .desired_rows(4)
        .desired_width(f32::INFINITY)
        .layouter(&mut layouter)
        .show(ui);

    if let Some(cursor_range) = output.cursor_range {
        let char_idx: usize = cursor_range.primary.index.into();
        app.dsl_editor.cursor_byte = app
            .dsl_draft
            .char_indices()
            .nth(char_idx)
            .map_or(app.dsl_draft.len(), |(b, _)| b);
    }

    if output.response.changed() {
        app.editor.set_value(&app.dsl_draft);
        app.dsl_editor.completion_open = true;
        app.dsl_editor.selected_completion = 0;
    }

    if output.response.has_focus() && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Space)) {
        app.dsl_editor.completion_open = true;
        app.dsl_editor.selected_completion = 0;
    }

    if app.dsl_editor.completion_open && output.response.has_focus() {
        let items = compute_completions(&app.dsl_draft, app.dsl_editor.cursor_byte, Some(app.editor.ast()));
        if items.is_empty() {
            app.dsl_editor.completion_open = false;
        } else {
            show_completion_popup(ui, app, &items, palette);
        }
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Apply").clicked() {
            app.editor.set_value(&app.dsl_draft);
        }
        if ui.button("Sync").clicked() {
            app.sync_dsl_draft();
        }
    });
}

fn show_completion_popup(ui: &mut egui::Ui, app: &mut CircuitEditorUi, items: &[CompletionItem], palette: &UiPalette) {
    let mut chosen: Option<&CompletionItem> = None;
    let count = items.len();
    if app.dsl_editor.selected_completion >= count {
        app.dsl_editor.selected_completion = 0;
    }

    if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
        app.dsl_editor.selected_completion = (app.dsl_editor.selected_completion + 1) % count;
    } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
        app.dsl_editor.selected_completion = (app.dsl_editor.selected_completion + count - 1) % count;
    } else if ui.input(|i| i.key_pressed(Key::Escape)) {
        app.dsl_editor.completion_open = false;
        return;
    } else if ui.input(|i| i.key_pressed(Key::Tab)) {
        chosen = items.get(app.dsl_editor.selected_completion);
    }

    let frame = egui::Frame::new()
        .fill(palette.surface_2)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::same(4));

    frame.show(ui, |ui| {
        for (idx, item) in items.iter().enumerate() {
            let selected = idx == app.dsl_editor.selected_completion;
            ui.horizontal(|ui| {
                if let Some(kind) = item.element_kind {
                    let color = palette.symbol_color(kind, app.config.theme_mode, SymbolColorMode::Multicolor);
                    let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 14.0), egui::Sense::hover());
                    paint_element_icon(ui.painter(), icon_rect, kind, color);
                }
                if ui.selectable_label(selected, &item.label).clicked() {
                    chosen = Some(item);
                }
            });
        }
    });

    if let Some(item) = chosen {
        let (next, cursor) = apply_completion(&app.dsl_draft, item);
        app.dsl_draft = next;
        app.dsl_editor.cursor_byte = cursor;
        app.dsl_editor.completion_open = false;
        app.editor.set_value(&app.dsl_draft);
    }
}

fn show_equation_chips_editor(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    let chips = build_equation_chips(app.editor.ast());
    let selected_id = app.editor.selected_id().map(str::to_owned);
    let mut select_target: Option<String> = None;
    let mut delete_target: Option<String> = None;
    let mut add_after: Option<ElementKind> = None;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for chip in &chips {
            match chip {
                EquationChip::Element { id, kind, .. } => {
                    let is_sel = selected_id.as_deref() == Some(id.as_str());
                    let border = if is_sel { palette.accent } else { palette.border };
                    let fill = if is_sel {
                        palette.accent_subtle
                    } else {
                        palette.surface_2
                    };
                    let color = palette.symbol_color(*kind, app.config.theme_mode, app.config.color_mode);
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(6, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (icon_rect, _) =
                                    ui.allocate_exact_size(egui::vec2(22.0, 12.0), egui::Sense::hover());
                                paint_element_icon(ui.painter(), icon_rect, *kind, color);
                                if ui.selectable_label(is_sel, RichText::new(id).monospace()).clicked() {
                                    select_target = Some(id.clone());
                                }
                                if ui.small_button("×").clicked() {
                                    delete_target = Some(id.clone());
                                }
                            });
                        });
                }
                EquationChip::SeriesOp => {
                    ui.label(RichText::new("—").monospace().color(palette.text_muted));
                }
                EquationChip::ParallelOpen => {
                    ui.label(RichText::new("p(").monospace().strong().color(palette.accent));
                }
                EquationChip::ParallelComma => {
                    ui.label(RichText::new(",").monospace().color(palette.text_muted));
                }
                EquationChip::ParallelClose => {
                    ui.label(RichText::new(")").monospace().strong().color(palette.accent));
                }
            }
        }
        if ui.small_button("+ R").clicked() {
            add_after = Some(ElementKind::Resistor);
        }
        if ui.small_button("+ C").clicked() {
            add_after = Some(ElementKind::Capacitor);
        }
    });

    if let Some(id) = select_target {
        app.editor.select(&id);
    }
    if let Some(id) = delete_target {
        app.editor.delete_element(&id);
        app.sync_dsl_draft();
    }
    if let Some(kind) = add_after {
        app.editor.insert_element(kind, Some(InsertMode::Series));
        app.sync_dsl_draft();
    }
}
