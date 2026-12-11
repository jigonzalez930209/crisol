//! The Crisol UI kit: themes, style tokens, icon caches, fonts, localization, the base
//! components, and the widget functions the workbench composes.
//!
//! Nothing here knows about the plot, the viewer, the commands, or the application, so
//! the kit is the shared layer under `crisol-plot` and `crisol-viewer`. The `crisol`
//! crate re-exports every public path.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod components;
pub mod foundation;
pub mod status;
#[cfg(feature = "svg-tree")]
#[cfg_attr(docsrs, doc(cfg(feature = "svg-tree")))]
pub mod svg;
pub mod tabs;
pub mod widgets;

pub use foundation::icons::{FULL_UV, Icons, icon_pixels, pixel_rect};
#[cfg(feature = "material-icons")]
pub use foundation::material::MaterialIcons;
pub use foundation::{fonts, localization, metrics, style, theme};
pub use localization::{LocalizationState, Localizer};

pub use components::style::{ButtonVariant, IconButtonSize, Size, Tone};
pub use components::{Component, IconComponent};
pub use status::{
    StatusItem, editor_scroll_style, ellipsize_start, show_empty_state, show_status_bar, with_editor_scrollbars,
};
pub use tabs::{TabEvent, TabIcon, TabItem, show_tab_strip};
pub use widgets::buttons::{
    IconState, Segment, action_button, menu_tool_button, segmented, small_button, tool_button, tool_button_response,
};
pub use widgets::controls::{
    close_glyph, combo, compact_menu, menu_button, menu_item, menu_toggle, numeric_stepper, primary_button,
    secondary_button, switch, text_field,
};
pub use widgets::dialogs::{
    ConfirmPrompt, NamePrompt, PromptAction, banner, dialog_footer, dialog_frame, dialog_header, popover_frame,
    show_choice_window, show_confirm_prompt, show_name_prompt, show_popover, show_progress,
};
pub use widgets::keyboard_menu::{KeyboardMenuState, MenuEntry, MenuGroup, open_from_keyboard, show_keyboard_menu};
pub use widgets::palette::{
    PaletteFeed, PaletteItem, PaletteLabels, PaletteMode, PaletteState, filter as filter_palette, fuzzy_filter,
    show_palette,
};
pub use widgets::settings::{SettingsDialog, settings_row, settings_section, settings_switch, show_settings_dialog};
pub use widgets::tree::{RowIcon, TreeEvent, TreeNode, TreeState, TreeView, section_header, show_tree};

pub use egui;
pub use theme::{Theme, ThemeId, ThemeMode};
