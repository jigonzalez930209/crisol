//! Editing, moving and selection commands of [`CircuitEditor`].

use super::*;

impl CircuitEditor {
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
        let new_ast = crate::editor::ops::insert_adjacent_to_parallel(&self.store.ast, branch_members, element, after);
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
        let reduced = crate::editor::ops::delete_element_recursive(&self.store.ast, source_id);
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
