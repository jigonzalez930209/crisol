//! A declarative host for crisol.
//!
//! An application is a versioned [`HostSpec`] (window, theme, commands, menus, explorer,
//! layout, panels, status, and a widget tree). A host applies [`Patch`] values, renders
//! the tree with the crisol components, and emits [`HostEvent`]s. The same
//! messages travel in-process, over stdio/sockets with a length-prefixed frame, or
//! through the `crisol` sidecar.
//!
//! ```no_run
//! use crisol_host::{Host, HostSpec, SPEC_VERSION};
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let host = Host::new(HostSpec::default())?;
//! assert_eq!(host.spec().version, SPEC_VERSION);
//! # Ok(())
//! # }
//! ```

#[cfg(feature = "ui")]
pub mod custom;
pub mod data;
pub mod patch;
pub mod protocol;
pub mod runtime;
pub mod spec;
#[cfg(feature = "ui")]
mod view;

#[cfg(feature = "ui")]
pub use custom::{CustomWidget, CustomWidgetRegistry};
pub use data::DataBuffer;
pub use patch::{Patch, PatchError};
pub use protocol::{FrameError, Message, PROTOCOL_VERSION, ProtocolError, Request, Response, read_frame, write_frame};
pub use runtime::{ActionQueue, Host, HostAction, HostError, HostEvent};
pub use spec::{
    CommandSpec, DialogSpec, GroupSpec, HostSpec, LayoutSpec, MenuItemSpec, MenuSpec, PanelsSpec, SPEC_VERSION,
    SeriesSpec, StatusSpec, TabSpec, ThemeSpec, ToastSpec, TreeSpec, WidgetSpec, WindowSpec,
};
