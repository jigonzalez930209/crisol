//! The versioned extension manifest, capabilities, and contributions.
//!
//! The runtime and the UI stay in `crisol-extensions`; the manifest and its validation
//! live here so remote hosts and the agent can read them without egui.
//!
//! ```
//! use crisol_core::extensions;
//! ```

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The host API version this core implements.
/// # Example
///
/// ```
/// use crisol_core::extensions::HOST_API_VERSION;
/// ```
pub const HOST_API_VERSION: &str = "0.15";

/// The API range this extension targets.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::extensions::ApiRange;
/// ```
pub struct ApiRange {
    /// Minimum host API version, such as `0.15`.
    pub min: String,
    /// Maximum host API version, exclusive.
    pub max: String,
}

impl Default for ApiRange {
    fn default() -> Self {
        Self::line(HOST_API_VERSION)
    }
}

impl ApiRange {
    /// A range from its lower and exclusive upper bound.
    pub fn new(min: impl Into<String>, max: impl Into<String>) -> Self {
        Self {
            min: min.into(),
            max: max.into(),
        }
    }

    /// A range for one minor line.
    pub fn line(version: &str) -> Self {
        let mut parts = version.split('.');
        let major = parts.next().unwrap_or("0");
        let minor = parts.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
        Self {
            min: format!("{major}.{minor}"),
            max: format!("{major}.{}", minor + 1),
        }
    }

    /// Whether this host (`HOST_API_VERSION`) is inside the range. Comparison is major
    /// and minor only; the host API is not patch-sensitive.
    pub fn allows(&self, version: &str) -> bool {
        // An unparsable bound used to read as `0.0`, which made `min: "abc"` accept any host.
        [version, &self.min, &self.max].iter().all(|text| well_formed(text))
            && compare(version, &self.min) >= 0
            && compare(version, &self.max) < 0
    }
}

/// `major.minor` with optional further numeric parts.
fn well_formed(version: &str) -> bool {
    let mut parts = version.split('.');
    parts.clone().count() >= 2 && parts.all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

fn compare(left: &str, right: &str) -> i32 {
    let mut left = left.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    let mut right = right.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    for _ in 0..2 {
        let a = left.next().unwrap_or(0);
        let b = right.next().unwrap_or(0);
        if a != b {
            return if a < b { -1 } else { 1 };
        }
    }
    0
}

/// A module path that stays inside the extension directory on every platform.
///
/// `Path::components` does not treat a Windows drive or UNC prefix as a root on Unix, so
/// the separators and drive colon are rejected explicitly before the component walk.
fn entry_is_safe(entry: &str) -> bool {
    if entry.is_empty() || entry.contains('\\') || entry.contains(':') {
        return false;
    }
    Path::new(entry)
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
}

/// An absolute or relative filesystem grant without traversal or controls. An
/// absolute prefix is the normal case for a user-granted directory; `..`, a bare root,
/// backslashes, and bidi/control characters are not.
fn filesystem_prefix_is_safe(prefix: &str) -> bool {
    if prefix.is_empty()
        || prefix.contains('\\')
        || prefix.chars().any(|character| {
            character.is_control() || matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
    {
        return false;
    }
    let mut has_normal = false;
    for component in Path::new(prefix).components() {
        match component {
            Component::RootDir | Component::Prefix(_) => {}
            Component::Normal(_) => has_normal = true,
            Component::CurDir | Component::ParentDir => return false,
        }
    }
    has_normal
}

/// A capability requested by an extension.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::extensions::Capability;
/// ```
pub enum Capability {
    /// Contribute commands.
    Commands,
    /// Contribute panels.
    Panels,
    /// Contribute viewers.
    Viewers,
    /// Contribute themes.
    Themes,
    /// Contribute keybindings.
    Keybindings,
    /// Store settings.
    Settings,
    /// Contribute plot layers.
    ChartLayers,
    /// Read files under a path prefix.
    FilesystemRead {
        /// The allowed prefix.
        prefix: String,
    },
    /// Read dataset metadata.
    Data,
    /// Read and write the selection bus.
    Selection,
}

impl Capability {
    /// The manifest spelling, which [`Capability::parse`] reads back.
    pub fn name(&self) -> String {
        match self {
            Self::Commands => "commands",
            Self::Panels => "panels",
            Self::Viewers => "viewers",
            Self::Themes => "themes",
            Self::Keybindings => "keybindings",
            Self::Settings => "settings",
            Self::ChartLayers => "chart-layers",
            Self::Data => "data",
            Self::Selection => "selection",
            Self::FilesystemRead { prefix } => return format!("filesystem:read:{prefix}"),
        }
        .to_owned()
    }

    /// Parse the manifest spelling (`commands`, `filesystem:read:notes`).
    ///
    /// # Errors
    /// When the spelling is not known.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let value = match text {
            "commands" => Self::Commands,
            "panels" => Self::Panels,
            "viewers" => Self::Viewers,
            "themes" => Self::Themes,
            "keybindings" => Self::Keybindings,
            "settings" => Self::Settings,
            "chart-layers" => Self::ChartLayers,
            "data" => Self::Data,
            "selection" => Self::Selection,
            other => {
                if let Some(prefix) = other.strip_prefix("filesystem:read:") {
                    // An empty prefix names nothing; reject it instead of granting a
                    // capability that can never match (or, resolved later, the working dir).
                    if !filesystem_prefix_is_safe(prefix) {
                        return Err(ManifestError::Capability(other.to_owned()));
                    }
                    Self::FilesystemRead {
                        prefix: prefix.to_owned(),
                    }
                } else {
                    return Err(ManifestError::Capability(other.to_owned()));
                }
            }
        };
        Ok(value)
    }
}

/// The manifest on disk.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::extensions::ExtensionManifest;
/// ```
pub struct ExtensionManifest {
    /// Stable, reverse-DNS id.
    pub id: String,
    /// Extension version.
    pub version: String,
    /// Display name.
    pub name: String,
    /// Host API range.
    pub api: ApiRange,
    /// Module path, relative to the manifest.
    pub entry: String,
    /// Optional `sha256:` checksum of the module.
    pub checksum: Option<String>,
    /// Optional signature over the module. A manager refuses a signed manifest unless the
    /// application installed a verifier with `ExtensionManager::with_signature_verifier`.
    pub signature: Option<String>,
    /// Capabilities, in manifest spelling.
    #[serde(default)]
    pub capabilities: BTreeSet<String>,
    /// Optional author.
    pub author: Option<String>,
    /// Optional description.
    pub description: Option<String>,
}

impl ExtensionManifest {
    /// Read and validate `extension.json` in `directory`.
    ///
    /// # Errors
    /// When the file is missing, malformed, or the id/version/entry is invalid.
    #[cfg(feature = "threads")]
    pub fn load(directory: impl Into<PathBuf>) -> Result<(Self, PathBuf), ManifestError> {
        let directory = directory.into();
        let path = directory.join("extension.json");
        let text = std::fs::read_to_string(&path).map_err(|error| ManifestError::Io(error.to_string()))?;
        let manifest: Self = serde_json::from_str(&text).map_err(|error| ManifestError::Json(error.to_string()))?;
        manifest.validate()?;
        Ok((manifest, directory))
    }

    /// Validate the id, version, entry, API range, and capabilities.
    ///
    /// # Errors
    /// When a field is invalid.
    pub fn validate(&self) -> Result<(), ManifestError> {
        // The id names directories and log lines: keep it to a plain reverse-DNS spelling.
        if self.id.is_empty()
            || self.id.len() > 128
            || self.id.starts_with('.')
            || !self
                .id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        {
            return Err(ManifestError::Id(self.id.clone()));
        }
        if self.version.split('.').count() < 2 || self.version.split('.').any(|part| part.parse::<u64>().is_err()) {
            return Err(ManifestError::Version(self.version.clone()));
        }
        if !entry_is_safe(&self.entry) {
            return Err(ManifestError::Entry(self.entry.clone()));
        }
        if !self.api.allows(crate::extensions::HOST_API_VERSION) {
            return Err(ManifestError::Api {
                min: self.api.min.clone(),
                max: self.api.max.clone(),
            });
        }
        for capability in &self.capabilities {
            Capability::parse(capability)?;
        }
        Ok(())
    }

    /// Capabilities as parsed values.
    ///
    /// # Errors
    /// When a spelling is invalid.
    pub fn parsed_capabilities(&self) -> Result<BTreeSet<Capability>, ManifestError> {
        self.capabilities.iter().map(|text| Capability::parse(text)).collect()
    }

    /// The module path.
    pub fn module_path(&self, directory: &std::path::Path) -> PathBuf {
        directory.join(&self.entry)
    }
}

/// Why a manifest is invalid.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
/// # Example
///
/// ```
/// use crisol_core::extensions::ManifestError;
/// ```
pub enum ManifestError {
    /// I/O failed.
    #[error("{0}")]
    Io(String),
    /// JSON failed.
    #[error("{0}")]
    Json(String),
    /// The id is invalid.
    #[error("invalid extension id `{0}`")]
    Id(String),
    /// The version is invalid.
    #[error("invalid extension version `{0}`")]
    Version(String),
    /// The entry path escapes the directory.
    #[error("invalid entry `{0}`")]
    Entry(String),
    /// The host API range does not include this host.
    #[error("host API {host} is outside {min}..{max}", host = crate::extensions::HOST_API_VERSION)]
    Api {
        /// The minimum accepted host version.
        min: String,
        /// The maximum accepted host version, exclusive.
        max: String,
    },
    /// A capability spelling is unknown.
    #[error("unknown capability `{0}`")]
    Capability(String),
}

#[cfg(test)]
mod capability_tests {
    use super::*;

    #[test]
    fn filesystem_prefixes_reject_traversal_root_and_controls() {
        assert!(Capability::parse("filesystem:read:notes").is_ok());
        assert!(Capability::parse("filesystem:read:/tmp/granted").is_ok());
        for bad in [
            "filesystem:read:../etc",
            "filesystem:read:/",
            "filesystem:read:notes\\win",
            "filesystem:read:a\u{202e}b",
            "filesystem:read:",
        ] {
            assert!(Capability::parse(bad).is_err(), "{bad}");
        }
    }
}
