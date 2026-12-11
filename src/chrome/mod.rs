//! Window chrome: the undecorated frame, title bar, tab strip, status bar, and split.
//!
//! These components draw the fixed shell around an application's content. They return
//! events and never own application state.

pub mod frame_debug;
pub(crate) mod split;
pub(crate) use crisol_ui_kit::{status, tabs};
pub(crate) mod title_bar;
pub(crate) mod window;
