//! Versioned application state that works without a window.
//!
//! Layouts, documents, the undo tree, the command journal, the workspace file, recovery
//! stashes, and session paths live here. The UI keeps the window adapters (close
//! requests, theme application) and re-exports these types through `crisol::app`
//! (CORE-DET-03/05, SWAP-01).
//!
//! ```
//! use crisol_core::state;
//! ```

pub mod close_guard;
pub mod documents;
pub mod history;
pub mod journal;
pub mod layout;
pub mod notebook;
pub mod project;
pub mod recovery;
pub mod session;
pub mod theme_state;

pub use crate::storage::SessionPaths;
pub use close_guard::CloseGuard;
pub use documents::{Document, Documents};
pub use history::{GroupId, History, HistoryError, HistoryNode, NodeId};
pub use journal::{CommandJournal, JournalEntry, JournalError, Macro, MacroLibrary};
pub use layout::{EditorGroup, EditorGroupId, FloatingPanel, Layout, LayoutNode, LayoutTab, SplitDirection};
pub use notebook::{Notebook, NotebookCell, NotebookError};
pub use project::{Project, ProjectDataset, ProjectError, ProjectScript, ProjectView};
#[cfg(feature = "threads")]
pub use recovery::recover;
pub use recovery::{HotExit, Recovery, RecoveryError, Stash, StashDocument};
pub use session::{SessionError, Workspace, WorkspaceDocument, WorkspacePanels, WorkspacePlotView};
pub use theme_state::ThemeState;
