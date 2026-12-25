//! The document store: commands, selection, viewport, metadata, and history (`createStore`).

use serde::{Deserialize, Serialize};

use super::ops::{delete_element_recursive, insert_element_into_series};
use crate::domain::{CircuitGridRow, CircuitNode, Diagnostic, EditableGraph, ElementKind, ViewMode, ViewportState};

/// Most undo steps kept.
pub const MAX_HISTORY: usize = 50;

/// Milliseconds since the Unix epoch (`Date.now()`).
pub fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        0.0
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
    }
}

/// Selected graph nodes, in selection order, and the focused one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionState {
    /// Selected graph node ids without duplicates.
    pub selected_node_ids: Vec<String>,
    /// The last id of the selecting command.
    pub focused_node_id: Option<String>,
}

/// One undo or redo step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// The AST before the change.
    pub ast: CircuitNode,
    /// The selection at that time.
    pub selection: Vec<String>,
    /// When it was recorded.
    pub timestamp: f64,
}

/// Undo and redo stacks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HistoryState {
    /// Oldest first.
    pub past: Vec<HistoryEntry>,
    /// Next redo first.
    pub future: Vec<HistoryEntry>,
}

/// Document settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentMetadata {
    /// Display name.
    pub name: String,
    /// Format version.
    pub version: u32,
    /// Creation time (ms).
    pub created_at: f64,
    /// Last structural change (ms).
    pub modified_at: f64,
    /// Show parameter values in labels and DSL.
    pub show_params: bool,
    /// Promote warnings to errors.
    pub strict: bool,
    /// Circuit or grid.
    pub view_mode: ViewMode,
}

impl Default for DocumentMetadata {
    fn default() -> Self {
        let now = now_ms();
        DocumentMetadata {
            name: "Untitled Circuit".to_owned(),
            version: 1,
            created_at: now,
            modified_at: now,
            show_params: true,
            strict: false,
            view_mode: ViewMode::Circuit,
        }
    }
}

/// A store command (`EditorCommand`).
#[derive(Clone, Debug, PartialEq)]
pub enum EditorCommand {
    /// Inserts a bare element into the root series (only `parent_id: None` is applied).
    InsertElement {
        /// Parent group; only the root is supported.
        parent_id: Option<String>,
        /// Element kind.
        kind: ElementKind,
        /// Index in the root series; negative appends.
        position: i64,
        /// Element id.
        element_id: u64,
        /// Parameter offset.
        param_offset: usize,
    },
    /// Deletes an element by name.
    DeleteNode {
        /// Element name.
        node_id: String,
    },
    /// Accepted and ignored: positions come from the layout.
    MoveNode {
        /// Node id.
        node_id: String,
        /// Delta x.
        delta_x: f64,
        /// Delta y.
        delta_y: f64,
    },
    /// Sets an element's parameters (not an undo step).
    UpdateParams {
        /// Element name.
        node_id: String,
        /// New values.
        params: Vec<f64>,
    },
    /// Shows or hides parameter values.
    ToggleParams(bool),
    /// Strict validation on or off.
    ToggleStrict(bool),
    /// Circuit or grid.
    SetViewMode(ViewMode),
    /// Replaces the catalog rows.
    SetGridRows(Vec<CircuitGridRow>),
    /// Selects graph nodes; the last is focused.
    SetSelection(Vec<String>),
    /// Replaces pan, zoom, and size.
    ViewportChange(ViewportState),
    /// Replaces the circuit (an undo step).
    LoadCircuit(CircuitNode),
    /// Accepted and ignored at store level.
    ImportDsl(String),
}

impl EditorCommand {
    /// The kebab-case command type.
    pub fn type_name(&self) -> &'static str {
        match self {
            EditorCommand::InsertElement { .. } => "insert-element",
            EditorCommand::DeleteNode { .. } => "delete-node",
            EditorCommand::MoveNode { .. } => "move-node",
            EditorCommand::UpdateParams { .. } => "update-params",
            EditorCommand::ToggleParams(_) => "toggle-params",
            EditorCommand::ToggleStrict(_) => "toggle-strict",
            EditorCommand::SetViewMode(_) => "set-view-mode",
            EditorCommand::SetGridRows(_) => "set-grid-rows",
            EditorCommand::SetSelection(_) => "set-selection",
            EditorCommand::ViewportChange(_) => "viewport-change",
            EditorCommand::LoadCircuit(_) => "load-circuit",
            EditorCommand::ImportDsl(_) => "import-dsl",
        }
    }
}

/// What a store change touched, in notification order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StoreEventType {
    /// The AST.
    AstChanged,
    /// The graph.
    GraphChanged,
    /// The selection.
    SelectionChanged,
    /// The viewport.
    ViewportChanged,
    /// The diagnostics.
    DiagnosticsChanged,
    /// Undo or redo stacks.
    HistoryChanged,
}

/// The whole document.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorStore {
    /// The circuit.
    pub ast: CircuitNode,
    /// A graph slot kept for compatibility; the editor lays out the AST on demand.
    pub graph: EditableGraph,
    /// Pan, zoom, and size.
    pub viewport: ViewportState,
    /// Selected graph nodes.
    pub selection: SelectionState,
    /// Undo and redo.
    pub history: HistoryState,
    /// Diagnostics slot.
    pub diagnostics: Vec<Diagnostic>,
    /// Settings.
    pub metadata: DocumentMetadata,
    /// Catalog rows.
    pub grid_rows: Vec<CircuitGridRow>,
}

impl Default for EditorStore {
    fn default() -> Self {
        EditorStore {
            ast: CircuitNode::element(ElementKind::Resistor, 0, 0),
            graph: EditableGraph::new(),
            viewport: ViewportState::default(),
            selection: SelectionState::default(),
            history: HistoryState::default(),
            diagnostics: Vec::new(),
            metadata: DocumentMetadata::default(),
            grid_rows: vec![CircuitGridRow {
                id: "row-0".to_owned(),
                dsl: "R0-p(R1,C1)".to_owned(),
                meta: None,
            }],
        }
    }
}

fn update_params(ast: &CircuitNode, name: &str, params: &[f64]) -> CircuitNode {
    match ast {
        CircuitNode::Element(e) if e.name() == name => {
            let mut e = e.clone();
            e.params = Some(params.to_vec());
            CircuitNode::Element(e)
        }
        CircuitNode::Element(_) => ast.clone(),
        CircuitNode::Series { children } => CircuitNode::Series {
            children: children.iter().map(|c| update_params(c, name, params)).collect(),
        },
        CircuitNode::Parallel { children } => CircuitNode::Parallel {
            children: children.iter().map(|c| update_params(c, name, params)).collect(),
        },
    }
}

impl EditorStore {
    /// A store with the default document (`R0`).
    pub fn new() -> Self {
        EditorStore::default()
    }

    pub(super) fn push_history(&mut self) {
        self.history.past.push(HistoryEntry {
            ast: self.ast.clone(),
            selection: self.selection.selected_node_ids.clone(),
            timestamp: now_ms(),
        });
        let excess = self.history.past.len().saturating_sub(MAX_HISTORY);
        self.history.past.drain(..excess);
        self.history.future.clear();
    }

    /// Applies a command and returns what changed, in notification order.
    pub fn dispatch(&mut self, command: &EditorCommand) -> Vec<StoreEventType> {
        use StoreEventType as E;
        match command {
            EditorCommand::InsertElement {
                parent_id,
                kind,
                position,
                element_id,
                param_offset,
            } => {
                let element = CircuitNode::element(*kind, *element_id, *param_offset);
                let ast = match (parent_id, &self.ast) {
                    (Some(_), _) => self.ast.clone(),
                    (None, CircuitNode::Series { children }) => {
                        let at = if *position >= 0 {
                            *position
                        } else {
                            i64::try_from(children.len()).unwrap_or(0)
                        };
                        insert_element_into_series(&self.ast, element, at)
                    }
                    (None, _) => CircuitNode::series(vec![self.ast.clone(), element]),
                };
                self.push_history();
                self.ast = ast;
                self.metadata.modified_at = now_ms();
                vec![E::AstChanged, E::HistoryChanged]
            }
            EditorCommand::DeleteNode { node_id } => {
                let ast = delete_element_recursive(&self.ast, node_id);
                self.push_history();
                self.ast = ast;
                self.selection = SelectionState::default();
                self.metadata.modified_at = now_ms();
                vec![E::AstChanged, E::SelectionChanged, E::HistoryChanged]
            }
            EditorCommand::LoadCircuit(ast) => {
                self.push_history();
                self.ast = ast.clone();
                self.selection = SelectionState::default();
                self.metadata.modified_at = now_ms();
                vec![E::AstChanged, E::SelectionChanged, E::HistoryChanged]
            }
            EditorCommand::ImportDsl(_) | EditorCommand::MoveNode { .. } => Vec::new(),
            EditorCommand::SetSelection(ids) => {
                let mut unique: Vec<String> = Vec::new();
                for id in ids {
                    if !unique.contains(id) {
                        unique.push(id.clone());
                    }
                }
                self.selection = SelectionState {
                    selected_node_ids: unique,
                    focused_node_id: ids.last().cloned(),
                };
                vec![E::SelectionChanged]
            }
            EditorCommand::ViewportChange(viewport) => {
                self.viewport = *viewport;
                vec![E::ViewportChanged]
            }
            EditorCommand::UpdateParams { node_id, params } => {
                self.ast = update_params(&self.ast, node_id, params);
                vec![E::AstChanged]
            }
            EditorCommand::ToggleParams(show) => {
                self.metadata.show_params = *show;
                Vec::new()
            }
            EditorCommand::ToggleStrict(strict) => {
                self.metadata.strict = *strict;
                Vec::new()
            }
            EditorCommand::SetViewMode(mode) => {
                self.metadata.view_mode = *mode;
                Vec::new()
            }
            EditorCommand::SetGridRows(rows) => {
                self.grid_rows = rows.clone();
                Vec::new()
            }
        }
    }

    /// Restores the previous AST (the selection is kept).
    pub fn undo(&mut self) -> Vec<StoreEventType> {
        let Some(entry) = self.history.past.pop() else {
            return Vec::new();
        };
        self.history.future.insert(
            0,
            HistoryEntry {
                ast: self.ast.clone(),
                selection: self.selection.selected_node_ids.clone(),
                timestamp: now_ms(),
            },
        );
        self.ast = entry.ast;
        vec![StoreEventType::AstChanged, StoreEventType::HistoryChanged]
    }

    /// Re-applies the next undone AST.
    pub fn redo(&mut self) -> Vec<StoreEventType> {
        if self.history.future.is_empty() {
            return Vec::new();
        }
        let entry = self.history.future.remove(0);
        self.history.past.push(HistoryEntry {
            ast: self.ast.clone(),
            selection: self.selection.selected_node_ids.clone(),
            timestamp: now_ms(),
        });
        self.ast = entry.ast;
        vec![StoreEventType::AstChanged, StoreEventType::HistoryChanged]
    }

    /// Whether an undo step exists.
    pub fn can_undo(&self) -> bool {
        !self.history.past.is_empty()
    }

    /// Whether a redo step exists.
    pub fn can_redo(&self) -> bool {
        !self.history.future.is_empty()
    }
}
