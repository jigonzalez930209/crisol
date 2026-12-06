//! Editor state without a UI: AST edits, the store, and the editor instance.

pub mod core;
pub mod ops;
pub mod store;

pub use self::core::{
    CircuitEditor, DEFAULT_HEIGHT, DEFAULT_WIDTH, EditorEvent, EditorOptions, InsertMode, RelativePosition,
    SelectionPayload, ValidationPayload,
};
pub use ops::{ParentContext, ParentType};
pub use store::{
    DocumentMetadata, EditorCommand, EditorStore, HistoryEntry, HistoryState, SelectionState, StoreEventType,
};
