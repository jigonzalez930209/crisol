//! Stable facade over [`crisol_core`].
//!
//! The UI crate never names `crisol_core` outside this module (SWAP-01). Every subsystem
//! is re-exported here with the same path the UI uses, so a core implementation can be
//! replaced without touching a widget.
//!
//! ```
//! use crisol::core::theme::{Theme, ThemeId};
//!
//! assert!(Theme::for_id(ThemeId::GithubDark).is_dark());
//! ```

pub use crisol_core::color;
pub use crisol_core::commands;
pub use crisol_core::data;
pub use crisol_core::docpath;
pub use crisol_core::error;
pub use crisol_core::locale;
pub use crisol_core::metrics;
#[cfg(feature = "settings")]
pub use crisol_core::settings;
pub use crisol_core::state;
pub use crisol_core::storage;
pub use crisol_core::theme;
pub use crisol_core::time;

#[cfg(target_arch = "wasm32")]
pub use crisol_core::PerformanceClock;
#[cfg(not(target_arch = "wasm32"))]
pub use crisol_core::SystemClock;
pub use crisol_core::color::Rgba;
pub use crisol_core::error::CoreError;
pub use crisol_core::time::{Clock, ManualClock};
