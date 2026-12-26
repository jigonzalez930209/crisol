#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use super::*;

const DEPTH: usize = 256;

fn svg(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10">{body}</svg>"#
    )
}

/// `n` groups in one another around a rectangle.
fn groups(n: usize) -> String {
    format!("{}<rect width='1' height='1'/>{}", "<g>".repeat(n), "</g>".repeat(n))
}

fn deep(svg: &str) -> bool {
    height(&roxmltree::Document::parse(svg).unwrap(), DEPTH)
        .unwrap()
        .is_none()
}

fn resolvers() -> usvg::Resolvers<'static> {
    usvg::Resolvers {
        image_href: image_resolver(Limits::default()),
        ..Default::default()
    }
}

/// A limit small enough for usvg to convert on a test thread's stack.
fn shallow() -> Limits {
    Limits {
        depth: 24,
        ..Limits::default()
    }
}

fn try_parse(svg: &str, limits: &Limits) -> Result<usvg::Tree, Error> {
    parse(svg.as_bytes(), limits, &usvg::Options::default(), &resolvers())
}

/// Every image in the tree, as whether it is an SVG document, nested ones after their parent.
fn images(group: &usvg::Group, out: &mut Vec<bool>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => images(g, out),
            usvg::Node::Image(image) => match image.kind() {
                usvg::ImageKind::SVG(tree) => {
                    out.push(true);
                    images(tree.root(), out);
                }
                _ => out.push(false),
            },
            _ => {}
        }
    }
}

/// `<image>` showing the SVG text `inner` as a data URL.
fn embed(inner: &str) -> String {
    let encoded: String = inner
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!(r#"<image width="5" height="5" xlink:href="data:image/svg+xml,{encoded}"/>"#)
}

#[test]
fn an_svg_and_an_svgz_parse_to_the_same_tree() {
    let text = svg("<g><rect width='4' height='2' fill='red'/></g>");
    let tree = try_parse(&text, &shallow()).unwrap();
    assert_eq!((tree.size().width(), tree.size().height()), (10.0, 10.0));
    assert_eq!(tree.root().children().len(), 1);
    let packed = parse(
        &svgz::compress(text.as_bytes()),
        &shallow(),
        &usvg::Options::default(),
        &resolvers(),
    )
    .unwrap();
    assert_eq!(packed.root().children().len(), 1);
    assert_eq!(super::text(text.as_bytes(), &shallow()).unwrap(), text);
    assert_eq!(
        parse_text(&text, &shallow(), &usvg::Options::default(), &resolvers())
            .unwrap()
            .root()
            .children()
            .len(),
        1
    );
}

#[test]
fn every_limit_refuses_the_file_past_it() {
    let text = svg(&groups(4));
    // Bytes, plain and unpacked.
    let small = Limits {
        bytes: text.len() - 1,
        ..shallow()
    };
    assert_eq!(
        try_parse(&text, &small).err(),
        Some(Error::Text(svgz::Error::TooLarge(text.len() - 1)))
    );
    assert_eq!(
        parse(
            &svgz::compress(text.as_bytes()),
            &small,
            &usvg::Options::default(),
            &resolvers()
        )
        .err(),
        Some(Error::Text(svgz::Error::TooLarge(text.len() - 1)))
    );
    assert!(matches!(
        parse_text(&text, &small, &usvg::Options::default(), &resolvers()),
        Err(Error::Text(_))
    ));
    assert!(
        try_parse(
            &text,
            &Limits {
                bytes: text.len(),
                ..shallow()
            }
        )
        .is_ok()
    );
    // Depth in the text: the root, four groups and the rectangle are six levels.
    assert!(try_parse(&text, &Limits { depth: 6, ..shallow() }).is_ok());
    assert_eq!(
        try_parse(&text, &Limits { depth: 5, ..shallow() }).err(),
        Some(Error::TooDeep(5))
    );
    // Depth by reference: no element is nested, each <use> holds the next.
    let chain: String = (0..20)
        .map(|i| format!("<g id='g{i}'><use xlink:href='#g{}'/></g>", i + 1))
        .collect();
    let uses = svg(&format!(
        "<defs>{chain}<rect id='g20' width='1' height='1'/></defs><use xlink:href='#g0'/>"
    ));
    assert!(!guard::deeper_than(&uses, 24));
    assert_eq!(try_parse(&uses, &shallow()).err(), Some(Error::TooDeep(24)));
    // Attributes on one element.
    let wide = svg(&format!(
        "<g{}/>",
        (0..40).map(|i| format!(" a{i}='1'")).collect::<String>()
    ));
    assert!(
        try_parse(
            &wide,
            &Limits {
                attributes: 40,
                ..shallow()
            }
        )
        .is_ok()
    );
    assert_eq!(
        try_parse(
            &wide,
            &Limits {
                attributes: 39,
                ..shallow()
            }
        )
        .err(),
        Some(Error::TooWide(39))
    );
    assert_eq!(
        try_parse(
            &wide,
            &Limits {
                attribute_work: 1000,
                ..shallow()
            }
        )
        .err(),
        Some(Error::TooWide(4096))
    );
    // Entities.
    let bomb = format!(
        "<!DOCTYPE svg [<!ENTITY a \"{}\">]>{}",
        "x".repeat(1000),
        svg(&format!("<title>{}</title>", "&a;".repeat(10)))
    );
    assert_eq!(
        try_parse(
            &bomb,
            &Limits {
                entity_bytes: 9_999,
                ..shallow()
            }
        )
        .err(),
        Some(Error::Entities)
    );
    assert!(
        try_parse(
            &bomb,
            &Limits {
                entity_bytes: 10_000,
                ..shallow()
            }
        )
        .is_ok()
    );
    // XML nodes.
    assert!(matches!(
        try_parse(
            &svg(&"<g/>".repeat(100)),
            &Limits {
                xml_nodes: 50,
                ..shallow()
            }
        ),
        Err(Error::Xml(_))
    ));
    // Not XML, and XML that is not an SVG.
    assert!(matches!(try_parse("<svg", &shallow()), Err(Error::Xml(_))));
    assert!(matches!(try_parse("<html/>", &shallow()), Err(Error::Parse(_))));
    assert!(matches!(
        parse(&[0xfe, 0xff, 0xd8], &shallow(), &usvg::Options::default(), &resolvers()),
        Err(Error::Text(svgz::Error::Encoding))
    ));
}

mod references;
