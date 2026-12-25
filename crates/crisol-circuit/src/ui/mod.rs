//! `egui` canvas, symbols, palette, interaction plugins, DSL editor widget, and catalog grid.

pub mod canvas;
pub mod dsl_editor;
pub mod editor_widget;
pub mod grid_view;
pub mod palette;
pub mod plugins;
pub mod popovers;
pub mod sidebar;
pub mod symbols;
pub mod toolbar;

pub use canvas::{
    CanvasOutput, CanvasRenderOptions, ConnectionHover, ElementDragPreview, drawn_bounds, drop_target_at_pointer,
    hit_test_element, paint_circuit_canvas, screen_to_world, world_to_screen,
};
pub use dsl_editor::{DslEditorMode, DslEditorState, build_dsl_layout_job, show_dsl_editor};
pub use grid_view::{CircuitGridState, show_circuit_grid};
pub use palette::{UiPalette, parse_css_color};
pub use plugins::{
    CircuitEditorUi, ContextMenuState, EditorPreset, EditorUiConfig, ElementPickerState, FileExportCallback,
    ParamEditorState, PickerTargetMode, PluginFlags, SidebarTab,
};
pub use symbols::{
    SYMBOL_BOX_HEIGHT, SYMBOL_BOX_WIDTH, paint_element_icon, paint_element_symbol, paint_junction_dot,
    paint_parallel_icon, paint_parallel_symbol, paint_series_icon, paint_series_symbol,
};
