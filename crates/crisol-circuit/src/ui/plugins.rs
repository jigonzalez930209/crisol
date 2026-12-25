//! Editor presets, plugin feature flags, and UI controller state (`plugins/index.ts`).

use egui::Pos2;

use super::canvas::CanvasRenderOptions;
use super::dsl_editor::DslEditorState;
use super::grid_view::CircuitGridState;
use crate::editor::{CircuitEditor, EditorOptions};
use crate::layout::build_layout;
use crate::render::{ConnectionStyle, SymbolColorMode, ThemeMode, ViewportController};
use crate::units::{SiPrefix, param_unit_spec, split_value_and_prefix};

/// Built-in editor presets matching `velo-circuit`'s `EditorPreset`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditorPreset {
    /// Canvas interaction only: theme, pan/zoom, selection, keyboard.
    Minimal,
    /// In-canvas editing: `Minimal` plus element picker, context menu, floating toolbar, and param editor.
    Lite,
    /// Full-featured workbench: `Lite` plus top toolbar, sidebar panels, and catalog grid view.
    #[default]
    Extended,
}

/// Resolved plugin enablement flags for [`CircuitEditorUi`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PluginFlags {
    /// Pan and zoom controls.
    pub pan_zoom: bool,
    /// Click / multi-click selection.
    pub selection: bool,
    /// Keyboard shortcuts.
    pub keyboard: bool,
    /// Element picker popover.
    pub element_picker: bool,
    /// Right-click context menu.
    pub context_menu: bool,
    /// Selection floating toolbar.
    pub floating_toolbar: bool,
    /// Inline parameter editor popover.
    pub param_editor: bool,
    /// Top editor toolbar.
    pub toolbar: bool,
    /// Sidebar DSL editor tab.
    pub dsl_panel: bool,
    /// Sidebar diagnostics tab.
    pub diagnostics_panel: bool,
    /// Sidebar export tab.
    pub export_panel: bool,
    /// Catalog grid view toggle.
    pub grid_view: bool,
}

impl PluginFlags {
    /// Resolve flags for an [`EditorPreset`].
    pub const fn for_preset(preset: EditorPreset) -> Self {
        match preset {
            EditorPreset::Minimal => Self {
                pan_zoom: true,
                selection: true,
                keyboard: true,
                element_picker: false,
                context_menu: false,
                floating_toolbar: false,
                param_editor: false,
                toolbar: false,
                dsl_panel: false,
                diagnostics_panel: false,
                export_panel: false,
                grid_view: false,
            },
            EditorPreset::Lite => Self {
                pan_zoom: true,
                selection: true,
                keyboard: true,
                element_picker: true,
                context_menu: true,
                floating_toolbar: true,
                param_editor: true,
                toolbar: false,
                dsl_panel: false,
                diagnostics_panel: false,
                export_panel: false,
                grid_view: false,
            },
            EditorPreset::Extended => Self {
                pan_zoom: true,
                selection: true,
                keyboard: true,
                element_picker: true,
                context_menu: true,
                floating_toolbar: true,
                param_editor: true,
                toolbar: true,
                dsl_panel: true,
                diagnostics_panel: true,
                export_panel: true,
                grid_view: true,
            },
        }
    }

    /// True if any sidebar panel is enabled.
    pub const fn has_sidebar(self) -> bool {
        self.dsl_panel || self.diagnostics_panel || self.export_panel
    }
}

/// Active tab in the right-hand sidebar (`Extended` preset).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarTab {
    /// Boukamp DSL editor.
    #[default]
    Dsl,
    /// Validation diagnostics list.
    Diagnostics,
    /// DSL / SVG / JSON export preview.
    Export,
}

/// Configuration for [`CircuitEditorUi`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorUiConfig {
    /// Active preset.
    pub preset: EditorPreset,
    /// Individual plugin toggles.
    pub plugins: PluginFlags,
    /// Light or dark theme.
    pub theme_mode: ThemeMode,
    /// Symbol stroke colour mode.
    pub color_mode: SymbolColorMode,
    /// Whether to draw the infinite world grid.
    pub show_grid: bool,
    /// Whether to display parameter values instead of element IDs.
    pub show_params: bool,
    /// Wire routing style.
    pub connection_style: ConnectionStyle,
}

impl EditorUiConfig {
    /// Default configuration for `preset`.
    pub fn from_preset(preset: EditorPreset) -> Self {
        Self {
            preset,
            plugins: PluginFlags::for_preset(preset),
            theme_mode: ThemeMode::Light,
            color_mode: SymbolColorMode::Multicolor,
            show_grid: true,
            show_params: false,
            connection_style: ConnectionStyle::Curved,
        }
    }
}

impl Default for EditorUiConfig {
    fn default() -> Self {
        Self::from_preset(EditorPreset::Extended)
    }
}

/// Target insertion or replacement mode for [`ElementPickerState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PickerTargetMode {
    /// Insert before the target element in series.
    Before,
    /// Insert after the target element in series.
    After,
    /// Insert in parallel with the target element.
    Parallel,
    /// Insert in series immediately before a parallel group.
    BeforeParallel,
    /// Insert in series immediately after a parallel group.
    AfterParallel,
    /// Replace the target element's kind in place.
    Replace,
    /// Append to the circuit using the active toolbar insert mode.
    Append,
}

/// Open state of the element picker popover.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementPickerState {
    /// Screen position for the popover.
    pub anchor: Pos2,
    /// Optional target element ID to insert relative to or replace.
    pub target_id: Option<String>,
    /// Element names inside the target parallel group (used by `BeforeParallel` / `AfterParallel`).
    pub branch_members: Vec<String>,
    /// Insertion or replacement mode.
    pub mode: PickerTargetMode,
}

/// Open state of the right-click context menu.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuState {
    /// Screen position for the menu.
    pub anchor: Pos2,
    /// Target element ID, or `None` if clicked on empty canvas.
    pub target_id: Option<String>,
}

/// Open state of the inline parameter editor popover.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamEditorState {
    /// Element ID being edited.
    pub target_id: String,
    /// Screen anchor near the element.
    pub anchor: Pos2,
    /// Draft text per parameter slot.
    pub drafts: Vec<String>,
    /// Optional validation error message.
    pub error: Option<String>,
}

/// Callback invoked when the user downloads an exported SVG or PNG file.
pub type FileExportCallback = Box<dyn FnMut(&str, &[u8]) + 'static>;

/// Complete stateful `egui` circuit editor widget.
pub struct CircuitEditorUi {
    /// Underlying headless circuit editor state & undo/redo store.
    pub editor: CircuitEditor,
    /// UI configuration and plugin flags.
    pub config: EditorUiConfig,
    /// Whether the right sidebar is expanded (`Extended` preset).
    pub sidebar_open: bool,
    /// Active sidebar tab.
    pub sidebar_tab: SidebarTab,
    /// Whether the catalog grid view is active (`Extended` preset).
    pub grid_view_open: bool,
    /// Currently hovered element ID on the canvas.
    pub hovered_element_id: Option<String>,
    /// Open element picker popover, if any.
    pub element_picker: Option<ElementPickerState>,
    /// Open context menu, if any.
    pub context_menu: Option<ContextMenuState>,
    /// Open inline parameter editor, if any.
    pub param_editor: Option<ParamEditorState>,
    /// Transient status message shown after copy/actions.
    pub status_message: Option<String>,
    /// Editable DSL buffer synchronized with the sidebar DSL panel.
    pub dsl_draft: String,
    /// DSL editor mode and autocomplete state.
    pub dsl_editor: DslEditorState,
    /// Catalog grid filter and selection state.
    pub grid_state: CircuitGridState,
    /// Element ID whose inline parameter drafts are currently cached.
    pub inline_params_target: Option<String>,
    /// Live draft strings for the selected element's inline parameter editor.
    pub inline_params_drafts: Vec<String>,
    /// Selected SI unit prefixes for `inline_params_drafts`.
    pub inline_params_prefixes: Vec<SiPrefix>,
    /// Element ID currently focused in a parameter editor (highlighted in DSL).
    pub active_param_element: Option<String>,
    /// Element ID currently being dragged on the canvas.
    pub drag_element: Option<String>,
    /// Element ID under the pointer when primary button was pressed (pending drag threshold).
    pub(crate) pending_drag_element: Option<String>,
    /// True after initial fit-to-view on first layout.
    pub(crate) initial_fit_done: bool,
    /// Whether the last press was on this editor, so that keys are meant for it.
    pub(crate) in_use: bool,
    /// The parameters that the inline drafts stand for: after an undo, or a change made in
    /// the side panel, the drafts are old.
    pub(crate) inline_params_seen: Option<Vec<f64>>,
    /// Whether the value being typed in the floating toolbar already has its undo step.
    pub(crate) typing_param: bool,
    /// Last known canvas size for fit/resize.
    pub(crate) last_canvas_size: egui::Vec2,
    /// Optional host callback for file downloads (browser Blob or native save).
    pub on_export: Option<FileExportCallback>,
}

impl CircuitEditorUi {
    /// Create a new [`CircuitEditorUi`] with the given preset and optional initial DSL.
    pub fn new(preset: EditorPreset, initial_dsl: Option<&str>) -> Self {
        let mut editor = CircuitEditor::new(Default::default());
        editor.mount(&EditorOptions {
            initial_dsl: initial_dsl.map(str::to_owned),
            ..EditorOptions::default()
        });
        let config = EditorUiConfig::from_preset(preset);
        let dsl_draft = editor.value();
        Self {
            editor,
            sidebar_open: config.plugins.has_sidebar(),
            sidebar_tab: SidebarTab::default(),
            grid_view_open: false,
            config,
            hovered_element_id: None,
            element_picker: None,
            context_menu: None,
            param_editor: None,
            status_message: None,
            dsl_draft,
            dsl_editor: DslEditorState::default(),
            grid_state: CircuitGridState::default(),
            inline_params_target: None,
            inline_params_drafts: Vec::new(),
            inline_params_prefixes: Vec::new(),
            active_param_element: None,
            drag_element: None,
            pending_drag_element: None,
            initial_fit_done: false,
            in_use: true,
            typing_param: false,
            inline_params_seen: None,
            last_canvas_size: egui::vec2(800.0, 600.0),
            on_export: None,
        }
    }

    /// Attach a file export handler used by the Export panel's Download SVG/PNG buttons.
    pub fn with_export_handler(mut self, handler: impl FnMut(&str, &[u8]) + 'static) -> Self {
        self.on_export = Some(Box::new(handler));
        self
    }

    /// Trigger a file download via `on_export`, or save to the working directory on native targets.
    pub fn trigger_export(&mut self, filename: &str, bytes: &[u8]) {
        if let Some(handler) = &mut self.on_export {
            handler(filename, bytes);
            self.status_message = Some(format!("Exported {filename}"));
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            match std::fs::write(filename, bytes) {
                Ok(()) => self.status_message = Some(format!("Saved {filename}")),
                Err(err) => self.status_message = Some(format!("Export error: {err}")),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = bytes;
            self.status_message = Some(format!("No download handler for {filename}"));
        }
    }

    /// Switch preset and update plugin flags.
    pub fn set_preset(&mut self, preset: EditorPreset) {
        self.config.preset = preset;
        self.config.plugins = PluginFlags::for_preset(preset);
        if !self.config.plugins.has_sidebar() {
            self.sidebar_open = false;
        }
        if !self.config.plugins.grid_view {
            self.grid_view_open = false;
        }
        self.close_popups();
    }

    /// True if any floating selector/menu/editor is open over the canvas.
    pub fn has_open_popover(&self) -> bool {
        self.element_picker.is_some() || self.context_menu.is_some() || self.param_editor.is_some()
    }

    /// Close all floating popups (element picker, context menu, param editor).
    pub fn close_popups(&mut self) {
        self.element_picker = None;
        self.context_menu = None;
        self.param_editor = None;
    }

    /// Toggle between light and dark theme.
    pub fn toggle_theme(&mut self) {
        self.config.theme_mode = self.config.theme_mode.toggled();
    }

    /// Build [`CanvasRenderOptions`] from the current configuration.
    pub fn canvas_options(&self) -> CanvasRenderOptions {
        CanvasRenderOptions {
            theme_mode: self.config.theme_mode,
            color_mode: self.config.color_mode,
            show_params: self.config.show_params,
            show_labels: true,
            show_grid: self.config.show_grid,
            connection_style: self.config.connection_style,
            hovered_element_id: self.hovered_element_id.clone(),
            ..CanvasRenderOptions::default()
        }
    }

    /// Fit the circuit to the last known canvas size.
    pub fn fit_to_view(&mut self) {
        let w = f64::from(self.last_canvas_size.x.max(120.0));
        let h = f64::from(self.last_canvas_size.y.max(120.0));
        let graph = build_layout(self.editor.ast());
        let bounds = super::canvas::drawn_bounds(&graph, self.config.show_params);
        let mut vc = ViewportController::new(self.editor.viewport());
        vc.resize(w, h);
        vc.zoom_to_fit(bounds, w, h, 40.0);
        self.editor.set_viewport(vc.state());
    }

    /// Zoom around the canvas center by `factor`.
    pub fn zoom_by(&mut self, factor: f64) {
        let cx = f64::from(self.last_canvas_size.x.max(120.0)) * 0.5;
        let cy = f64::from(self.last_canvas_size.y.max(120.0)) * 0.5;
        let mut vc = ViewportController::new(self.editor.viewport());
        vc.zoom(factor, cx, cy);
        self.editor.set_viewport(vc.state());
    }

    /// Reset zoom to 100% and pan to origin.
    pub fn reset_zoom(&mut self) {
        let mut vc = ViewportController::new(self.editor.viewport());
        vc.reset();
        self.editor.set_viewport(vc.state());
    }

    /// Synchronize `dsl_draft` and inline parameter drafts from the editor's current AST.
    pub fn sync_dsl_draft(&mut self) {
        self.dsl_draft = self.editor.value();
        self.inline_params_target = None;
        self.sync_inline_params();
    }

    /// The parameters of the selected element as they are now.
    pub(crate) fn selected_params(&self) -> Option<Vec<f64>> {
        let selected = self.editor.selected_id()?;
        let elements = self.editor.ast().elements();
        elements
            .into_iter()
            .find(|element| element.name() == selected)?
            .params
            .clone()
    }

    /// Ensure `inline_params_drafts` matches the currently selected element.
    pub fn sync_inline_params(&mut self) {
        let selected = self.editor.selected_id().map(str::to_owned);
        if selected.is_some()
            && selected == self.inline_params_target
            && self.selected_params() == self.inline_params_seen
        {
            return;
        }
        self.inline_params_target = selected.clone();
        self.inline_params_seen = self.selected_params();
        self.inline_params_drafts.clear();
        self.inline_params_prefixes.clear();
        let Some(target_id) = selected else {
            return;
        };
        let Some(elem) = self.editor.ast().elements().into_iter().find(|e| e.name() == target_id) else {
            return;
        };
        let expected = elem.kind.n_params();
        for i in 0..expected {
            let spec = param_unit_spec(elem.kind, i);
            let raw = elem.params.as_ref().and_then(|p| p.get(i)).copied();
            if let Some(v) = raw {
                let (scaled, prefix) = split_value_and_prefix(v, &spec);
                self.inline_params_drafts.push(crate::units::mantissa_text(scaled));
                self.inline_params_prefixes.push(prefix);
            } else {
                self.inline_params_drafts.push(String::new());
                self.inline_params_prefixes
                    .push(spec.prefixes.first().copied().unwrap_or(SiPrefix::Base));
            }
        }
    }

    /// Open the inline parameter editor for `target_id` at `anchor`.
    pub fn open_param_editor(&mut self, target_id: &str, anchor: Pos2) {
        let Some(elem) = self.editor.ast().elements().into_iter().find(|e| e.name() == target_id) else {
            return;
        };
        let expected = elem.kind.n_params();
        let mut drafts = Vec::with_capacity(expected);
        for i in 0..expected {
            let val = elem
                .params
                .as_ref()
                .and_then(|p| p.get(i))
                .copied()
                .map(crate::js::number_to_string)
                .unwrap_or_default();
            drafts.push(val);
        }
        self.element_picker = None;
        self.context_menu = None;
        self.param_editor = Some(ParamEditorState {
            target_id: target_id.to_owned(),
            anchor,
            drafts,
            error: None,
        });
    }
}
