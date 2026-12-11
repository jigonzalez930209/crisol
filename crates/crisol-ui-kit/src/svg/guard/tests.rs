use super::*;

const DEPTH: usize = 256;

fn too_deep(svg: &str) -> bool {
    deeper_than(svg, DEPTH)
}

fn expansion_too_large(svg: &str) -> bool {
    entities_expand_past(svg, MAX_ENTITY_EXPANSION)
}

#[test]
fn a_repeated_large_entity_is_too_large_and_a_namespace_entity_is_not() {
    let big = "x".repeat(1 << 20);
    let refs = "&a;".repeat(20);
    let bomb =
        format!("<!DOCTYPE svg [<!ENTITY a \"{big}\">]><svg xmlns=\"http://www.w3.org/2000/svg\" id=\"{refs}\"/>");
    assert!(expansion_too_large(&bomb));
    let nested = format!(
        "<!DOCTYPE svg [<!ENTITY a \"{big}\"><!ENTITY b \"{}\">]><svg id=\"{}\"/>",
        "&a;".repeat(8),
        "&b;".repeat(8)
    );
    assert!(expansion_too_large(&nested));
    let ns = "<!DOCTYPE svg [<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">]><svg xmlns=\"&ns_svg;\"/>";
    assert!(!expansion_too_large(ns));
    assert!(!expansion_too_large("<svg a=\"&amp;&#10;\"/>"));
    // Many `&`s with no `;` after them are read in linear time.
    let ampersands = format!(
        "<!DOCTYPE svg [<!ENTITY a \"x\">]><svg id=\"{}\"/>",
        "&".repeat(1 << 20)
    );
    let start = std::time::Instant::now();
    assert!(!expansion_too_large(&ampersands));
    // A quadratic read would take hours; the bound is loose for a loaded machine.
    assert!(
        start.elapsed() < std::time::Duration::from_secs(120),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn an_entity_holding_markup_is_found_and_a_namespace_entity_is_not() {
    assert!(entity_holds_markup(
        "<!DOCTYPE svg [<!ENTITY a \"<g><rect/></g>\">]><svg>&a;</svg>"
    ));
    assert!(entity_holds_markup(
        "<!DOCTYPE svg [<!ENTITY ns 'http://x'><!ENTITY b '<g/>'>]><svg/>"
    ));
    assert!(!entity_holds_markup(
        "<!DOCTYPE svg [<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">]><svg xmlns=\"&ns_svg;\"/>"
    ));
    assert!(!entity_holds_markup("<!DOCTYPE svg [<!ENTITY lt \"&#60;\">]><svg/>"));
    assert!(!entity_holds_markup("<svg><g/></svg>"));
}

fn wide(svg: &str) -> bool {
    too_wide(svg, MAX_ATTRIBUTES, MAX_ATTRIBUTE_WORK)
}

#[test]
fn an_element_with_thousands_of_attributes_is_too_wide() {
    let many = |n: usize| (0..n).map(|i| format!(" a{i}=\"1\"")).collect::<String>();
    assert!(!wide(&format!("<svg{}/>", many(4096))));
    assert!(wide(&format!("<svg><g{}/></svg>", many(4097))));
    assert!(
        !wide(&format!("<svg>{}</svg>", "<g a='1' b='2'/>".repeat(10_000))),
        "per element, not per file"
    );
    assert!(
        too_wide("<svg a='1' b='2' c='3'/>", 2, usize::MAX) && !too_wide("<svg a='1' b='2' c='3'/>", 3, usize::MAX)
    );
    assert!(
        !wide("<svg><!-- ' \" ' \" --><![CDATA[ '' \"\" ]]></svg>"),
        "quotes outside tags are no attributes"
    );
}

#[test]
fn attribute_work_is_bounded_over_the_whole_document_and_its_dtd() {
    let many = |n: usize| (0..n).map(|i| format!(" a{i}=\"1\"")).collect::<String>();
    let tag = format!("<g{}/>", many(4000));
    assert!(!wide(&format!("<svg>{}</svg>", tag.repeat(10))));
    assert!(
        wide(&format!("<svg>{}</svg>", tag.repeat(40))),
        "each element is within the limit, all together are not"
    );
    let dtd = format!("<!DOCTYPE svg [<!ENTITY e '<g{}/>'>]><svg>&e;</svg>", many(5000));
    assert!(wide(&dtd), "entities can hold elements");
    assert!(!wide(
        "<?xml version='1.0'?><!DOCTYPE svg [<!ENTITY ns 'http://www.w3.org/2000/svg'>]><svg/>"
    ));
}

#[test]
fn declarations_in_comments_and_long_names_cannot_hide_a_large_entity() {
    let big = "x".repeat(1 << 20);
    let refs = "&a;".repeat(20);
    let commented = format!("<!DOCTYPE svg [<!-- <!ENTITY a \"x\"> --><!ENTITY a \"{big}\">]><svg id=\"{refs}\"/>");
    assert!(expansion_too_large(&commented));
    let in_value = format!("<!DOCTYPE svg [<!ENTITY c \"<!ENTITY a 'x'>\"><!ENTITY a \"{big}\">]><svg id=\"{refs}\"/>");
    assert!(expansion_too_large(&in_value));
    let long = "n".repeat(MAX_NAME + 1);
    let long_name = format!("<!DOCTYPE svg [<!ENTITY {long} \"x\">]><svg id=\"&{long};\"/>");
    assert!(expansion_too_large(&long_name));
}

fn svg(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10">{body}</svg>"#
    )
}

/// `n` groups in one another around a rectangle.
fn groups(n: usize) -> String {
    format!("{}<rect width='1' height='1'/>{}", "<g>".repeat(n), "</g>".repeat(n))
}

#[test]
fn elements_nest_up_to_the_cap() {
    // The root, the groups and the rectangle.
    let (at, past) = (svg(&groups(DEPTH - 2)), svg(&groups(DEPTH - 1)));
    assert!(!too_deep(&at));
    assert!(too_deep(&past));
    assert!(too_deep(&svg(&groups(200_000))), "any depth is measured");
    let ten = svg(&groups(8));
    assert!(!deeper_than(&ten, 10) && deeper_than(&ten, 9));
    assert!(!deeper_than("<svg/>", 1) && deeper_than("<svg/>", 0));
}

#[test]
fn the_text_is_measured_as_xml_reads_it() {
    let many = r#"<g a='>' b="<g>"><rect/></g>"#.repeat(500);
    assert!(
        !too_deep(&svg(&many)),
        "side by side, with `>` and tags in attribute values"
    );
    let hidden = format!("<!-- {0} --><![CDATA[{0}]]><?pi {0}?>", "<g>".repeat(500));
    assert!(
        !too_deep(&svg(&hidden)),
        "comments, character data and instructions hold no elements"
    );
    assert!(too_deep(&format!("<svg>{}", "<g>".repeat(DEPTH))), "never closed");
    assert!(
        !too_deep(&format!("{}<svg/>", "</g>".repeat(2 * DEPTH))),
        "ends without beginnings"
    );
    // Entities: namespaces as drawing apps declare them, and markup that would be read ten deep.
    let names = r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd" [ <!ENTITY ns_svg "http://www.w3.org/2000/svg"> ]>"#;
    assert!(!too_deep(&format!("{names}{}", svg(&groups(30)))));
    let tenth = DEPTH / 10 + 1;
    let bomb = format!(
        "<!DOCTYPE svg [ <!ENTITY a \"{}&a;{}\"> ]>",
        "<g>".repeat(tenth),
        "</g>".repeat(tenth)
    );
    assert!(too_deep(&format!("{bomb}<svg>&a;</svg>")));
    assert!(!too_deep(""));
}

/// Searches go over the markers, not the text: an embedded picture is left out of them, and
/// everything a search may need to find stays, a short `style` value included.
#[test]
fn the_markers_leave_out_every_data_url_and_keep_the_rest() {
    let picture = format!("data:image/png;base64,{}", "<use>display<script>".repeat(1000));
    let text = svg(&format!(
        r#"<image href="{picture}"/><image xlink:href='{picture}'/><rect style="display:none" data-x='1' d="M0 0h1"/><a HREF="DATA:text/plain,<g>"><g/></a>"#
    ));
    let scan = prescan(&text, DEPTH);
    assert!(!scan.too_deep);
    let markers = scan.markers.as_ref();
    assert!(
        !markers.contains("<use") && !markers.contains("script") && !markers.contains("base64"),
        "{markers}"
    );
    assert!(
        markers.contains(r#"href=""/>"#) && markers.contains("xlink:href=''/>") && markers.contains(r#"HREF="""#),
        "{markers}"
    );
    assert!(
        markers.contains(r#"style="display:none" data-x='1' d="M0 0h1""#) && markers.contains("<g/></a>"),
        "{markers}"
    );
    assert!(markers.len() < text.len() / 10);
    // Without one, the text itself is the markers, unchanged.
    let plain = svg("<rect width='1' height='1' style='fill:url(#p)'/>");
    assert!(matches!(prescan(&plain, DEPTH).markers, Cow::Borrowed(m) if m == plain));
    // A quote inside a comment or character data starts no value.
    let odd = svg(r#"<!-- "data:x --><![CDATA["data:y]]><rect/>"#);
    assert!(matches!(prescan(&odd, DEPTH).markers, Cow::Borrowed(_)));
    // Nor does one in the document type: an entity's value is markup the tree will hold.
    let entity = format!(
        r#"<!DOCTYPE svg [<!ENTITY e "data:<script href='a.js'/>">]>{}"#,
        svg("<g>&e;</g>")
    );
    assert!(matches!(prescan(&entity, DEPTH).markers, Cow::Borrowed(_)));
    // In a style or a paint, the data URL of a `url(…)` alone, up to its quote or `)`; what
    // follows it stays.
    let styled = svg(&format!(
        r#"<rect style="fill:url(data:image/png;base64,{0});display:none"/><rect fill='url( "{1}" )' stroke="URL(DATA:x)"/>"#,
        "script".repeat(500),
        picture
    ));
    let markers = prescan(&styled, DEPTH).markers.into_owned();
    assert!(
        !markers.contains("script") && !markers.contains("base64") && !markers.contains("DATA:"),
        "{markers}"
    );
    assert!(
        markers.contains(r#"style="fill:url();display:none""#)
            && markers.contains(r#"fill='url( "" )' stroke="URL()""#),
        "{markers}"
    );
    // A `url(…)` that does not hold a data URL, or never closes inside its value, is kept.
    let kept = svg(r#"<rect style="fill:url(#p);stroke:url( data:x" fill="url('data:y)"/><rect fill="url("data:z)"/>"#);
    assert!(matches!(prescan(&kept, DEPTH).markers, Cow::Borrowed(_)));
    // Past the cap, nothing more is read.
    assert!(prescan(&svg(&groups(DEPTH)), DEPTH).too_deep);
}
