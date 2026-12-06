//! Shared multi-example `eframe` application for `crisol-circuit`.
//!
//! Used by both the native binary (`examples/editor/main.rs`) and the WebAssembly
//! bundle (`web/src/lib.rs`).

use std::sync::{Arc, Mutex};

use crisol_circuit::grid::default_catalog;
use crisol_circuit::render::ThemeMode;
use crisol_circuit::ui::{CircuitEditorUi, DslEditorMode, EditorPreset, SidebarTab};
use eframe::egui;

/// Available interactive examples in the gallery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DemoExample {
    /// Full workbench (`Extended` preset): toolbar, sidebar, popovers, and catalog toggle.
    #[default]
    Extended,
    /// In-canvas editing (`Lite` preset): floating bar, context menu, element picker, inline params.
    Lite,
    /// Read/pan/zoom/selection canvas only (`Minimal` preset).
    Minimal,
    /// Extended preset opened directly on the DSL sidebar in Equation Chips mode.
    DslAndChips,
    /// Extended preset opened directly on the searchable Catalog Grid view.
    CatalogGrid,
    /// All 11 EIS element kinds rendered with embedded parameters.
    AllElements,
}

impl DemoExample {
    /// All examples in gallery tab order.
    pub const ALL: [DemoExample; 6] = [
        DemoExample::Extended,
        DemoExample::Lite,
        DemoExample::Minimal,
        DemoExample::DslAndChips,
        DemoExample::CatalogGrid,
        DemoExample::AllElements,
    ];

    /// Query key (`example=<key>`).
    #[allow(dead_code)]
    pub const fn key(self) -> &'static str {
        match self {
            DemoExample::Extended => "extended",
            DemoExample::Lite => "lite",
            DemoExample::Minimal => "minimal",
            DemoExample::DslAndChips => "dsl",
            DemoExample::CatalogGrid => "catalog",
            DemoExample::AllElements => "all-elements",
        }
    }

    /// Human-readable tab label.
    pub const fn label(self) -> &'static str {
        match self {
            DemoExample::Extended => "Extended",
            DemoExample::Lite => "Lite",
            DemoExample::Minimal => "Minimal",
            DemoExample::DslAndChips => "DSL & Chips",
            DemoExample::CatalogGrid => "Catalog",
            DemoExample::AllElements => "All 11 Kinds",
        }
    }

    /// Parse from a query string value.
    pub fn from_key(key: &str) -> Self {
        match key.trim().to_ascii_lowercase().as_str() {
            "lite" => DemoExample::Lite,
            "minimal" => DemoExample::Minimal,
            "dsl" | "chips" => DemoExample::DslAndChips,
            "catalog" | "grid" => DemoExample::CatalogGrid,
            "all" | "all-elements" | "kinds" => DemoExample::AllElements,
            _ => DemoExample::Extended,
        }
    }

    /// Default DSL string for this example.
    pub const fn default_dsl(self) -> &'static str {
        match self {
            DemoExample::Extended => "R0{10}-p(R1{100},C1{1e-5})-Wo2{0.05,0.1}",
            DemoExample::Lite => "R0{10}-p(R1{100},Q1{5e-5,0.85})",
            DemoExample::Minimal => "R0-p(R1-p(R2,C2),C1)-p(Wo3,Ws4,G5)",
            DemoExample::DslAndChips => "R0{10}-p(R1{100}-W1{50},C1{1e-5})",
            DemoExample::CatalogGrid => "R0{10}-p(R1{100},C1{1e-5})",
            DemoExample::AllElements => {
                "R0{10}-C1{1e-5}-L2{1e-3}-Q3{1e-5,0.8}-W4{50}-Ws5{1,2}-Wo6{1,2}-G7{1,2}-Pdw8{1,2,0.5,0.2}-CC9{10,1e-3,0.8}-HN10{10,1e-3,0.8,0.9}"
            }
        }
    }
}

/// Startup parameters parsed from URL query (`?example=catalog&theme=dark`) or CLI args.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DemoParams {
    /// Selected example.
    pub example: DemoExample,
    /// Initial colour theme.
    pub theme: ThemeMode,
    /// Optional explicit DSL override.
    pub dsl: Option<String>,
    /// True when embedded inside a docs page (`?embedded=1`).
    pub embedded: bool,
}

impl DemoParams {
    /// Parse a query string (`?example=...&theme=...`) or space/`&`-separated `key=value` args.
    pub fn parse(query: &str) -> Self {
        let mut params = Self::default();
        for pair in query.trim_start_matches('?').split(['&', ' ']) {
            if pair.is_empty() {
                continue;
            }
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "example" | "scene" => params.example = DemoExample::from_key(value),
                "theme" => {
                    let lower = value.to_ascii_lowercase();
                    params.theme = if lower.contains("dark") {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                }
                "dsl" if !value.is_empty() => params.dsl = Some(value.to_owned()),
                "embedded" => params.embedded = matches!(value, "1" | "true" | "yes"),
                _ => {}
            }
        }
        params
    }
}

/// Shared inbox allowing the web host to push theme updates dynamically.
pub type SharedThemeInbox = Arc<Mutex<Option<ThemeMode>>>;

/// Multi-example `eframe` application hosting [`CircuitEditorUi`].
pub struct CircuitExamplesApp {
    editor_ui: CircuitEditorUi,
    active_example: DemoExample,
    selected_sample: usize,
    embedded: bool,
    last_visuals_theme: Option<ThemeMode>,
    theme_inbox: SharedThemeInbox,
}

impl CircuitExamplesApp {
    /// Construct the gallery app from [`DemoParams`].
    pub fn new(params: DemoParams) -> Self {
        let mut app = Self {
            editor_ui: CircuitEditorUi::new(EditorPreset::Extended, None),
            active_example: params.example,
            selected_sample: 0,
            embedded: params.embedded,
            last_visuals_theme: None,
            theme_inbox: Arc::new(Mutex::new(None)),
        };
        app.apply_example(params.example, params.dsl.as_deref(), params.theme);
        app
    }

    /// Handle for pushing theme changes from JavaScript.
    #[allow(dead_code)]
    pub fn theme_inbox(&self) -> SharedThemeInbox {
        Arc::clone(&self.theme_inbox)
    }

    /// Attach a file export callback (used by the web host for browser downloads).
    #[allow(dead_code)]
    pub fn with_export_handler(mut self, handler: impl FnMut(&str, &[u8]) + 'static) -> Self {
        self.editor_ui = self.editor_ui.with_export_handler(handler);
        self
    }

    fn apply_example(&mut self, example: DemoExample, dsl_override: Option<&str>, theme: ThemeMode) {
        self.active_example = example;
        let dsl = dsl_override.unwrap_or_else(|| example.default_dsl());
        let preset = match example {
            DemoExample::Minimal => EditorPreset::Minimal,
            DemoExample::Lite => EditorPreset::Lite,
            DemoExample::Extended | DemoExample::DslAndChips | DemoExample::CatalogGrid | DemoExample::AllElements => {
                EditorPreset::Extended
            }
        };
        self.editor_ui = CircuitEditorUi::new(preset, Some(dsl));
        self.editor_ui.config.theme_mode = theme;

        match example {
            DemoExample::DslAndChips => {
                self.editor_ui.sidebar_open = true;
                self.editor_ui.sidebar_tab = SidebarTab::Dsl;
                self.editor_ui.dsl_editor.mode = DslEditorMode::EquationChips;
            }
            DemoExample::CatalogGrid => {
                self.editor_ui.grid_view_open = true;
            }
            DemoExample::AllElements => {
                self.editor_ui.config.show_params = true;
                self.editor_ui.editor.set_show_params(true);
            }
            _ => {}
        }
    }
}

impl eframe::App for CircuitExamplesApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Ok(mut guard) = self.theme_inbox.try_lock()
            && let Some(next_theme) = guard.take()
        {
            self.editor_ui.config.theme_mode = next_theme;
        }

        let current_theme = self.editor_ui.config.theme_mode;
        if self.last_visuals_theme != Some(current_theme) {
            let visuals = match current_theme {
                ThemeMode::Light => egui::Visuals::light(),
                ThemeMode::Dark => egui::Visuals::dark(),
            };
            ui.ctx().set_visuals(visuals);
            self.last_visuals_theme = Some(current_theme);
        }

        if !self.embedded {
            let catalog = default_catalog();
            egui::Panel::top("demo_header").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("crisol-circuit");
                    ui.separator();

                    for example in DemoExample::ALL {
                        if ui
                            .selectable_label(self.active_example == example, example.label())
                            .clicked()
                        {
                            let theme = self.editor_ui.config.theme_mode;
                            self.apply_example(example, None, theme);
                        }
                    }

                    ui.separator();
                    ui.label("Sample:");
                    let current_name = catalog
                        .get(self.selected_sample)
                        .map_or("Custom", |item| item.name.as_str());
                    egui::ComboBox::from_id_salt("sample_circuit")
                        .selected_text(current_name)
                        .show_ui(ui, |ui| {
                            for (idx, item) in catalog.iter().enumerate() {
                                if ui.selectable_label(self.selected_sample == idx, &item.name).clicked() {
                                    self.selected_sample = idx;
                                    self.editor_ui.grid_view_open = false;
                                    self.editor_ui.editor.set_value(&item.dsl);
                                    self.editor_ui.sync_dsl_draft();
                                    self.editor_ui.fit_to_view();
                                }
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_dark = self.editor_ui.config.theme_mode == ThemeMode::Dark;
                        if ui
                            .selectable_label(is_dark, if is_dark { "Dark" } else { "Light" })
                            .clicked()
                        {
                            self.editor_ui.toggle_theme();
                        }
                    });
                });
            });
        }

        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            self.editor_ui.show(ui);
        });
    }
}
