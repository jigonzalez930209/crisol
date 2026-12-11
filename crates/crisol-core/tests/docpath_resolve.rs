//! `docpath::resolve` and `resolve_absolute`: where a stored path leads.

use std::path::Path;

use crisol_core::docpath::{Refused, resolve, resolve_absolute};

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

#[test]
fn resolve_joins_relative_paths_to_the_document_folder() {
    let doc = Path::new(r"C:\docs\report\a.doc");
    let ok = |raw: &str| slashed(&resolve(raw, Some(doc)).unwrap());
    assert_eq!(
        resolve(r"img\x.png", Some(doc)).unwrap(),
        Path::new(r"C:\docs\report\img\x.png")
    );
    assert_eq!(ok("img/x.png"), "C:/docs/report/img/x.png");
    assert_eq!(ok("./x.png"), "C:/docs/report/x.png");
    assert_eq!(ok("../shared/x.png"), "C:/docs/shared/x.png");
    assert_eq!(ok(r"\x.png"), "C:/x.png");
    assert_eq!(ok("C:x.png"), "C:/docs/report/x.png");
    assert_eq!(ok("D:x.png"), "D:x.png");
    assert_eq!(ok(r"D:\x.png"), "D:/x.png");
    assert_eq!(resolve(r"..\..\..\x.png", Some(doc)), Err(Refused::Invalid));

    let unix = Path::new("/home/u/docs/a.doc");
    assert_eq!(
        slashed(&resolve("img/x.png", Some(unix)).unwrap()),
        "/home/u/docs/img/x.png"
    );
    assert_eq!(
        slashed(&resolve(r"img\x.png", Some(unix)).unwrap()),
        "/home/u/docs/img/x.png"
    );
    assert_eq!(slashed(&resolve("../x.png", Some(unix)).unwrap()), "/home/u/x.png");

    let verbatim = Path::new(r"\\?\C:\docs\a.doc");
    assert_eq!(
        resolve("img/../x.png", Some(verbatim)).unwrap(),
        Path::new(r"\\?\C:\docs\x.png")
    );

    assert_eq!(ok(r"C:..\x.png"), "C:/docs/x.png");
    assert_eq!(ok(r"C:..\..\x.png"), "C:/x.png");
    assert_eq!(
        resolve(r"C:..\..\x.png", Some(Path::new(r"C:\docs\a.doc"))),
        Err(Refused::Invalid)
    );
    assert_eq!(ok(r"./\\host\share\x.png"), "C:/docs/report/host/share/x.png");
    assert_eq!(ok(r"C:\\host\share"), "C:/host/share");
    assert_eq!(resolve("jar:x.jar!/a.png", Some(doc)), Err(Refused::Url));
    if cfg!(windows) {
        assert_eq!(resolve("chapter1:intro.png", Some(doc)), Err(Refused::Url));
        assert_eq!(resolve("img/fig:1.png", Some(doc)), Err(Refused::Invalid));
    } else {
        assert_eq!(ok("chapter1:intro.png"), "C:/docs/report/chapter1:intro.png");
        assert_eq!(ok("img/fig:1.png"), "C:/docs/report/img/fig:1.png");
    }
    // The document's own name may contain colons.
    let colon_doc = Path::new("/home/u/a:b/c:d.doc");
    assert_eq!(
        slashed(&resolve("x.png", Some(colon_doc)).unwrap()),
        "/home/u/a:b/x.png"
    );

    assert_eq!(slashed(&resolve("img/x.png", None).unwrap()), "img/x.png");
    assert_eq!(slashed(&resolve("../x.png", None).unwrap()), "../x.png");
}

#[test]
fn resolve_allows_only_the_document_share() {
    let doc = Path::new(r"\\Server\Share\docs\a.doc");
    assert_eq!(
        resolve(r"img\x.png", Some(doc)).unwrap(),
        Path::new(r"\\Server\Share\docs\img\x.png")
    );
    assert_eq!(
        resolve(r"\x.png", Some(doc)).unwrap(),
        Path::new(r"\\Server\Share\x.png")
    );
    assert_eq!(
        resolve(r"\\server\share\img\x.png", Some(doc)).unwrap(),
        Path::new(r"\\server\share\img\x.png")
    );
    assert!(resolve("//SERVER/SHARE/img/x.png", Some(doc)).is_ok());
    assert!(resolve(r"\\?\UNC\server\share\x.png", Some(doc)).is_ok());
    assert!(resolve("file://localhost//server/share/x.png", Some(doc)).is_ok());

    assert_eq!(resolve(r"\\other\share\x.png", Some(doc)), Err(Refused::Network));
    assert_eq!(resolve(r"\\server\other\x.png", Some(doc)), Err(Refused::Network));
    assert_eq!(
        resolve(r"\\server\share\..\other\x.png", Some(doc)),
        Err(Refused::Invalid)
    );
    assert_eq!(resolve(r"..\..\..\x.png", Some(doc)), Err(Refused::Invalid));
    assert_eq!(resolve("file://server/share/x.png", Some(doc)), Err(Refused::Network));
    assert_eq!(resolve(r"\\server\share\nul", Some(doc)), Err(Refused::Device));

    let verbatim = Path::new(r"\\?\UNC\server\share\docs\a.doc");
    assert_eq!(
        resolve("img/x.png", Some(verbatim)).unwrap(),
        Path::new(r"\\?\UNC\server\share\docs\img\x.png")
    );
    assert!(resolve(r"\\server\share\x.png", Some(verbatim)).is_ok());

    let local = Path::new(r"C:\docs\a.doc");
    assert_eq!(resolve(r"\\server\share\x.png", Some(local)), Err(Refused::Network));
    assert_eq!(resolve(r"\\server\share\x.png", None), Err(Refused::Network));
}

#[test]
fn resolve_file_urls() {
    let doc = Path::new(r"C:\docs\a.doc");
    let ok = |raw: &str| slashed(&resolve(raw, Some(doc)).unwrap());
    assert_eq!(ok("file:///D:/My%20Pictures/x.png"), "D:/My Pictures/x.png");
    assert_eq!(ok("file:///D:/a%23b.png#frag"), "D:/a#b.png");
    assert_eq!(ok("file:img/x.png"), "C:/docs/img/x.png");
    assert_eq!(
        slashed(&resolve("file:///home/u/x.png", None).unwrap()),
        "/home/u/x.png"
    );
    assert_eq!(ok("file://C:/x.png"), "C:/x.png");
    assert_eq!(ok("file://d|/x.png"), "d:/x.png");
    assert_eq!(ok("file:///C:/caf%E9.png"), "C:/café.png");
    assert_eq!(ok("file:///C:/caf%C3%A9.png"), "C:/café.png");
    assert_eq!(ok("file:///C:/caf%E9/na%C3%AFve%80.png"), "C:/café/naïve€.png");
    assert_eq!(resolve("file://localhost", Some(doc)), Err(Refused::Invalid));
    assert_eq!(resolve("file://", Some(doc)), Err(Refused::Invalid));

    assert_eq!(resolve("file://host/s/x.png", Some(doc)), Err(Refused::Network));
    assert_eq!(resolve("file:%5C%5Chost%5Cs%5Cx.png", Some(doc)), Err(Refused::Network));
    assert_eq!(resolve("file:///%5C%5Chost/s/x.png", Some(doc)), Err(Refused::Network));
    assert_eq!(resolve("file:////./pipe/x", Some(doc)), Err(Refused::Device));
    assert_eq!(resolve("https://host/x.png", Some(doc)), Err(Refused::Url));
}

#[test]
fn resolve_refuses_device_documents_and_paths() {
    let doc = Path::new(r"\\?\GLOBALROOT\Device\X\a.doc");
    assert_eq!(resolve("x.png", Some(doc)), Err(Refused::Device));
    assert_eq!(resolve(r"C:\x.png", Some(doc)).unwrap(), Path::new(r"C:\x.png"));
    assert_eq!(
        resolve(r"\\.\pipe\x", Some(Path::new(r"C:\a.doc"))),
        Err(Refused::Device)
    );
}

#[test]
fn resolve_absolute_refuses_results_that_are_not_absolute() {
    for raw in ["img/x.png", "../x.png", "x.png", "file:img/x.png"] {
        assert!(resolve(raw, None).is_ok(), "{raw:?}");
        assert_eq!(resolve_absolute(raw, None), Err(Refused::Invalid), "{raw:?}");
    }
    assert_eq!(resolve_absolute(r"\\h\s\x.png", None), Err(Refused::Network));
    assert_eq!(resolve_absolute("https://h/x.png", None), Err(Refused::Url));

    let unix = Path::new("/home/u/docs/a.doc");
    let ok = |raw: &str, doc: Option<&Path>| slashed(&resolve_absolute(raw, doc).unwrap());
    let win = Path::new(r"C:\docs\a.doc");
    if cfg!(windows) {
        assert_eq!(ok("img/x.png", Some(win)), "C:/docs/img/x.png");
        assert_eq!(ok(r"C:\x.png", None), "C:/x.png");
        assert_eq!(ok("file:///C:/x.png", None), "C:/x.png");
        assert_eq!(ok(r"\\?\C:\x.png", None), "//?/C:/x.png");
        assert_eq!(resolve_absolute(r"\x.png", None), Err(Refused::Invalid));
        assert_eq!(resolve_absolute("C:x.png", None), Err(Refused::Invalid));
        assert_eq!(resolve_absolute("D:x.png", Some(win)), Err(Refused::Invalid));
    } else {
        // A Unix document path is rooted but not absolute on Windows, where `resolve_absolute`
        // rightly refuses the result; the Windows arm above covers the same cases with a drive.
        assert_eq!(ok("img/x.png", Some(unix)), "/home/u/docs/img/x.png");
        assert_eq!(ok("../x.png", Some(unix)), "/home/u/x.png");
        assert_eq!(ok("file:///home/u/x.png", None), "/home/u/x.png");
        assert_eq!(ok("/x.png", None), "/x.png");
        let catalog = Some(Path::new("/Users/a/Pictures/Lightroom/cat.lrcat"));
        assert_eq!(ok("../2024:05/a.jpg", catalog), "/Users/a/Pictures/2024:05/a.jpg");
        assert_eq!(ok("/Users/a/2024:05/x.jpg", None), "/Users/a/2024:05/x.jpg");
        assert_eq!(resolve_absolute("view-source:x", catalog), Err(Refused::Url));
        assert_eq!(resolve_absolute("img/x.png", Some(win)), Err(Refused::Invalid));
        assert_eq!(resolve_absolute(r"C:\x.png", None), Err(Refused::Invalid));
    }
}

#[test]
fn refusals_have_messages() {
    for r in [Refused::Network, Refused::Device, Refused::Url, Refused::Invalid] {
        assert!(!r.to_string().is_empty());
    }
}

#[cfg(unix)]
#[test]
fn a_non_unicode_document_path_keeps_the_namespace_rules() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let doc = Path::new(OsStr::from_bytes(b"/home/u/\xff/a.doc"));
    assert_eq!(
        resolve("img/x.png", Some(doc)).unwrap(),
        Path::new(OsStr::from_bytes(b"/home/u/\xff/img/x.png"))
    );
    let device = Path::new(OsStr::from_bytes(b"/??/\xff/a.doc"));
    assert_eq!(resolve("x.png", Some(device)), Err(Refused::Device));
    assert_eq!(resolve("x.png", Some(Path::new("/??/u/a.doc"))), Err(Refused::Device));
    for doc in [
        &b"\\??\\C:\\\xff\\a.doc"[..],
        b"\\\\.\\COM1\\\xff\\a.doc",
        b"//./COM1/\xff/a.doc",
    ] {
        assert_eq!(
            resolve("x.png", Some(Path::new(OsStr::from_bytes(doc)))),
            Err(Refused::Device),
            "{doc:?}"
        );
    }
    // A share is the link's boundary, as for a Unicode document path.
    let share = Path::new(OsStr::from_bytes(b"//server/share/\xff/a.doc"));
    assert_eq!(
        resolve("../x.png", Some(share)).unwrap(),
        Path::new("//server/share/x.png")
    );
    assert_eq!(resolve("../../x.png", Some(share)), Err(Refused::Invalid));
    // A `\\` inside a native name splits the Unicode path but not the native one: a folder that
    // the two agree on is kept, a document name they split differently is refused.
    let folder = Path::new(OsStr::from_bytes(b"/home/u/a\\b/\xff.doc"));
    assert_eq!(
        resolve("x.png", Some(folder)).unwrap(),
        Path::new(OsStr::from_bytes(b"/home/u/a\\b/x.png"))
    );
    let name = Path::new(OsStr::from_bytes(b"/home/u/a\xff\\b.doc"));
    assert_eq!(resolve("x.png", Some(name)), Err(Refused::Invalid));
    // `.` and `..` in the document's folder are folded as for a Unicode document path.
    let dotted = Path::new(OsStr::from_bytes(b"/home/./x/../u/\xff/a.doc"));
    assert_eq!(
        resolve("../y/x.png", Some(dotted)).unwrap(),
        Path::new("/home/u/y/x.png")
    );
    assert_eq!(resolve("../../../../x.png", Some(dotted)), Err(Refused::Invalid));
    let relative = Path::new(OsStr::from_bytes(b"\xff/a.doc"));
    assert_eq!(resolve("../../x.png", Some(relative)).unwrap(), Path::new("../x.png"));
    // A `..` that climbs out of a name holding a `\` on Unix does not leave the share unnoticed.
    let climb = Path::new(OsStr::from_bytes(b"//server/share/a\\b/../../\xff/a.doc"));
    assert_eq!(resolve("x.png", Some(climb)), Err(Refused::Invalid));
}

#[cfg(windows)]
#[test]
fn a_non_unicode_document_path_keeps_the_namespace_rules() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    let native = |s: &str| {
        // An unpaired surrogate in the folder name makes the path non-Unicode.
        let mut w: Vec<u16> = s.encode_utf16().collect();
        let at = w.iter().rposition(|c| *c == u16::from(b'\\')).unwrap_or(0);
        w.insert(at, 0xD800);
        std::path::PathBuf::from(OsString::from_wide(&w))
    };
    assert_eq!(
        resolve("x.png", Some(native(r"C:\docs\a.doc").as_path())).unwrap(),
        native(r"C:\docs\x.png")
    );
    let share = native(r"\\server\share\docs\a.doc");
    assert_eq!(
        resolve("x.png", Some(share.as_path())).unwrap(),
        native(r"\\server\share\docs\x.png")
    );
    assert_eq!(resolve(r"..\..\x.png", Some(share.as_path())), Err(Refused::Invalid));
    let dotted = native(r"C:\a\..\.\docs\a.doc");
    assert_eq!(
        resolve("x.png", Some(dotted.as_path())).unwrap(),
        native(r"C:\docs\x.png")
    );
    assert_eq!(
        resolve(r"..\y\x.png", Some(dotted.as_path())).unwrap(),
        Path::new(r"C:\y\x.png")
    );
    assert_eq!(resolve(r"..\..\x.png", Some(dotted.as_path())), Err(Refused::Invalid));
    for doc in [
        r"\\.\COM1\docs\a.doc",
        r"\\?\GLOBALROOT\Device\docs\a.doc",
        r"\??\C:\docs\a.doc",
    ] {
        assert_eq!(
            resolve("x.png", Some(native(doc).as_path())),
            Err(Refused::Device),
            "{doc}"
        );
    }
}
