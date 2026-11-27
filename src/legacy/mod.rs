//! The pre-extraction implementations, kept until their parity test is green (SWAP-02).
//!
//! Every module is behind a `legacy-<module>` feature; `cargo xtask check` refuses a
//! legacy feature without `tests/parity/<module>.rs`. The copies are deleted in a commit
//! of their own once the parity tests pass.

#[cfg(feature = "legacy-data")]
pub mod data;
#[cfg(feature = "legacy-locale")]
pub mod locale;
#[cfg(feature = "legacy-metrics")]
pub mod metrics;
#[cfg(feature = "legacy-storage")]
pub mod storage;
#[cfg(feature = "legacy-theme")]
pub mod theme;
