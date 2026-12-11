//! Hostile-input SVG parsing: usvg behind bounded checks.
//!
//! - [`sniff`]: is this an SVG, or a gzip-compressed one (SVGZ)?
//! - [`svgz`]: SVG text from a file's bytes: SVGZ unpacked within a byte limit; UTF-8, UTF-16
//!   and ISO 8859-1 decoded.
//! - [`guard`]: checks on the text before any XML reader sees it: nesting depth, attribute
//!   counts, and what the document type's entities expand to.
//! - [`preflight`]: the checks above, then the XML read within a node limit.
//! - [`tree`]: the full parser, usvg re-exported, behind an entry point that runs the checks.
//!
//! Every size, count and depth is bounded; a file past a bound is an error, never a panic or
//! an unbounded allocation. Ported from `craft-svg` (MIT OR Apache-2.0).

mod css;
pub mod guard;
pub mod preflight;
pub mod sniff;
pub mod svgz;
pub mod tree;
