#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

//! The public paths of Crisol 0.1.3 still resolve (CORE-DEP-05, SWAP-01).
//!
//! The list is intentionally written as one `use` per path; a rename in the core that
//! is not re-exported fails this test at compile time.

#![allow(unused_imports)]

use crisol::app::{CloseGuard, Documents, Keymap, ThemeState};
use crisol::commands::{
    ArgKind, ArgSchema, BindingError, Command, CommandId, CommandRegistry, CommandState, DIALOG_OPEN, DIRTY,
    EDITOR_FOCUS, HAS_SELECTION, KeyChord, KeySequence, Keybindings, KeybindingsEditorState, PALETTE_OPEN, READ_ONLY,
    When, WhenContext,
};
use crisol::core::color::Rgba;
use crisol::core::data::{CellValue, Column, ColumnType, ColumnValues, DataValue, Dataset, MemorySource, Query};
use crisol::core::locale::{LocalizationState, Localizer};
use crisol::core::metrics as core_metrics;
use crisol::core::storage::{SessionPaths, StorageError, atomic_write};
use crisol::core::theme as core_theme;
use crisol::data::{
    CellValue as UiCellValue, Column as UiColumn, ColumnSchema, ColumnType as UiColumnType, CsvOptions, CsvSource,
    DataError, DataSource, DataValue as UiDataValue, Dataset as UiDataset, LinkHub, LinkMode, LinkSelection,
    MAX_FILE_BYTES, MemorySource as UiMemorySource, Query as UiQuery, RingBuffer, StreamMode, StreamingSeries, Trigger,
    read_limited,
};
use crisol::localization::{LocalizationError, Localizer as UiLocalizer};
use crisol::metrics::{
    ACTION_BUTTON, CHEVRON_SIZE, CONTROL_HEIGHT, ICON_LARGE, ICON_MEDIUM, ICON_SMALL, LIST_ROW_HEIGHT, MENU_ROW_HEIGHT,
    RESIZE_EDGE, SIDEBAR_WIDTH, SMALL_BUTTON, STATUS_HEIGHT, TAB_HEIGHT, TAB_STRIP_PADDING, TITLE_HEIGHT, TOOL_BUTTON,
    TREE_INDENT, TREE_ROW_HEIGHT, WINDOW_BUTTON_HEIGHT, WINDOW_BUTTON_WIDTH,
};
use crisol::theme::{Theme, ThemeId, ThemeMode};
use crisol::{LocalizationState as RootLocalizationState, Localizer as RootLocalizer, Theme as RootTheme};

// spec: CORE-DEP-05, SWAP-01
#[test]
fn the_core_and_the_ui_paths_are_the_same_types() {
    let data: UiDataset = UiDataset::new();
    let core_data: crisol::core::data::Dataset = data.clone();
    assert_eq!(core_data, data);

    let id: ThemeId = ThemeId::GithubLight;
    assert_eq!(id.as_setting(), "github-light");
    let ui_theme = Theme::for_id(id);
    let core_theme = ui_theme.to_core();
    assert_eq!(Theme::from_core(core_theme), ui_theme);

    assert_eq!(ICON_SMALL, core_metrics::ICON_SMALL);
    assert_eq!(TITLE_HEIGHT, core_metrics::TITLE_HEIGHT);

    let localizer = Localizer::builtin("en");
    assert_eq!(localizer.text("app.save"), "Save");
    assert_eq!(crisol::core::locale::Localizer::builtin("en").text("app.save"), "Save");

    assert_eq!(Rgba::from_rgb(1, 2, 3).to_array(), [1, 2, 3, 255]);
}

#[test]
fn the_core_facade_exposes_every_subsystem() {
    let _: core_theme::Theme = core_theme::Theme::light();
    let _: core_theme::ThemeId = core_theme::ThemeId::Dracula;
    let _: core_theme::ThemeMode = core_theme::ThemeMode::Dark;
    let _ = core_metrics::round_to_pixels(1.4, 1.0);
    let _ = SessionPaths::new("/tmp/session");
    let _: Option<StorageError> = None;
    let _ = core_theme::contrast_ratio;
    let _ = atomic_write;
}
