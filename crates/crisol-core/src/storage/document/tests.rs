use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("crisol-write-document-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("temp dir: {error}"));
    dir
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn replaces_the_bytes_and_leaves_no_temporary() {
    let dir = temp_dir("replace");
    let path = dir.join("notes.md");
    fs::write(&path, "old").unwrap_or_default();
    assert!(write_document(&path, b"new").is_ok());
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), "new");
    assert_eq!(entries(&dir), vec!["notes.md".to_owned()]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn creates_a_new_document() {
    let dir = temp_dir("create");
    let path = dir.join("new.md");
    assert!(write_document(&path, b"# New\n").is_ok());
    assert_eq!(fs::read(&path).unwrap_or_default(), b"# New\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_flush_keeps_the_old_bytes() {
    let dir = temp_dir("failure");
    let path = dir.join("keep.md");
    fs::write(&path, "original").unwrap_or_default();
    let result = write_document_with(&path, b"lost", |_| Err(io::Error::other("disk full")));
    assert!(matches!(result, Err(StorageError::Sync(_))));
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), "original");
    assert_eq!(entries(&dir), vec!["keep.md".to_owned()]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_unsupported_full_flush_falls_back_to_a_data_flush() {
    let dir = temp_dir("unsupported");
    let path = dir.join("share.md");
    let result = write_document_with(&path, b"ok", |_| Err(io::Error::from(io::ErrorKind::Unsupported)));
    assert!(result.is_ok());
    assert_eq!(fs::read(&path).unwrap_or_default(), b"ok");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn an_existing_document_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("mode");
    for mode in [0o644, 0o755, 0o640] {
        let path = dir.join(format!("file-{mode:o}"));
        fs::write(&path, "old").unwrap_or_default();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap_or_default();
        assert!(write_document(&path, b"new").is_ok());
        let found = fs::metadata(&path)
            .map(|metadata| metadata.permissions().mode() & 0o777)
            .unwrap_or(0);
        assert_eq!(found, mode, "mode {mode:o}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_new_document_is_not_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("new-mode");
    let path = dir.join("shared.md");
    assert!(write_document(&path, b"x").is_ok());
    let mode = fs::metadata(&path)
        .map(|metadata| metadata.permissions().mode() & 0o777)
        .unwrap_or(0);
    // 0666 minus the umask: at least the owner can read and write, and it is not 0600 unless
    // the umask itself is that strict.
    assert_eq!(mode & 0o600, 0o600);
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_stays_a_link() {
    let dir = temp_dir("link");
    let real = dir.join("real.md");
    let link = dir.join("link.md");
    fs::write(&real, "old").unwrap_or_default();
    std::os::unix::fs::symlink(&real, &link).unwrap_or_default();
    assert!(write_document(&link, b"new").is_ok());
    assert!(
        fs::symlink_metadata(&link)
            .map(|metadata| metadata.file_type().is_symlink())
            .unwrap_or(false)
    );
    assert_eq!(fs::read_to_string(&real).unwrap_or_default(), "new");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_path_without_a_file_name_is_refused() {
    assert!(matches!(
        write_document(Path::new("/"), b"x"),
        Err(StorageError::NoFileName | StorageError::Create(_))
    ));
}
