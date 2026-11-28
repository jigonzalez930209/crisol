//! Fluent-shaped localization with plurals and runtime locale switching.
//!
//! The dictionaries and the parser live in [`crisol_core::locale`]; this module is the
//! stable UI path for them.

pub use crisol_core::locale::{LocalizationError, LocalizationState, Localizer};
