//! `docpath::classify` and `is_local`: which stored paths count as local.

use crisol_core::docpath::{PathKind, classify, is_local};

fn check(kind: PathKind, cases: &[&str]) {
    for raw in cases {
        assert_eq!(classify(raw), kind, "{raw:?}");
        assert_eq!(is_local(raw), kind == PathKind::Local, "{raw:?}");
    }
}

#[test]
fn local_paths() {
    check(
        PathKind::Local,
        &[
            r"C:\x",
            "C:/x",
            r"c:\Users\me\Pictures\a.png",
            r"\\?\C:\x",
            r"\\?\C:\",
            r"\\?\D:\long\folder\file.txt.",
            "/home/u/x",
            "/",
            "img/a.png",
            r"img\a.png",
            "./a.png",
            "../shared/a.png",
            "C:x",
            "C:",
            r"\x",
            "console.txt",
            "nul_report.txt",
            "com10.txt",
            "lpt.txt",
            "auxiliary/a.png",
            "file:///C:/x/a.png",
            "file:///home/u/a.png",
            "file://localhost/C:/x",
            "FILE://LOCALHOST/home/u/x",
            "file:/C|/x",
            "file:///C:/My%20Pictures/a.png",
            "file:img/a.png",
            "file://C:/x",
            "file://c|/x",
            r"file:\\C:\x",
            "file:///C:/caf%E9.png",
            "file:///C:/%FF",
            r"C:\\host\share",
            r"./\\host\share\x",
            "D:/x",
            "z:",
            "file:///D:",
            r"\\?\Z:\x",
        ],
    );
}

#[test]
fn network_paths() {
    check(
        PathKind::Network,
        &[
            r"\\h\s",
            r"\\h\s\x.png",
            "//h/s/x.png",
            r"\/h\s",
            r"/\h\s",
            r"\\h",
            r"\\",
            r"\\\h\s",
            r"\\?\UNC\h\s\x",
            r"\\?\unc\h\s",
            "//?/UNC/h/s/x",
            r"\\.\UNC\h\s\x",
            r"\\h@SSL\s\x",
            r"\\h@80\s\x",
            r"\\h@SSL@443\DavWWWRoot\x",
            "file://h/s/x.png",
            "file:////h/s/x.png",
            r"file:\\h\s\x.png",
            "file:%5C%5Ch%5Cs%5Cx.png",
            "file:///%5C%5Ch/s/x.png",
            "file://%5C%5Ch/s",
            "file:%2F%2Fh/s/x",
        ],
    );
}

#[test]
fn device_paths() {
    check(
        PathKind::Device,
        &[
            r"\\.\C:",
            r"\\.\PhysicalDrive0",
            r"\\.\pipe\x",
            "//./pipe/x",
            r"\\.",
            r"\??\C:\x",
            "/??/C:/x",
            r"\??",
            r"\\?",
            r"\\?\",
            r"\\?\C:",
            r"\\?\C:x",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\x",
            r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\x",
            "//?/C:/x",
            r"\/?\C:\x",
            r"/\?\C:\x",
            r"\\?/C:\x",
            "CON",
            "con.txt",
            "Nul",
            "nul.tar.gz",
            "PRN...",
            "aux .png",
            "COM1",
            "com9.log",
            "COM¹",
            "LPT1",
            "lpt9.txt",
            "CONIN$",
            "conout$",
            "NUL:",
            r"C:\docs\nul",
            "img/CON/a.png",
            r"\\?\C:\docs\con.txt",
            "file:///C:/nul",
        ],
    );
}

#[test]
fn url_links() {
    check(
        PathKind::Url,
        &[
            "http://h/x.png",
            "https://h/x.png",
            "HTTPS://h/x.png",
            "ms-word:ofe|u|https://h/x.docx",
            "smb://h/s/x",
            "webdav://h/x",
            "mailto:a@b",
            "svn+ssh://h/x",
            "file:http://h/x",
            r"http:\\h\x",
            "data:image/png;base64,AAAA",
            "javascript:alert(1)",
            "VBScript:x",
            "ms-excel:ofe|u|https://h/x.xlsx",
            "search-ms:query=x&crumb=location:\\\\h\\s",
            "shell:startup",
            "tel:123",
            "news:comp.lang.rust",
            "jar:file:///C:/x.jar!/a.png",
            "view-source:http://h/x",
            "view-source:x",
            "JAR:x.jar!/a.png",
            "file:jar:x",
            "mailto:a",
            "Data:2024/a.png",
            "ms-settings:x",
            "MS-Word:x",
            "svn+ssh:h/x",
            "git+https:h/x",
            "x-app:https://h/x",
            "x-app:ofe|u|https://h/x",
            "http:/h/x",
            "shell:",
            "ab:",
            "ab:/x",
        ],
    );
}

/// Starts with a scheme and a colon but does not look like a URL.
const SCHEME_LIKE_NAMES: &[&str] = &[
    "name:stream",
    "chapter1:intro.png",
    "x.png:stream",
    "ab:c",
    "a1+b-c.d:x",
    "Shoot: Day 1/a.jpg",
    "notes:v2.pdf",
    "Photos:2024/a.jpg",
];

/// A colon inside a name other than a leading drive.
const COLON_NAMES: &[&str] = &[
    "..:",
    ".:x",
    r"C:\a\..:x",
    r"\\?\C:\a\..:x",
    "a/b:c.png",
    "img/fig:1.png",
    r"C:\x:stream",
    r"C:\a\.b:c",
    "C:x:y",
    "C::x",
    "/home/u/a:b",
    "file:///C:/a:b",
    "file:///C:/a%3Ab",
    r"\\?\C:\a:b",
    ":x",
    "1a:b",
    "./ab:c",
    "2024:05/a.jpg",
    "Photos/2024:05/a.jpg",
    "/Users/a/2024:05/x.jpg",
    "file:///Users/a/2024:05/x.jpg",
];

#[test]
fn colons_in_names_are_refused_only_on_windows() {
    if cfg!(windows) {
        check(PathKind::Url, SCHEME_LIKE_NAMES);
        check(PathKind::Invalid, COLON_NAMES);
    } else {
        check(PathKind::Local, SCHEME_LIKE_NAMES);
        check(PathKind::Local, COLON_NAMES);
    }
}

#[test]
fn invalid_paths() {
    check(
        PathKind::Invalid,
        &[
            "",
            "a\0b",
            "a\nb",
            "a\tb",
            "a\u{7f}",
            "a\u{85}b",
            "file:",
            "file:///C:/a%00b",
            "file:///C:/a%0Ab",
            r"C:\..\x",
            r"C:\a\..\..\x",
            "/..",
            r"\\?\C:\a\..\b",
            r"\\?\C:\a\.\b",
            r"\\?\C:\a/b",
            r"\\?\C:\a\\b",
            r"C:\a\.. \b",
            r"C:\a\...\b",
            "a/. /b",
            "file://",
            "file://localhost",
            "file://?x",
            "file:#x",
            "file:///C:/%81",
            "a\u{FF3C}b",
            "\\\u{FF3C}h\\s",
            "a\u{FF0F}b",
            "a\u{2215}b",
            "a\u{29F5}b",
            "file:///C:/a%EF%BC%BCb",
        ],
    );
}
