//! The versioned application specification and its JSON Schema.
//!
//! ```
//! use crisol_core::spec;
//! ```

pub mod patch;
pub use patch::{Patch, PatchError};

use std::collections::BTreeMap;

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The specification version understood by this host.
/// # Example
///
/// ```
/// use crisol_core::spec::SPEC_VERSION;
/// ```
pub const SPEC_VERSION: u32 = 1;

/// A complete application description.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::HostSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "A complete application description."))]
pub struct HostSpec {
    /// Specification version. A host rejects a newer version.
    pub version: u32,
    /// Window title and size.
    pub window: WindowSpec,
    /// Theme and motion preferences.
    pub theme: ThemeSpec,
    /// Commands, their shortcuts, and contexts.
    pub commands: Vec<CommandSpec>,
    /// Top-level menus.
    pub menus: Vec<MenuSpec>,
    /// Explorer tree.
    pub explorer: Vec<TreeSpec>,
    /// Editor groups and tabs.
    pub layout: LayoutSpec,
    /// Which side and bottom panels are visible.
    pub panels: PanelsSpec,
    /// Status bar items.
    pub status: StatusSpec,
    /// The content widget tree.
    pub widgets: Vec<WidgetSpec>,
    /// Dialogs declared by the spec.
    pub dialogs: Vec<DialogSpec>,
    /// Toasts queued on startup.
    pub toasts: Vec<ToastSpec>,
    /// Extra application metadata.
    pub metadata: BTreeMap<String, String>,
}

impl Default for HostSpec {
    fn default() -> Self {
        Self {
            version: SPEC_VERSION,
            window: WindowSpec::default(),
            theme: ThemeSpec::default(),
            commands: Vec::new(),
            menus: Vec::new(),
            explorer: Vec::new(),
            layout: LayoutSpec::default(),
            panels: PanelsSpec::default(),
            status: StatusSpec::default(),
            widgets: vec![WidgetSpec::Label {
                text: "Hello from crisol-host".to_owned(),
                size: 13.0,
                tone: "default".to_owned(),
                strong: false,
            }],
            dialogs: Vec::new(),
            toasts: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }
}

impl HostSpec {
    /// The JSON Schema (draft 7) generated from these Rust types.
    #[cfg(feature = "schema")]
    pub fn schema() -> serde_json::Value {
        schemars::generate::SchemaSettings::draft07()
            .into_generator()
            .into_root_schema_for::<HostSpec>()
            .to_value()
    }

    /// Parse a spec, rejecting a newer version.
    ///
    /// # Errors
    /// When the JSON is invalid or the version is newer than [`SPEC_VERSION`].
    pub fn from_json(json: &str) -> Result<Self, String> {
        let spec: Self = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if spec.version > SPEC_VERSION {
            return Err(format!("unsupported spec version {}", spec.version));
        }
        Ok(spec)
    }
}

/// Window title and size.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::WindowSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "Window title and size."))]
pub struct WindowSpec {
    /// Window title.
    pub title: String,
    /// Initial width in points.
    pub width: f32,
    /// Initial height in points.
    pub height: f32,
    /// Allow resizing.
    pub resizable: bool,
    /// Use the workbench's undecorated title bar.
    pub custom_title_bar: bool,
}

impl Default for WindowSpec {
    fn default() -> Self {
        Self {
            title: "Workbench".to_owned(),
            width: 980.0,
            height: 720.0,
            resizable: true,
            custom_title_bar: true,
        }
    }
}

/// Theme preferences.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::ThemeSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "Theme preferences."))]
pub struct ThemeSpec {
    /// Theme id, such as `github-dark` or `dracula`.
    pub id: String,
    /// Follow the desktop light/dark preference.
    pub follow_system: bool,
    /// Disable animations.
    pub reduced_motion: bool,
}

impl Default for ThemeSpec {
    fn default() -> Self {
        Self {
            id: "github-dark".to_owned(),
            follow_system: false,
            reduced_motion: false,
        }
    }
}

/// One command.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::CommandSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "One command."))]
pub struct CommandSpec {
    /// Stable namespaced id.
    pub id: String,
    /// Visible title.
    pub title: String,
    /// Menu category.
    pub category: String,
    /// Default shortcut, such as `Ctrl+S`.
    pub shortcut: Option<String>,
    /// A `when` expression.
    pub when: Option<String>,
    /// Enabled state.
    pub enabled: bool,
    /// Checked state.
    pub checked: bool,
}

impl Default for CommandSpec {
    // Enabled unless the spec says otherwise; a derived `false` made every command that
    // omitted the field unrunnable by an agent.
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            category: String::new(),
            shortcut: None,
            when: None,
            enabled: true,
            checked: false,
        }
    }
}

/// One top-level menu.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::MenuSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "One top-level menu."))]
pub struct MenuSpec {
    /// Menu title.
    pub title: String,
    /// Rows.
    pub items: Vec<MenuItemSpec>,
}

/// One menu row.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::MenuItemSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "One menu row."))]
pub struct MenuItemSpec {
    /// Row label.
    pub label: String,
    /// Command id, when the row runs a command.
    pub command: Option<String>,
    /// Draw a separator instead.
    pub separator: bool,
}

/// One explorer node.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
#[cfg_attr(feature = "schema", schemars(description = "One explorer node."))]
/// # Example
///
/// ```
/// use crisol_core::spec::TreeSpec;
/// ```
pub struct TreeSpec {
    /// Stable key.
    pub key: String,
    /// Visible label.
    pub label: String,
    /// Icon name.
    pub icon: Option<String>,
    /// Expanded state.
    pub expanded: bool,
    /// Children.
    pub children: Vec<TreeSpec>,
}

/// Editor groups and tabs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::LayoutSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "Editor groups and tabs."))]
pub struct LayoutSpec {
    /// Groups left to right.
    pub groups: Vec<GroupSpec>,
    /// Active group index.
    pub active: usize,
    /// Draw groups horizontally or vertically.
    pub direction: String,
}

impl Default for LayoutSpec {
    fn default() -> Self {
        Self {
            groups: vec![GroupSpec::default()],
            active: 0,
            direction: "horizontal".to_owned(),
        }
    }
}

/// One editor group.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::GroupSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "One editor group."))]
pub struct GroupSpec {
    /// Stable id.
    pub id: String,
    /// Tabs in order.
    pub tabs: Vec<TabSpec>,
    /// Active tab index.
    pub active: usize,
}

/// One editor tab.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
#[cfg_attr(feature = "schema", schemars(description = "One editor tab."))]
/// # Example
///
/// ```
/// use crisol_core::spec::TabSpec;
/// ```
pub struct TabSpec {
    /// Stable id.
    pub id: String,
    /// Visible title.
    pub title: String,
    /// Pinned tab.
    pub pinned: bool,
}

/// Visible panels.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::PanelsSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "Visible panels."))]
pub struct PanelsSpec {
    /// Explorer.
    pub sidebar: bool,
    /// Right inspector.
    pub inspector: bool,
    /// Bottom panel.
    pub bottom: bool,
    /// Status bar.
    pub status: bool,
}

impl Default for PanelsSpec {
    fn default() -> Self {
        Self {
            sidebar: true,
            inspector: false,
            bottom: false,
            status: true,
        }
    }
}

/// Status bar items.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::StatusSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "Status bar items."))]
pub struct StatusSpec {
    /// Left-aligned items.
    pub left: Vec<String>,
    /// Right-aligned items.
    pub right: Vec<String>,
}

/// One content widget.
mod widget;
pub use widget::WidgetSpec;

/// A plot series in a spec.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::SeriesSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "A plot series in a spec."))]
pub struct SeriesSpec {
    /// Series name.
    pub name: String,
    /// `line` or `scatter`.
    pub style: String,
    /// Inline points.
    pub points: Vec<[f64; 2]>,
    /// Dataset name, when the points come from a dataset.
    pub dataset: Option<String>,
    /// X column for a dataset series.
    pub x: Option<String>,
    /// Y column for a dataset series.
    pub y: Option<String>,
    /// Color as `#rrggbb`.
    pub color: Option<String>,
    /// Line width or marker size.
    pub width: Option<f32>,
}

/// A dialog declaration.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::DialogSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "A dialog declaration."))]
pub struct DialogSpec {
    /// Stable id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Message.
    pub message: String,
    /// Confirm label.
    pub confirm: String,
    /// Cancel label.
    pub cancel: String,
    /// Whether it starts open.
    pub open: bool,
}

/// A toast declaration.
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::spec::ToastSpec;
/// ```
#[cfg_attr(feature = "schema", schemars(description = "A toast declaration."))]
pub struct ToastSpec {
    /// `info`, `success`, `warning`, `error`, or `loading`.
    pub kind: String,
    /// Title.
    pub title: String,
    /// Description.
    pub description: Option<String>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_command_without_the_enabled_field_is_enabled() {
        let command: super::CommandSpec = serde_json::from_str(r#"{"id":"save"}"#).expect("command");
        assert!(command.enabled);
    }
}
