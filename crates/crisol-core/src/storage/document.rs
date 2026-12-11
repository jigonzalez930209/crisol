//! Crash-safe saving of user documents.
//!
//! [`atomic_write`](super::atomic_write) is for the application's own files: it makes every
//! file private (`0600`). A user's document must keep what it had: [`write_document`] stages
//! the bytes beside the target, flushes them, gives the temporary the target's permissions,
//! and renames it over the target, so a reader never sees a partial file and a crash leaves
//! either the old bytes or the new ones.
//!
//! - An existing file keeps its Unix mode (an executable script stays executable). A new file
//!   gets the normal creation mode (`0666` minus the umask).
//! - A symbolic link stays a link: the file it points to is replaced.
//! - Windows: the rename is retried briefly while an antivirus scanner or indexer holds the
//!   file. The target is never removed first, so a failed save leaves it untouched.
//! - Unix: the directory is flushed after the rename, best effort.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::StorageError;

/// Replace `path` with `bytes` atomically, keeping the file's permissions.
///
/// # Errors
/// When the temporary cannot be created, written, or flushed, or the rename fails. The
/// target keeps its previous bytes and the temporary is removed.
///
/// # Example
///
/// ```
/// use crisol_core::storage::write_document;
///
/// let dir = std::env::temp_dir().join(format!("crisol-doc-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// let path = dir.join("notes.md");
/// write_document(&path, b"# Notes\n").unwrap();
/// assert_eq!(std::fs::read(&path).unwrap(), b"# Notes\n");
/// # std::fs::remove_dir_all(&dir).unwrap();
/// ```
pub fn write_document(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    write_document_with(path, bytes, |file| file.sync_all())
}

/// [`write_document`] with an injectable flush, so tests can fail after the bytes are written.
pub(super) fn write_document_with(
    path: &Path,
    bytes: &[u8],
    sync: impl FnOnce(&File) -> io::Result<()>,
) -> Result<(), StorageError> {
    let target = resolve_link(path);
    let existing = fs::metadata(&target).ok().filter(fs::Metadata::is_file);
    let temp = temporary_beside(&target)?;
    let staged = (|| {
        let mut file = create_staging(&temp, existing.is_some())?;
        file.write_all(bytes)
            .map_err(|error| StorageError::Write(error.to_string()))?;
        flush(&file, sync).map_err(|error| StorageError::Sync(error.to_string()))?;
        if let Some(metadata) = &existing {
            // Give the temporary the target's mode before it takes the target's place.
            fs::set_permissions(&temp, metadata.permissions())
                .map_err(|error| StorageError::Write(error.to_string()))?;
        }
        Ok(())
    })();
    if let Err(error) = staged {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = rename_with_retry(&temp, &target) {
        let _ = fs::remove_file(&temp);
        return Err(StorageError::Rename(error.to_string()));
    }
    sync_parent(&target);
    Ok(())
}

/// The file a symbolic link points to, so saving replaces the file and keeps the link.
fn resolve_link(path: &Path) -> PathBuf {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        }
        _ => path.to_path_buf(),
    }
}

/// A hidden sibling of `target`, unique per process and call.
fn temporary_beside(target: &Path) -> Result<PathBuf, StorageError> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(StorageError::NoFileName)?;
    let process: u32 = if cfg!(target_family = "wasm") {
        0
    } else {
        std::process::id()
    };
    Ok(target.with_file_name(format!(
        ".{name}.save-{process}-{}",
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )))
}

/// The staging file. It is private while it holds an existing document's new bytes; a new
/// document is created with the normal mode, which it keeps.
fn create_staging(temp: &Path, private: bool) -> Result<File, StorageError> {
    let mut options = OpenOptions::new();
    // `create_new` refuses an existing file or symlink at the temporary path.
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if private { 0o600 } else { 0o666 });
    }
    #[cfg(not(unix))]
    let _ = private;
    options
        .open(temp)
        .map_err(|error| StorageError::Create(error.to_string()))
}

/// Flush the bytes to storage. Network shares that refuse a full flush (`ENOTSUP`) fall back
/// to a data-only flush.
fn flush(file: &File, sync: impl FnOnce(&File) -> io::Result<()>) -> io::Result<()> {
    match sync(file) {
        Err(error) if error.kind() == io::ErrorKind::Unsupported => file.sync_data(),
        other => other,
    }
}

/// Rename over the target. Windows refuses while another process holds the file open without
/// sharing; those holds are short, so a few retries ride them out.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    const DELAYS_MS: [u64; 5] = [10, 20, 40, 80, 160];
    let mut result = fs::rename(from, to);
    if cfg!(windows) {
        for delay in DELAYS_MS {
            match &result {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    result = fs::rename(from, to);
                }
                _ => break,
            }
        }
    }
    result
}

/// Flush the directory entry of the rename (Unix). Failure is ignored: the rename is done.
fn sync_parent(target: &Path) {
    #[cfg(unix)]
    if let Some(parent) = target.parent().filter(|parent| !parent.as_os_str().is_empty())
        && let Ok(directory) = File::open(parent)
    {
        let _ = directory.sync_all();
    }
    #[cfg(not(unix))]
    let _ = target;
}

#[cfg(test)]
mod tests;
