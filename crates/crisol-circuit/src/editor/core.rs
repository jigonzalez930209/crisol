//! The editor instance (`createEditor`): a store, the parser adapter, the element
//! selection, and an event stream.
//!
//! Events are queued in the order the reference emits them; read them with
//! [`CircuitEditor::drain_events`] or receive them in handlers added with
//! [`CircuitEditor::on`].

use std::collections::HashSet;

use super::ops::{
    ParentContext, add_parallel_to_target, change_element_kind, collect_element_ids, compute_next_param_offset,
    default_params_for_kind, delete_element_recursive, generate_next_element_id, get_element_context,
    insert_after_target, insert_before_target, insert_element_into_parallel, insert_element_into_series,
    move_element_left, move_element_right, wrap_in_parallel, wrap_in_series,
};
use super::store::{EditorCommand, EditorStore, SelectionState, StoreEventType};
use crate::domain::{
    CircuitElement, CircuitGridRow, CircuitNode, ElementKind, ValidationResult, ViewMode, ViewportState,
};
use crate::layout::build_layout;
use crate::parser::{
    AstDiagnostics, CircuitParserAdapter, DslError, SerializeOptions, StrictOptions, assign_param_offsets,
    build_ast_diagnostics, serialize_with, validate,
};
use crate::render::{
    RenderTheme, SvgRenderOptions, build_circuit_layers, build_editor_svg_shell, collect_invalid_element_ids,
};

/// Default canvas width.
pub const DEFAULT_WIDTH: f64 = 800.0;
/// Default canvas height.
pub const DEFAULT_HEIGHT: f64 = 600.0;

/// Where a new element goes when nothing is selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InsertMode {
    /// Appended in series.
    #[default]
    Series,
    /// Added as a parallel branch.
    Parallel,
}

/// Position of an inserted element relative to a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelativePosition {
    /// Before it in its series.
    Before,
    /// After it in its series.
    After,
    /// In parallel with it.
    Parallel,
}

/// A selection change: the store's node selection, or the editor's element selection.
#[derive(Clone, Debug, PartialEq)]
pub enum SelectionPayload {
    /// From the store (graph node ids).
    Nodes(SelectionState),
    /// From `select`, `deselect`, or a kind change (an element name or none).
    Element(Option<String>),
}

/// A validation report.
#[derive(Clone, Debug, PartialEq)]
pub enum ValidationPayload {
    /// Validation issues only.
    Result(ValidationResult),
    /// Issues plus missing parameters, with diagnostics.
    Diagnostics(AstDiagnostics),
}

/// An editor event (`EditorEvent`).
#[derive(Clone, Debug, PartialEq)]
pub enum EditorEvent {
    /// The editor was mounted.
    Mount,
    /// The circuit changed.
    AstChanged(CircuitNode),
    /// The selection changed.
    SelectionChanged(SelectionPayload),
    /// The viewport changed.
    ViewportChanged(ViewportState),
    /// The canvas should repaint (its SVG is [`CircuitEditor::render`], or empty in grid mode).
    Render,
    /// A command was dispatched through [`CircuitEditor::dispatch`].
    Command(EditorCommand),
    /// A DSL string did not parse.
    Error(DslError),
    /// A validation report.
    Validation(ValidationPayload),
}

impl EditorEvent {
    /// The kebab-case event type.
    pub fn type_name(&self) -> &'static str {
        match self {
            EditorEvent::Mount => "mount",
            EditorEvent::AstChanged(_) => "ast-changed",
            EditorEvent::SelectionChanged(_) => "selection-changed",
            EditorEvent::ViewportChanged(_) => "viewport-changed",
            EditorEvent::Render => "render",
            EditorEvent::Command(_) => "command",
            EditorEvent::Error(_) => "error",
            EditorEvent::Validation(_) => "validation",
        }
    }
}

/// Options applied when mounting (`EditorOptions`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorOptions {
    /// The initial circuit.
    pub initial_dsl: Option<String>,
    /// Canvas width.
    pub width: Option<f64>,
    /// Canvas height.
    pub height: Option<f64>,
    /// Strict validation.
    pub strict: Option<bool>,
    /// Circuit or grid.
    pub view_mode: Option<ViewMode>,
    /// Initial catalog rows.
    pub initial_grid_rows: Option<Vec<CircuitGridRow>>,
}

type Handler = Box<dyn FnMut(&EditorEvent)>;

/// The editor state and API, without a UI.
pub struct CircuitEditor {
    adapter: CircuitParserAdapter,
    store: EditorStore,
    insert_mode: InsertMode,
    selected_element_id: Option<String>,
    mounted: bool,
    events: Vec<EditorEvent>,
    handlers: Vec<(u64, Handler)>,
    next_handler: u64,
    plugin_events: Vec<ViewMode>,
}

impl Default for CircuitEditor {
    fn default() -> Self {
        CircuitEditor::new(StrictOptions::default())
    }
}

impl std::fmt::Debug for CircuitEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CircuitEditor")
            .field("store", &self.store)
            .field("insert_mode", &self.insert_mode)
            .field("selected_element_id", &self.selected_element_id)
            .finish_non_exhaustive()
    }
}

impl CircuitEditor {
    /// An editor holding `R0`.
    pub fn new(strict: StrictOptions) -> Self {
        CircuitEditor {
            adapter: CircuitParserAdapter::new(strict),
            store: EditorStore::new(),
            insert_mode: InsertMode::Series,
            selected_element_id: None,
            mounted: false,
            events: Vec::new(),
            handlers: Vec::new(),
            next_handler: 0,
            plugin_events: Vec::new(),
        }
    }

    fn emit(&mut self, event: EditorEvent) {
        for (_, handler) in &mut self.handlers {
            handler(&event);
        }
        self.events.push(event);
    }

    /// Calls `handler` for every later event. Returns an id for [`CircuitEditor::off`].
    pub fn on(&mut self, handler: impl FnMut(&EditorEvent) + 'static) -> u64 {
        self.next_handler += 1;
        self.handlers.push((self.next_handler, Box::new(handler)));
        self.next_handler
    }

    /// Removes a handler.
    pub fn off(&mut self, id: u64) {
        self.handlers.retain(|(h, _)| *h != id);
    }

    /// Takes the queued events.
    pub fn drain_events(&mut self) -> Vec<EditorEvent> {
        std::mem::take(&mut self.events)
    }

    /// Takes the view-mode changes announced to plugins.
    pub fn drain_view_mode_changes(&mut self) -> Vec<ViewMode> {
        std::mem::take(&mut self.plugin_events)
    }

    /// Store notifications, as the mounted reference editor relays them.
    fn relay(&mut self, changes: Vec<StoreEventType>) {
        if !self.mounted {
            return;
        }
        for change in changes {
            match change {
                StoreEventType::AstChanged => {
                    self.emit(EditorEvent::AstChanged(self.store.ast.clone()));
                    let result = validate(&self.store.ast);
                    self.emit(EditorEvent::Validation(ValidationPayload::Result(result)));
                    self.emit(EditorEvent::Render);
                }
                StoreEventType::SelectionChanged => {
                    self.emit(EditorEvent::SelectionChanged(SelectionPayload::Nodes(
                        self.store.selection.clone(),
                    )));
                    self.emit(EditorEvent::Render);
                }
                StoreEventType::ViewportChanged => {
                    self.emit(EditorEvent::ViewportChanged(self.store.viewport));
                    self.emit(EditorEvent::Render);
                }
                _ => {}
            }
        }
    }

    fn store_dispatch(&mut self, command: &EditorCommand) {
        let changes = self.store.dispatch(command);
        self.relay(changes);
    }

    fn load_ast(&mut self, ast: &CircuitNode) {
        let normalized = assign_param_offsets(ast);
        self.store_dispatch(&EditorCommand::LoadCircuit(normalized));
    }

    fn make_new_element(&self, kind: ElementKind) -> CircuitNode {
        let ast = &self.store.ast;
        let mut element = CircuitElement::new(
            kind,
            generate_next_element_id(ast, kind),
            compute_next_param_offset(ast),
        );
        element.params = Some(default_params_for_kind(kind));
        CircuitNode::Element(element)
    }

    /// Applies mount options and starts relaying store events.
    pub fn mount(&mut self, options: &EditorOptions) {
        // An empty string is skipped, as JavaScript truthiness does.
        if let Some(dsl) = options.initial_dsl.as_deref().filter(|d| !d.is_empty()) {
            match self.adapter.parse(dsl) {
                Err(failure) => {
                    self.emit(EditorEvent::Error(failure.error));
                    if self.adapter.options().block_invalid_set_value {
                        return;
                    }
                }
                Ok(output) => self.load_ast(&output.ast),
            }
        }
        if let Some(strict) = options.strict {
            self.store_dispatch(&EditorCommand::ToggleStrict(strict));
            let mut adapter_options = self.adapter.options();
            adapter_options.strict = strict;
            self.adapter.set_options(adapter_options);
        }
        if let Some(mode) = options.view_mode {
            self.store_dispatch(&EditorCommand::SetViewMode(mode));
        }
        if let Some(rows) = &options.initial_grid_rows {
            self.store_dispatch(&EditorCommand::SetGridRows(rows.clone()));
        }
        if options.width.is_some() || options.height.is_some() {
            self.store_dispatch(&EditorCommand::ViewportChange(ViewportState {
                pan_x: 0.0,
                pan_y: 0.0,
                zoom: 1.0,
                width: options.width.unwrap_or(DEFAULT_WIDTH),
                height: options.height.unwrap_or(DEFAULT_HEIGHT),
            }));
        }
        self.mounted = true;
        self.emit(EditorEvent::Render);
        self.emit(EditorEvent::Mount);
    }

    /// Stops relaying events and drops every handler.
    pub fn destroy(&mut self) {
        self.mounted = false;
        self.handlers.clear();
        self.events.clear();
    }

    /// Whether the editor is mounted.
    pub fn is_mounted(&self) -> bool {
        self.mounted
    }

    /// The store.
    pub fn store(&self) -> &EditorStore {
        &self.store
    }

    /// The circuit.
    pub fn ast(&self) -> &CircuitNode {
        &self.store.ast
    }

    /// The DSL, with parameters when they are shown.
    pub fn value(&self) -> String {
        serialize_with(
            &self.store.ast,
            SerializeOptions {
                show_params: self.store.metadata.show_params,
                ..SerializeOptions::default()
            },
        )
    }

    /// Parses and loads a DSL string; a parse error is reported as an event.
    pub fn set_value(&mut self, dsl: &str) {
        match self.adapter.parse(dsl) {
            Err(failure) => self.emit(EditorEvent::Error(failure.error)),
            Ok(output) => {
                self.load_ast(&output.ast);
                let diagnostics = build_ast_diagnostics(&self.store.ast, None);
                self.emit(EditorEvent::Validation(ValidationPayload::Diagnostics(diagnostics)));
            }
        }
    }

    /// Whether parameter values are shown.
    pub fn show_params(&self) -> bool {
        self.store.metadata.show_params
    }

    /// Shows or hides parameter values.
    pub fn set_show_params(&mut self, show: bool) {
        self.store_dispatch(&EditorCommand::ToggleParams(show));
    }

    /// Sets an element's parameters.
    pub fn update_params(&mut self, target: &str, params: &[f64]) {
        self.store_dispatch(&EditorCommand::UpdateParams {
            node_id: target.to_owned(),
            params: params.to_vec(),
        });
    }

    /// Applies a store command and reports it.
    pub fn dispatch(&mut self, command: EditorCommand) {
        self.store_dispatch(&command);
        self.emit(EditorEvent::Command(command));
    }

    /// Undoes the last structural change.
    pub fn undo(&mut self) {
        let changes = self.store.undo();
        self.relay(changes);
    }

    /// Redoes the last undone change.
    pub fn redo(&mut self) {
        let changes = self.store.redo();
        self.relay(changes);
    }

    /// Whether an undo step exists.
    pub fn can_undo(&self) -> bool {
        self.store.can_undo()
    }

    /// Whether a redo step exists.
    pub fn can_redo(&self) -> bool {
        self.store.can_redo()
    }

    /// The editor SVG: the shell with the current layers (`render`).
    pub fn render(&self) -> String {
        let doc = &self.store;
        let width = if doc.viewport.width > 0.0 {
            doc.viewport.width
        } else {
            DEFAULT_WIDTH
        };
        let height = if doc.viewport.height > 0.0 {
            doc.viewport.height
        } else {
            DEFAULT_HEIGHT
        };
        let graph = build_layout(&doc.ast);
        let has_errors = build_ast_diagnostics(&doc.ast, None).has_errors;
        let layers = build_circuit_layers(
            &graph,
            &SvgRenderOptions {
                show_params: doc.metadata.show_params,
                selected_node_ids: doc.selection.selected_node_ids.iter().cloned().collect(),
                invalid_element_ids: if has_errors {
                    collect_invalid_element_ids(&doc.ast, None)
                } else {
                    HashSet::new()
                },
                ..SvgRenderOptions::default()
            },
        );
        build_editor_svg_shell(width, height, &RenderTheme::default_theme())
            .replacen(
                "<g id=\"connections\"></g>",
                &format!("<g id=\"connections\">{}</g>", layers.connections),
                1,
            )
            .replacen(
                "<g id=\"nodes\"></g>",
                &format!("<g id=\"nodes\">{}</g>", layers.nodes),
                1,
            )
    }

    /// Inserts a new element after the selected element (or in parallel with it), or into
    /// the root when nothing is selected.
    pub fn insert_element(&mut self, kind: ElementKind, mode: Option<InsertMode>) {
        let element = self.make_new_element(kind);
        let mode = mode.unwrap_or(self.insert_mode);
        let ast = &self.store.ast;
        let new_ast = match (&self.selected_element_id, mode) {
            (Some(target), InsertMode::Parallel) => add_parallel_to_target(ast, target, element),
            (Some(target), InsertMode::Series) => insert_after_target(ast, target, element),
            (None, InsertMode::Parallel) => insert_element_into_parallel(ast, element),
            (None, InsertMode::Series) => insert_element_into_series(ast, element, -1),
        };
        self.load_ast(&new_ast);
    }

    /// Deletes an element by name.
    pub fn delete_element(&mut self, target: &str) {
        let new_ast = delete_element_recursive(&self.store.ast, target);
        if self.selected_element_id.as_deref() == Some(target) {
            self.selected_element_id = None;
        }
        self.load_ast(&new_ast);
    }

    /// Wraps the target in parallel with a new element.
    pub fn wrap_in_parallel(&mut self, target: &str, kind: ElementKind) {
        let element = self.make_new_element(kind);
        let new_ast = wrap_in_parallel(&self.store.ast, target, element);
        self.load_ast(&new_ast);
    }

    /// Wraps the target in series with a new element after (or before) it.
    pub fn wrap_in_series(&mut self, target: &str, kind: ElementKind, after: bool) {
        let element = self.make_new_element(kind);
        let new_ast = wrap_in_series(&self.store.ast, target, element, after);
        self.load_ast(&new_ast);
    }

    /// The insert mode.
    pub fn insert_mode(&self) -> InsertMode {
        self.insert_mode
    }

    /// Sets the insert mode.
    pub fn set_insert_mode(&mut self, mode: InsertMode) {
        self.insert_mode = mode;
    }

    /// Validation with missing parameters.
    pub fn validation(&self) -> AstDiagnostics {
        build_ast_diagnostics(&self.store.ast, None)
    }

    /// Element names in parse order.
    pub fn element_ids(&self) -> Vec<String> {
        collect_element_ids(&self.store.ast)
    }

    /// Inserts a new element before, after, or in parallel with the target.
    pub fn insert_relative(&mut self, target: &str, kind: ElementKind, position: RelativePosition) {
        let element = self.make_new_element(kind);
        let ast = &self.store.ast;
        let new_ast = match position {
            RelativePosition::Before => insert_before_target(ast, target, element),
            RelativePosition::After => insert_after_target(ast, target, element),
            RelativePosition::Parallel => add_parallel_to_target(ast, target, element),
        };
        self.load_ast(&new_ast);
    }

    /// Inserts a new element in series before (`after = false`) or after (`after = true`)
    /// the parallel group containing `branch_members`.
    pub fn insert_adjacent_to_parallel(&mut self, branch_members: &[String], kind: ElementKind, after: bool) {
        let element = self.make_new_element(kind);
        let new_ast = super::ops::insert_adjacent_to_parallel(&self.store.ast, branch_members, element, after);
        self.load_ast(&new_ast);
    }

    /// Moves an existing element `source_id` to `before`, `after`, or `in parallel` with `target_id`.
    pub fn move_element_relative(&mut self, source_id: &str, target_id: &str, position: RelativePosition) {
        if source_id == target_id {
            return;
        }
        let Some(source_elem) = self
            .store
            .ast
            .elements()
            .into_iter()
            .find(|e| e.name() == source_id)
            .cloned()
        else {
            return;
        };
        if !self.element_ids().iter().any(|id| id == target_id) {
            return;
        }
        let reduced = super::ops::delete_element_recursive(&self.store.ast, source_id);
        if !collect_element_ids(&reduced).iter().any(|id| id == target_id) {
            return;
        }
        let moved_node = CircuitNode::Element(source_elem);
        let new_ast = match position {
            RelativePosition::Before => insert_before_target(&reduced, target_id, moved_node),
            RelativePosition::After => insert_after_target(&reduced, target_id, moved_node),
            RelativePosition::Parallel => add_parallel_to_target(&reduced, target_id, moved_node),
        };
        self.load_ast(&new_ast);
        self.select(source_id);
    }

    /// Moves the target left in its series.
    pub fn move_left(&mut self, target: &str) {
        let new_ast = move_element_left(&self.store.ast, target);
        self.load_ast(&new_ast);
    }

    /// Moves the target right in its series.
    pub fn move_right(&mut self, target: &str) {
        let new_ast = move_element_right(&self.store.ast, target);
        self.load_ast(&new_ast);
    }

    /// Changes an element's kind and selects it under its new name.
    pub fn change_element_kind(&mut self, target: &str, kind: ElementKind) {
        let (new_ast, new_id) = change_element_kind(&self.store.ast, target, kind);
        self.load_ast(&new_ast);
        self.selected_element_id = Some(new_id.clone());
        self.emit(EditorEvent::SelectionChanged(SelectionPayload::Element(Some(new_id))));
    }

    /// The target's position in its parent.
    pub fn context(&self, target: &str) -> ParentContext {
        get_element_context(&self.store.ast, target)
    }

    /// Selects an element by name.
    pub fn select(&mut self, element_id: &str) {
        self.selected_element_id = Some(element_id.to_owned());
        self.emit(EditorEvent::SelectionChanged(SelectionPayload::Element(Some(
            element_id.to_owned(),
        ))));
    }

    /// Clears the element selection.
    pub fn deselect(&mut self) {
        self.selected_element_id = None;
        self.emit(EditorEvent::SelectionChanged(SelectionPayload::Element(None)));
    }

    /// The selected element.
    pub fn selected_id(&self) -> Option<&str> {
        self.selected_element_id.as_deref()
    }

    /// Whether strict validation is on.
    pub fn strict(&self) -> bool {
        self.store.metadata.strict
    }

    /// Turns strict validation on or off and reports the new validation.
    pub fn set_strict(&mut self, strict: bool) {
        let mut options = self.adapter.options();
        options.strict = strict;
        self.adapter.set_options(options);
        self.store_dispatch(&EditorCommand::ToggleStrict(strict));
        let result = self.adapter.validate(&self.store.ast);
        self.emit(EditorEvent::Validation(ValidationPayload::Result(result)));
    }

    /// Circuit or grid.
    pub fn view_mode(&self) -> ViewMode {
        self.store.metadata.view_mode
    }

    /// Switches between circuit and grid.
    pub fn set_view_mode(&mut self, mode: ViewMode) {
        self.store_dispatch(&EditorCommand::SetViewMode(mode));
        self.plugin_events.push(mode);
        if self.mounted {
            self.emit(EditorEvent::Render);
        }
    }

    /// The catalog rows.
    pub fn grid_rows(&self) -> &[CircuitGridRow] {
        &self.store.grid_rows
    }

    /// Replaces the catalog rows.
    pub fn set_grid_rows(&mut self, rows: Vec<CircuitGridRow>) {
        self.store_dispatch(&EditorCommand::SetGridRows(rows));
    }

    /// The viewport.
    pub fn viewport(&self) -> ViewportState {
        self.store.viewport
    }

    /// Replaces the viewport.
    pub fn set_viewport(&mut self, viewport: ViewportState) {
        self.store_dispatch(&EditorCommand::ViewportChange(viewport));
    }
}
