//! The platform's per-user folders, resolved as the `dirs` crate does.
//!
//! - Linux and other Unix: `$XDG_CONFIG_HOME`, `$XDG_CACHE_HOME` and `$XDG_DATA_HOME` when they
//!   are absolute, else `~/.config`, `~/.cache` and `~/.local/share`.
//! - macOS: `~/Library/Application Support` for config and data, `~/Library/Caches` for cache.
//! - Windows: `%APPDATA%` (roaming) for config, `%LOCALAPPDATA%` for cache and data.

use std::path::PathBuf;

/// The folder for configuration files.
pub fn config_dir() -> Option<PathBuf> {
    pick(Kind::Config)
}

/// The folder for cache files.
pub fn cache_dir() -> Option<PathBuf> {
    pick(Kind::Cache)
}

/// The folder for local (non-roaming) data files.
pub fn data_local_dir() -> Option<PathBuf> {
    pick(Kind::Data)
}

#[derive(Clone, Copy)]
enum Kind {
    Config,
    Cache,
    Data,
}

#[cfg(windows)]
fn pick(kind: Kind) -> Option<PathBuf> {
    let var = match kind {
        Kind::Config => "APPDATA",
        Kind::Cache | Kind::Data => "LOCALAPPDATA",
    };
    absolute_var(var)
}

#[cfg(target_os = "macos")]
fn pick(kind: Kind) -> Option<PathBuf> {
    let library = std::env::home_dir()?.join("Library");
    Some(match kind {
        Kind::Config | Kind::Data => library.join("Application Support"),
        Kind::Cache => library.join("Caches"),
    })
}

#[cfg(not(any(windows, target_os = "macos")))]
fn pick(kind: Kind) -> Option<PathBuf> {
    let (var, fallback) = match kind {
        Kind::Config => ("XDG_CONFIG_HOME", ".config"),
        Kind::Cache => ("XDG_CACHE_HOME", ".cache"),
        Kind::Data => ("XDG_DATA_HOME", ".local/share"),
    };
    absolute_var(var).or_else(|| std::env::home_dir().map(|home| home.join(fallback)))
}

/// The variable's value when it is set to an absolute path.
#[cfg(not(target_os = "macos"))]
fn absolute_var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_is_absolute_when_found() {
        for dir in [config_dir(), cache_dir(), data_local_dir()].into_iter().flatten() {
            assert!(dir.is_absolute(), "{}", dir.display());
        }
    }
}
