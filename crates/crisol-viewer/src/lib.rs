//! A read-only viewer for workbooks, delimited files, JSON/YAML/TOML, Markdown, images,
//! and plain text.
//!
//! The format registry and the widgets build on `crisol-ui-kit` and `crisol-core`; the
//! `crisol` crate re-exports every public item at `crisol::components::viewer`.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod viewer;

pub use crisol_ui_kit::{Icons, ThemeId, egui, style, theme};
