//! The user's preferred languages, most preferred first.

/// On Unix (not macOS), `LANGUAGE` (a `:` list) wins, as gettext does; then the locale the
/// platform reports (`LC_ALL`, `LC_MESSAGES`, `LANG`, or the OS setting elsewhere).
pub(super) fn preferred() -> Vec<String> {
    let mut tags = Vec::new();
    #[cfg(all(unix, not(target_vendor = "apple")))]
    if let Ok(list) = std::env::var("LANGUAGE") {
        tags.extend(list.split(':').filter(|t| !t.is_empty()).map(str::to_owned));
    }
    tags.extend(sys_locale::get_locales().filter(|t| t != "C" && t != "POSIX"));
    tags
}
