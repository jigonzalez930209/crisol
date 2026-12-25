//! Top editor toolbar matching `velo-circuit` `toolbar.plugin.ts` (`Extended` preset).

use egui::{
    Align2, Button, Color32, CornerRadius, CursorIcon, FontId, Rect, RichText, Role, Sense, Stroke, StrokeKind,
    WidgetInfo, pos2, vec2,
};

use super::palette::UiPalette;
use super::plugins::CircuitEditorUi;
use super::symbols::{paint_parallel_icon, paint_series_icon};
use crate::domain::ElementKind;
use crate::editor::{InsertMode, RelativePosition};
use crate::render::{ConnectionStyle, SymbolColorMode, ThemeMode, zoom_level_label};

fn mode_button(
    ui: &mut egui::Ui,
    active: bool,
    label: &str,
    paint_icon: impl FnOnce(&egui::Painter, Rect, Color32),
    palette: &UiPalette,
    tooltip: &str,
) -> egui::Response {
    let size = vec2(74.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tooltip);

    if ui.is_rect_visible(rect) {
        let fill = if active {
            palette.accent
        } else if resp.hovered() {
            palette.hover
        } else {
            palette.surface
        };
        let border = if active || resp.hovered() {
            palette.accent
        } else {
            palette.border
        };
        let fg = if active {
            Color32::WHITE
        } else if resp.hovered() {
            palette.accent
        } else {
            palette.text_muted
        };

        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let icon_rect = Rect::from_min_size(pos2(rect.min.x + 7.0, rect.center().y - 5.5), vec2(16.0, 11.0));
        paint_icon(painter, icon_rect, fg);
        painter.text(
            pos2(icon_rect.max.x + 4.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            fg,
        );
    }

    resp
}

/// Draw the top toolbar for [`CircuitEditorUi`].
pub fn show_toolbar(ui: &mut egui::Ui, app: &mut CircuitEditorUi, palette: &UiPalette) {
    let frame = egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(egui::Margin::symmetric(10, 6));

    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

            ui.label(RichText::new("ADD").small().strong().color(palette.text_muted));
            let mut add_kind: Option<ElementKind> = None;
            for kind in ElementKind::ALL {
                let color = palette.symbol_color(kind, app.config.theme_mode, app.config.color_mode);
                let btn = Button::new(RichText::new(kind.code()).monospace().strong().color(color))
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.5, color))
                    .corner_radius(CornerRadius::same(5))
                    .min_size(vec2(28.0, 24.0));
                let resp = ui
                    .add(btn)
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(kind.label());
                if resp.hovered() {
                    let tint = palette.element_tint_bg(kind, app.config.theme_mode);
                    ui.painter().rect_filled(resp.rect, CornerRadius::same(5), tint);
                }
                if resp.clicked() {
                    add_kind = Some(kind);
                }
            }

            if let Some(kind) = add_kind {
                let mode = app.editor.insert_mode();
                if let Some(selected) = app.editor.selected_id().map(str::to_owned) {
                    let rel = match mode {
                        InsertMode::Series => RelativePosition::After,
                        InsertMode::Parallel => RelativePosition::Parallel,
                    };
                    app.editor.insert_relative(&selected, kind, rel);
                } else {
                    app.editor.insert_element(kind, Some(mode));
                }
                app.sync_dsl_draft();
            }

            ui.separator();
            ui.label(RichText::new("MODE").small().strong().color(palette.text_muted));
            let mode = app.editor.insert_mode();
            if mode_button(
                ui,
                mode == InsertMode::Series,
                "Series",
                paint_series_icon,
                palette,
                "Insert next element in series",
            )
            .clicked()
            {
                app.editor.set_insert_mode(InsertMode::Series);
            }
            if mode_button(
                ui,
                mode == InsertMode::Parallel,
                "Parallel",
                paint_parallel_icon,
                palette,
                "Insert next element in parallel",
            )
            .clicked()
            {
                app.editor.set_insert_mode(InsertMode::Parallel);
            }

            ui.separator();
            let can_undo = app.editor.can_undo();
            let can_redo = app.editor.can_redo();
            if ui.add_enabled(can_undo, Button::new("Undo")).clicked() {
                app.editor.undo();
                app.sync_dsl_draft();
            }
            if ui.add_enabled(can_redo, Button::new("Redo")).clicked() {
                app.editor.redo();
                app.sync_dsl_draft();
            }

            ui.separator();
            if ui.button("−").on_hover_text("Zoom out").clicked() {
                app.zoom_by(0.92);
            }
            let zoom_text = zoom_level_label(app.editor.viewport().zoom);
            if ui
                .button(RichText::new(zoom_text).monospace())
                .on_hover_text("Reset zoom (0)")
                .clicked()
            {
                app.reset_zoom();
            }
            if ui.button("+").on_hover_text("Zoom in").clicked() {
                app.zoom_by(1.08);
            }
            if ui.button("Fit").on_hover_text("Fit circuit to view (F)").clicked() {
                app.fit_to_view();
            }

            ui.separator();
            let mut show_params = app.config.show_params;
            if ui
                .selectable_label(show_params, "[P] Params")
                .on_hover_text("Toggle parameters visibility")
                .clicked()
            {
                show_params = !show_params;
                app.config.show_params = show_params;
                app.editor.set_show_params(show_params);
            }

            let mut strict = app.editor.strict();
            if ui
                .selectable_label(strict, "Strict")
                .on_hover_text("Strict physical validation mode")
                .clicked()
            {
                strict = !strict;
                app.editor.set_strict(strict);
            }

            let mut show_grid = app.config.show_grid;
            if ui.selectable_label(show_grid, "Grid").clicked() {
                show_grid = !show_grid;
                app.config.show_grid = show_grid;
            }

            let wire_label = match app.config.connection_style {
                ConnectionStyle::Curved => "Wire: Curved",
                ConnectionStyle::Orthogonal => "Wire: Straight",
            };
            if ui
                .button(wire_label)
                .on_hover_text("Toggle curved or orthogonal wires")
                .clicked()
            {
                app.config.connection_style = match app.config.connection_style {
                    ConnectionStyle::Curved => ConnectionStyle::Orthogonal,
                    ConnectionStyle::Orthogonal => ConnectionStyle::Curved,
                };
            }

            let multicolor = app.config.color_mode == SymbolColorMode::Multicolor;
            if ui.selectable_label(multicolor, "Color").clicked() {
                app.config.color_mode = if multicolor {
                    SymbolColorMode::Bicolor
                } else {
                    SymbolColorMode::Multicolor
                };
            }

            if app.config.plugins.grid_view && ui.selectable_label(app.grid_view_open, "Catalog").clicked() {
                app.grid_view_open = !app.grid_view_open;
                app.close_popups();
            }

            if app.config.plugins.has_sidebar() && ui.selectable_label(app.sidebar_open, "Panel").clicked() {
                app.sidebar_open = !app.sidebar_open;
            }

            let theme_label = match app.config.theme_mode {
                ThemeMode::Light => "Dark",
                ThemeMode::Dark => "Light",
            };
            if ui.button(theme_label).clicked() {
                app.toggle_theme();
            }
        });
    });
}
