//! Lexical parsing behind [`super::classify`] and [`super::resolve`].

use std::ffi::OsStr;
use std::path::{Component, MAIN_SEPARATOR, Path, PathBuf};

use super::{Refused, resolve};

#[derive(Debug)]
pub(super) enum Root {
    /// `a\b`
    Relative,
    /// `\a` or `/a`
    Rooted,
    /// `C:a`
    DriveRelative(char),
    /// `C:\a`
    Drive(char),
    /// `\\?\C:\a`
    VerbatimDrive(char),
    /// `\\host\share\a`, or `\\?\UNC\host\share\a` when `verbatim`
    Share {
        host: String,
        share: String,
        verbatim: bool,
    },
}

impl Root {
    pub(super) fn is_absolute(&self) -> bool {
        !matches!(self, Self::Relative | Self::DriveRelative(_))
    }

    pub(super) fn drive(&self) -> Option<char> {
        match self {
            Self::Drive(l) | Self::VerbatimDrive(l) => Some(*l),
            _ => None,
        }
    }
}

pub(super) struct Parsed {
    pub(super) root: Root,
    pub(super) comps: Vec<String>,
}

pub(super) fn is_sep(c: char) -> bool {
    c == '/' || c == '\\'
}

/// The document's folder: its components without the file name.
pub(super) fn folder(mut comps: Vec<String>) -> impl Iterator<Item = String> {
    comps.pop();
    comps.into_iter()
}

/// Reject control characters and non-file URLs; reduce a `file:` URL to its path.
pub(super) fn strip_url(raw: &str) -> Result<String, Refused> {
    if raw.is_empty() || raw.chars().any(is_bad_char) {
        return Err(Refused::Invalid);
    }
    let path = match raw.get(..5) {
        Some(scheme) if scheme.eq_ignore_ascii_case("file:") => file_url_path(raw.get(5..).unwrap_or_default())?,
        _ => raw.to_string(),
    };
    if has_scheme(&path) {
        // `NUL:` and `COM1:` name devices, not URL schemes.
        if path.split_once(':').is_some_and(|(scheme, _)| is_dos_device(scheme)) {
            return Err(Refused::Device);
        }
        if COLON_IN_NAME_REFUSED || is_url_shaped(&path) {
            return Err(Refused::Url);
        }
    }
    Ok(path)
}

/// Windows reads a colon inside a name as an alternate data stream and `name:…` as a URL for a
/// protocol handler; macOS and Linux allow colons in names (see [Colons](crate#colons)).
pub(super) const COLON_IN_NAME_REFUSED: bool = cfg!(windows);

/// URL schemes refused on every platform even when the rest does not look like a URL, compared
/// ignoring ASCII case. Any scheme starting with `ms-` is refused too. The module docs list them.
pub(super) const URL_SCHEMES: &[&str] = &[
    "about",
    "blob",
    "data",
    "file",
    "ftp",
    "ftps",
    "http",
    "https",
    "jar",
    "javascript",
    "mailto",
    "news",
    "nntp",
    "search-ms",
    "sftp",
    "shell",
    "smb",
    "sms",
    "ssh",
    "tel",
    "vbscript",
    "view-source",
    "webdav",
    "ws",
    "wss",
];

/// A stored path that starts with a scheme ([`has_scheme`]) and reads as a URL on every platform:
/// its first component ends with a colon (`https://h`, `http:\\h`, `shell:`,
/// `view-source:http://h`), or the scheme, or one of its `+`-separated parts, is in
/// [`URL_SCHEMES`] or starts with `ms-`.
pub(super) fn is_url_shaped(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else {
        return false;
    };
    let first = s.split(is_sep).next().unwrap_or_default();
    first.ends_with(':')
        || scheme.split('+').any(|part| {
            let part = part.to_ascii_lowercase();
            part.starts_with("ms-") || URL_SCHEMES.contains(&part.as_str())
        })
}

/// Control characters, and separator lookalikes that some code page best-fit mappings turn into
/// `\` or `/` when a path reaches an ANSI API.
pub(super) fn is_bad_char(c: char) -> bool {
    c.is_control() || matches!(c, '\u{FF3C}' | '\u{FF0F}' | '\u{2215}' | '\u{29F5}')
}

/// Starts with a URL scheme (RFC 3986: a letter, then letters, digits, `+`, `-` or `.`) and a
/// colon. The scheme has two or more characters, so a drive letter (`C:`) is not one.
pub(super) fn has_scheme(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && scheme.len() >= 2
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// The path of a `file:` URL (the part after `file:`).
pub(super) fn file_url_path(rest: &str) -> Result<String, Refused> {
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let decoded = percent_decode(rest);
    if decoded.is_empty() || decoded.chars().any(is_bad_char) {
        return Err(Refused::Invalid);
    }
    let mut chars = decoded.chars();
    let path = match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if is_sep(a) && is_sep(b) => {
            let after = chars.as_str();
            let (host, path) = match after.find(is_sep) {
                Some(i) => after.split_at(i),
                None => (after, ""),
            };
            // `file://C:/x` and `file://C|/x` name the drive path `C:/x`.
            let mut h = host.chars();
            if let (Some(l), Some(':' | '|'), None) = (h.next(), h.next(), h.next())
                && l.is_ascii_alphabetic()
            {
                return Ok(format!("{l}:{path}"));
            }
            if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
                return Err(Refused::Network);
            }
            if path.is_empty() {
                return Err(Refused::Invalid);
            }
            path
        }
        _ => decoded.as_str(),
    };
    // `/C:/x` and `/C|/x` name the drive path `C:/x`.
    let mut chars = path.chars();
    if let (Some(s), Some(l), Some(':' | '|')) = (chars.next(), chars.next(), chars.next())
        && is_sep(s)
        && l.is_ascii_alphabetic()
        && chars.clone().next().is_none_or(is_sep)
    {
        return Ok(format!("{l}:{}", chars.as_str()));
    }
    Ok(path.to_string())
}

/// Percent-decode a `file:` URL path. A run of escapes that is not UTF-8 is read as Windows-1252,
/// which older Windows software used in file URLs; it maps 0x2F and 0x5C to `/` and `\` as UTF-8 does.
pub(super) fn percent_decode(s: &str) -> String {
    let hex = |c: Option<&u8>| {
        c.and_then(|&c| (c as char).to_digit(16))
            .and_then(|d| u8::try_from(d).ok())
    };
    let mut out = String::with_capacity(s.len());
    let mut run: Vec<u8> = Vec::new();
    let mut rest = s;
    loop {
        let bytes = rest.as_bytes();
        if let (Some(b'%'), Some(h), Some(l)) = (bytes.first(), hex(bytes.get(1)), hex(bytes.get(2))) {
            run.push((h << 4) | l);
            rest = rest.get(3..).unwrap_or_default();
            continue;
        }
        match std::str::from_utf8(&run) {
            Ok(text) => out.push_str(text),
            Err(_) => out.extend(run.iter().map(|&b| windows_1252(b))),
        }
        run.clear();
        let mut chars = rest.chars();
        let Some(c) = chars.next() else { break };
        out.push(c);
        rest = chars.as_str();
    }
    out
}

/// Bytes 0x81, 0x8D, 0x8F, 0x90 and 0x9D are unassigned and map to C1 controls, which are refused.
pub(super) fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH
            .get(usize::from(b - 0x80))
            .copied()
            .unwrap_or(char::REPLACEMENT_CHARACTER),
        _ => char::from(b),
    }
}

/// Split a plain path into its root and components. `check` applies the component rules
/// (reserved device names, dot-and-space names, and colons on Windows); the document's own path is
/// not checked.
pub(super) fn parse(s: &str, check: bool) -> Result<Parsed, Refused> {
    let mut chars = s.chars();
    let first = chars.next();
    let second = chars.next();
    let rest = chars.as_str();
    match (first, second) {
        (Some(a), Some(b)) if is_sep(a) && is_sep(b) => parse_double(s, check),
        (Some(a), _) if is_sep(a) => {
            let after = s.get(1..).unwrap_or_default();
            if let Some(r) = after.strip_prefix("??")
                && r.chars().next().is_none_or(is_sep)
            {
                return Err(Refused::Device);
            }
            Ok(Parsed {
                root: Root::Rooted,
                comps: comps(after, check)?,
            })
        }
        (Some(l), Some(':')) if l.is_ascii_alphabetic() => {
            let mut r = rest.chars();
            match r.next() {
                Some(c) if is_sep(c) => Ok(Parsed {
                    root: Root::Drive(l),
                    comps: comps(r.as_str(), check)?,
                }),
                _ => Ok(Parsed {
                    root: Root::DriveRelative(l),
                    comps: comps(rest, check)?,
                }),
            }
        }
        _ => Ok(Parsed {
            root: Root::Relative,
            comps: comps(s, check)?,
        }),
    }
}

/// A path starting with two separators: a share, or a `\\?\`, `\\.\` or `//?/` prefix.
pub(super) fn parse_double(s: &str, check: bool) -> Result<Parsed, Refused> {
    let t = s.get(2..).unwrap_or_default();
    let (first, after) = t.split_once(is_sep).unwrap_or((t, ""));
    if first != "?" && first != "." {
        return parse_share(t, false, check);
    }
    if let Some(v) = s.strip_prefix(r"\\?\") {
        return parse_verbatim(v, check);
    }
    // `\\.\`, and `\\?\` spelled with any `/`, which Windows normalises into the device namespace.
    let (next, rest) = after.split_once(is_sep).unwrap_or((after, ""));
    if next.eq_ignore_ascii_case("UNC") {
        return parse_share(rest, false, check);
    }
    Err(Refused::Device)
}

/// `\\?\` paths: only `\`, and no normalisation, so `.`, `..` and `/` are not usable in them.
pub(super) fn parse_verbatim(v: &str, check: bool) -> Result<Parsed, Refused> {
    let (first, rest) = match v.split_once('\\') {
        Some((f, r)) => (f, Some(r)),
        None => (v, None),
    };
    let mut drive = first.chars();
    match (drive.next(), drive.next(), drive.next(), rest) {
        // `\\?\C:` without a separator is the volume, not its root folder.
        (Some(l), Some(':'), None, Some(rest)) if l.is_ascii_alphabetic() => Ok(Parsed {
            root: Root::VerbatimDrive(l),
            comps: verbatim_comps(rest, check)?,
        }),
        _ if first.eq_ignore_ascii_case("UNC") && rest.is_some() => parse_share(rest.unwrap_or_default(), true, check),
        _ => Err(Refused::Device),
    }
}

/// `host\share\rest`, the part after the leading separators (or `\\?\UNC\`).
pub(super) fn parse_share(t: &str, verbatim: bool, check: bool) -> Result<Parsed, Refused> {
    let split = |s: &str| -> (String, String) {
        let pair = if verbatim {
            s.split_once('\\')
        } else {
            s.split_once(is_sep)
        };
        let (a, b) = pair.unwrap_or((s, ""));
        (a.to_string(), b.to_string())
    };
    let (host, rest) = split(t);
    let (share, rest) = split(&rest);
    if host.is_empty() || share.is_empty() {
        return Err(Refused::Network);
    }
    let comps = if verbatim {
        verbatim_comps(&rest, check)?
    } else {
        comps(&rest, check)?
    };
    Ok(Parsed {
        root: Root::Share { host, share, verbatim },
        comps,
    })
}

pub(super) fn comps(s: &str, check: bool) -> Result<Vec<String>, Refused> {
    s.split(is_sep)
        .filter(|c| !c.is_empty())
        .map(|c| {
            if check {
                if is_dos_device(c) {
                    return Err(Refused::Device);
                }
                if is_dot_name(c) || has_refused_colon(c) {
                    return Err(Refused::Invalid);
                }
            }
            Ok(c.to_string())
        })
        .collect()
}

pub(super) fn verbatim_comps(s: &str, check: bool) -> Result<Vec<String>, Refused> {
    let parts: Vec<&str> = s.split('\\').collect();
    let last = parts.len().saturating_sub(1);
    let mut out = Vec::with_capacity(parts.len());
    for (i, c) in parts.into_iter().enumerate() {
        if c.is_empty() && i == last {
            continue;
        }
        if c.is_empty() || c == "." || c == ".." || c.contains('/') {
            return Err(Refused::Invalid);
        }
        if check && is_dos_device(c) {
            return Err(Refused::Device);
        }
        if check && (is_dot_name(c) || has_refused_colon(c)) {
            return Err(Refused::Invalid);
        }
        out.push(c.to_string());
    }
    Ok(out)
}

/// A colon inside a name, which only Windows refuses (see [Colons](crate#colons)).
pub(super) fn has_refused_colon(comp: &str) -> bool {
    COLON_IN_NAME_REFUSED && comp.contains(':')
}

/// A name of dots and spaces other than `.` and `..`. Windows trims trailing dots and spaces, so
/// `.. ` or `...` could act as `..`.
pub(super) fn is_dot_name(comp: &str) -> bool {
    !comp.is_empty() && comp != "." && comp != ".." && comp.chars().all(|ch| ch == '.' || ch == ' ')
}

/// A reserved DOS device name, with or without an extension, stream or trailing dots and spaces.
pub(super) fn is_dos_device(comp: &str) -> bool {
    let stem = comp.split(['.', ':']).next().unwrap_or_default().trim_end_matches(' ');
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|n| stem.eq_ignore_ascii_case(n))
    {
        return true;
    }
    let Some(head) = stem.get(..3) else { return false };
    let mut tail = stem.get(3..).unwrap_or_default().chars();
    (head.eq_ignore_ascii_case("COM") || head.eq_ignore_ascii_case("LPT"))
        && matches!((tail.next(), tail.next()), (Some('0'..='9' | '¹' | '²' | '³'), None))
}

/// Fold `.` and `..`. A rooted path may not climb above its root; a relative one keeps leading `..`.
pub(super) fn normalize(root: &Root, comps: Vec<String>) -> Result<Vec<String>, Refused> {
    let mut out: Vec<String> = Vec::with_capacity(comps.len());
    for c in comps {
        match c.as_str() {
            "." => {}
            ".." => match out.last() {
                Some(last) if last != ".." => {
                    out.pop();
                }
                _ if root.is_absolute() => return Err(Refused::Invalid),
                _ => out.push(c),
            },
            _ => out.push(c),
        }
    }
    Ok(out)
}

pub(super) fn render(root: &Root, comps: &[String]) -> PathBuf {
    let (prefix, sep) = match root {
        Root::Relative if comps.is_empty() => (".".to_string(), MAIN_SEPARATOR),
        Root::Relative => (String::new(), MAIN_SEPARATOR),
        Root::Rooted => (MAIN_SEPARATOR.to_string(), MAIN_SEPARATOR),
        Root::DriveRelative(l) => (format!("{l}:"), '\\'),
        Root::Drive(l) => (format!("{l}:\\"), '\\'),
        Root::VerbatimDrive(l) => (format!(r"\\?\{l}:\"), '\\'),
        Root::Share {
            host,
            share,
            verbatim: false,
        } => (format!(r"\\{host}\{share}\"), '\\'),
        Root::Share {
            host,
            share,
            verbatim: true,
        } => (format!(r"\\?\UNC\{host}\{share}\"), '\\'),
    };
    PathBuf::from(prefix + &comps.join(&sep.to_string()))
}

/// A relative link next to a document whose path is not Unicode (bytes that are not UTF-8 on
/// Unix, an unpaired surrogate on Windows). The link is resolved against the document path with
/// its non-Unicode parts replaced by U+FFFD, so the document's root (device prefixes, `\??\`,
/// shares and their boundary, on every platform) is held to the rules applied to a Unicode document
/// path. The native join is returned only when it names the same components as that result; when
/// the platform splits the document path differently (a `\` inside a Unix name), it is refused.
pub(super) fn resolve_native(raw: &str, doc: &Path, comps: &[String]) -> Result<PathBuf, Refused> {
    let lossy = doc.to_string_lossy();
    let expected = resolve(raw, Some(Path::new(lossy.as_ref())))?;
    let native = join_native(doc, comps)?;
    let parts = |p: &Path| -> Vec<String> {
        p.to_string_lossy()
            .split(is_sep)
            .filter(|c| !c.is_empty() && *c != ".")
            .map(str::to_string)
            .collect()
    };
    if parts(&native) == parts(&expected) {
        Ok(native)
    } else {
        Err(Refused::Invalid)
    }
}

/// Join a relative link's components to a non-Unicode document's folder with the platform's own
/// path rules, folding `.` and `..` as [`normalize`] does: a folder with a root (`/`, `C:\`, a
/// share) may not be climbed above, and a relative one keeps leading `..`.
pub(super) fn join_native(doc: &Path, comps: &[String]) -> Result<PathBuf, Refused> {
    let folder = doc.parent().unwrap_or_else(|| Path::new(""));
    let link = comps.iter().map(|c| match c.as_str() {
        "." => Component::CurDir,
        ".." => Component::ParentDir,
        name => Component::Normal(OsStr::new(name)),
    });
    let mut root = PathBuf::new();
    let mut names: Vec<&OsStr> = Vec::new();
    for c in folder.components().chain(link) {
        match c {
            Component::Prefix(_) | Component::RootDir => root.push(c),
            Component::CurDir => {}
            Component::ParentDir => match names.last() {
                Some(last) if *last != OsStr::new("..") => {
                    names.pop();
                }
                _ if root.has_root() => return Err(Refused::Invalid),
                _ => names.push(c.as_os_str()),
            },
            Component::Normal(name) => names.push(name),
        }
    }
    root.extend(names);
    Ok(root)
}
