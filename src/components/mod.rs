//! A shadcn-style component layer over the workbench primitives.
//!
//! The crate root keeps the original function API. This module adds builders with
//! shared [`Size`], [`ButtonVariant`], [`Tone`], and state handling, so an application
//! can read like a component tree:
//!
//! ```
//! use crisol::components::{Button, TextField, prelude::*};
//! use crisol::egui;
//!
//! # let ctx = egui::Context::default();
//! # let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
//! let mut name = String::new();
//! TextField::new(&mut name).label("Name").width(240.0).show(ui);
//! if Button::new("Save").variant(ButtonVariant::Primary).show(ui).clicked() {
//!     // Reactivity stays immediate: the state above is the source of truth.
//! }
//! # });
//! # output.textures_delta.clear();
//! ```
//!
//! Components never own application state. Interactive components take `&mut` state and
//! return the change in the same frame (`bool`, `Option<T>`, or `egui::Response`); the
//! caller owns the model. This is the shadcn composition model adapted to egui's
//! immediate mode: variants and tokens are shared, but state is passed in, not hidden
//! in a component tree.
//!
//! Composite blocks (`TabStrip`, `CommandPalette`, `Tree`, `Settings`, `Split`,
//! `Banner`, dialogs) wrap the existing shell functions and are reachable through
//! [`blocks`] or the crate root.
//!
//! See `docs/COMPONENTS.md` for the full table and authoring rules, and run
//! `cargo run --example catalog` for the live catalog.

mod activity_bar;
mod agent;
pub mod blocks;
mod data_grid;
mod icon_grid;
mod icon_preview;
mod nav;
mod palette;
#[cfg(feature = "plot")]
pub mod plot;
mod tree;
#[cfg(feature = "viewer")]
pub mod viewer;

#[cfg(feature = "viewer")]
pub use viewer::{
    Cell, CellKind, Document, FileFormat, FileViewer, LogLevel, Sheet, Table, TextFile, ViewerError, ViewerEvent,
    ViewerFile, ViewerKind, ViewerRegistry, Workbook,
};

pub use activity_bar::{ActivityBar, ActivityBarItem};
pub use agent::{AgentAction, AgentPanelState, AgentRole, ChatMessage, ToolCall, ToolCallState, show_agent_panel};
pub use blocks::*;
#[doc(inline)]
pub use crisol_ui_kit::components::{
    Badge, Banner, Button, ButtonVariant, Card, Checkbox, CloseButton, Component, ConfirmDialog, Dialog, IconButton,
    IconButtonSize, IconComponent, Label, Menu, MenuButton, MenuIconButton, MenuItem, MenuToggle, NameDialog,
    Orientation, Popover, ProgressDialog, PromptAction, SegmentedControl, Select, Separator, Size, StatusBar, Stepper,
    Switch, TabEvent, TabIcon, TabItem, TabStrip, TextArea, TextField, Toast, ToastEvent, ToastId, ToastKind,
    ToastPosition, Toasts, Tone,
};
pub use data_grid::{DataGrid, DataGridEvent, DataGridState, SortDirection};
pub use icon_grid::{IconGrid, IconLayout, IconSize};
pub use icon_preview::IconPreview;
pub use nav::NavTab;
pub use palette::{CommandPalette, PaletteFeed, PaletteItem, PaletteLabels, PaletteMode, PaletteState};
pub use tree::{RowIcon, Tree, TreeEvent, TreeNode, TreeState};

/// The names most applications import.
pub mod prelude {
    pub use super::{
        ActivityBar, ActivityBarItem, AgentAction, AgentPanelState, AgentRole, ChatMessage, CommandPalette, DataGrid,
        DataGridEvent, DataGridState, IconGrid, IconLayout, IconPreview, IconSize, NavTab, PaletteItem, PaletteLabels,
        PaletteState, RowIcon, ToolCall, ToolCallState, Tree, TreeEvent, TreeNode, TreeState, show_agent_panel,
    };
    #[cfg(feature = "viewer")]
    pub use super::{
        Cell, CellKind, Document, FileFormat, FileViewer, LogLevel, Sheet, Table, TextFile, ViewerError, ViewerEvent,
        ViewerFile, ViewerKind, ViewerRegistry, Workbook,
    };
    pub use crisol_ui_kit::components::prelude::*;
}
