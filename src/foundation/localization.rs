//! Fluent-shaped localization with plurals and runtime locale switching.
//!
//! The dictionaries and the parser live in [`crate::core::locale`]; this module is the
//! stable UI path for them.

pub use crate::core::locale::{LocalizationError, LocalizationState, Localizer};
