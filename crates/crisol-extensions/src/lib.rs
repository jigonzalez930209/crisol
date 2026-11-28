//! WebAssembly extensions for crisol.
//!
//! An extension is a directory with a versioned `extension.json` manifest and a `.wasm`
//! module. The manifest declares the host API range and the capabilities it asks for.
//! The runtime is enabled by the default `wasm` feature; an application that never loads
//! an extension can build with `default-features = false` and pay for none of it.

#[cfg(feature = "component")]
pub mod component;
pub mod manifest;
pub mod registry;
#[cfg(feature = "wasm")]
pub mod runtime;
#[cfg(feature = "ui")]
pub mod ui;

#[cfg(feature = "component")]
pub use component::ComponentRuntime;
pub use manifest::{Capability, ExtensionManifest, ManifestError};
pub use registry::{ExtensionRegistry, RegistryEntry};
#[cfg(feature = "wasm")]
pub use runtime::{
    CommandContribution, DatasetView, ExtensionError, ExtensionInfo, ExtensionManager, PanelContribution,
    PlotContribution, PluginLog, ViewerContribution,
};
#[cfg(feature = "ui")]
pub use ui::{ExtensionManagerAction, ExtensionManagerState, show_extension_manager};

/// The host API version implemented by this crate.
pub use crisol_core::extensions::HOST_API_VERSION;
