//! Checks on SVG text made before any XML reader sees it.
//!
//! XML readers and SVG converters read elements by recursion and expand a document type's
//! entities with no total limit, so a short hostile file can overflow the stack (an abort, not
//! an error) or allocate far more than it holds. [`prescan`] measures how deep the elements nest
//! in one pass over the text; [`entities_expand_past`] bounds what the entity references expand
//! to; [`too_wide`] bounds the attributes an element has. All read the text as it is written and
//! never build a tree.

use std::borrow::Cow;
use std::collections::HashMap;

/// The most text the references to entities may expand to in all (bytes), as a limit for
/// [`entities_expand_past`]: far more than the namespace entities drawing apps declare.
pub const MAX_ENTITY_EXPANSION: usize = 16 << 20;

/// How deep entities that refer to entities are followed (XML readers' own limits are lower).
const MAX_NESTING: u32 = 16;

/// The longest entity name a reference is looked for with ([`references`]).
const MAX_NAME: usize = 256;

/// The internal general entities declared in `svg`: name → every value declared for it. Text that
/// only looks like a declaration (in a comment, or in another entity's value) is kept too: the
/// largest value counts, so it can only make the estimate larger.
fn declared(svg: &str) -> HashMap<&str, Vec<&str>> {
    let mut map: HashMap<&str, Vec<&str>> = HashMap::new();
    for (at, _) in svg.match_indices("<!ENTITY") {
        let rest = svg.get(at + "<!ENTITY".len()..).unwrap_or("").trim_start();
        // A parameter entity (`%`) isn't referenced as `&name;`.
        if rest.starts_with('%') {
            continue;
        }
        let Some(end) = rest.find(char::is_whitespace) else {
            continue;
        };
        let (name, rest) = rest.split_at(end);
        let rest = rest.trim_start();
        let Some(quote) = rest.chars().next().filter(|q| matches!(q, '"' | '\'')) else {
            continue;
        };
        let Some(value) = rest.get(1..).and_then(|r| r.split_once(quote)).map(|(v, _)| v) else {
            continue;
        };
        map.entry(name).or_default().push(value);
    }
    map
}

/// The names of the `&name;` references in `text`.
fn references(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('&').filter_map(|(at, _)| {
        let rest = text.get(at + 1..)?;
        // Look no further than the longest name: a file of `&`s without `;` would be read quadratically.
        let end = rest.bytes().take(MAX_NAME + 1).position(|b| b == b';')?;
        let name = rest.get(..end)?;
        (!name.is_empty() && name.len() <= MAX_NAME && !name.starts_with('#') && !name.contains(char::is_whitespace))
            .then_some(name)
    })
}

/// What entity `name` expands to (bytes), references in its value followed.
fn expanded<'a>(
    name: &'a str,
    entities: &HashMap<&'a str, Vec<&'a str>>,
    memo: &mut HashMap<&'a str, usize>,
    depth: u32,
) -> usize {
    if let Some(n) = memo.get(name) {
        return *n;
    }
    let Some(values) = entities.get(name) else { return 0 };
    if depth >= MAX_NESTING {
        return usize::MAX;
    }
    let mut most = 0usize;
    for value in values {
        let mut total = value.len();
        for inner in references(value) {
            total = total.saturating_add(expanded(inner, entities, memo, depth + 1));
        }
        most = most.max(total);
    }
    memo.insert(name, most);
    most
}

/// Whether the references to the entities `svg` declares expand to more than `most` bytes in
/// all. False for a file that declares none.
pub fn entities_expand_past(svg: &str, most: usize) -> bool {
    let entities = declared(svg);
    if entities.is_empty() {
        return false;
    }
    // A reference to a longer name isn't looked for: refuse such a declaration instead.
    if entities.keys().any(|name| name.len() > MAX_NAME) {
        return true;
    }
    let mut memo = HashMap::new();
    let mut total = 0usize;
    for name in references(svg) {
        total = total.saturating_add(expanded(name, &entities, &mut memo, 0));
        if total > most {
            return true;
        }
    }
    false
}

/// Whether the document type of `svg` declares an entity whose value holds markup (a `<`). Such
/// an entity becomes elements where it is referenced, so what the text shows of the tree is not
/// what a reader builds; drawing apps declare entities for namespace names only. A caller may
/// refuse these outright instead of counting them ([`prescan`] counts them ten times). Text that
/// only looks like a declaration (in a comment) counts too. `&#60;` is text, not markup.
pub fn entity_holds_markup(svg: &str) -> bool {
    declared(svg).values().flatten().any(|value| value.contains('<'))
}

/// The most attributes one element may have, as a limit for [`too_wide`]: real elements have a
/// few dozen at most, and SVG's attribute set is a few hundred names in total.
pub const MAX_ATTRIBUTES: usize = 4096;

/// The most the duplicate-attribute checks of an XML reader may cost over a whole document, as
/// a limit for [`too_wide`]: the sum of each element's attribute count squared (a real file
/// with 100,000 elements of 20 attributes is 40 million).
pub const MAX_ATTRIBUTE_WORK: usize = 1 << 28;

/// Whether an element of `svg` has more than `most` attributes, or all elements cost more than
/// `most_work` (the sum of each element's attribute count squared). An XML reader checks each
/// attribute against the earlier ones on its element, so an element with millions of them is
/// quadratic work before any other limit applies. Counted as quoted values per start tag,
/// before a reader sees them; the declarations of a document type count as one element, as
/// entities can hold elements.
pub fn too_wide(svg: &str, most: usize, most_work: usize) -> bool {
    let data = svg.as_bytes();
    let find = |from: usize, pat: &[u8]| -> usize {
        data.get(from..)
            .and_then(|r| r.windows(pat.len()).position(|w| w == pat))
            .map_or(data.len(), |p| from + p + pat.len())
    };
    let (mut i, mut work) = (0usize, 0usize);
    let mut over = |attrs: usize| {
        work = work.saturating_add(attrs.saturating_mul(attrs));
        attrs > most || work > most_work
    };
    while let Some(off) = data.get(i..).and_then(|r| r.iter().position(|b| *b == b'<')) {
        i += off;
        let rest = data.get(i..).unwrap_or(&[]);
        if rest.starts_with(b"<!--") {
            i = find(i + 4, b"-->");
        } else if rest.starts_with(b"<![CDATA[") {
            i = find(i + 9, b"]]>");
        } else if rest.starts_with(b"<!DOCTYPE") {
            // To the `]>` closing its subset (the first `>` when it has none).
            let end = match (
                rest.iter().position(|b| *b == b'['),
                rest.iter().position(|b| *b == b'>'),
            ) {
                (Some(o), Some(g)) if o < g => find(i, b"]>"),
                _ => find(i, b">"),
            };
            let quotes = data
                .get(i..end)
                .unwrap_or(&[])
                .iter()
                .filter(|b| matches!(**b, b'"' | b'\''))
                .count();
            if over(quotes / 2) {
                return true;
            }
            i = end;
        } else if rest.starts_with(b"<?") || rest.starts_with(b"<!") || rest.starts_with(b"</") {
            i = find(i + 2, b">");
        } else {
            // A start tag: to its `>` outside quotes.
            let (mut quote, mut j, mut attrs) = (None, i + 1, 0usize);
            while let Some(&c) = data.get(j) {
                match quote {
                    Some(q) if c == q => quote = None,
                    Some(_) => {}
                    None if c == b'"' || c == b'\'' => {
                        quote = Some(c);
                        attrs += 1;
                    }
                    None if c == b'>' => break,
                    None => {}
                }
                j += 1;
            }
            if over(attrs) {
                return true;
            }
            i = j + 1;
        }
    }
    false
}

/// What one pass over the XML text of an SVG finds before any XML reader ([`prescan`]).
pub struct Prescan<'s> {
    /// Whether the elements nest deeper than the cap. The pass stops there.
    pub too_deep: bool,
    /// The text with each data URL in an element's attribute values left out: a `data:` value's
    /// quotes kept, a `url(…)`'s parentheses and quotes. Borrowed when there is none, and the
    /// whole text when `too_deep`. An embedded picture is a data URL and most of the text when
    /// there is one, and no tag, attribute name, selector or CSS declaration can be inside it:
    /// substring searches for markers go over this instead of the text.
    pub markers: Cow<'s, str>,
}

/// Do the elements of the XML text `svg` nest deeper than `most`? See [`prescan`].
pub fn deeper_than(svg: &str, most: usize) -> bool {
    prescan(svg, most).too_deep
}

/// The one pass, with elements allowed to nest `most` deep (the root alone is 1): tags are
/// counted as the text has them; markup in the values of a document type's entities counts ten
/// times (how deep entities may refer to one another), on top of the deepest element. Comments,
/// character data and processing instructions hold no elements, and a `>` or a tag inside a
/// quoted attribute value is not one.
pub fn prescan(svg: &str, most: usize) -> Prescan<'_> {
    let b = svg.as_bytes();
    let find = |from: usize, what: &[u8]| {
        b.get(from..)
            .and_then(|rest| rest.windows(what.len()).position(|w| w == what))
            .map(|at| from + at + what.len())
    };
    // The `data:` attribute values seen: each from past its opening quote to its closing quote.
    let mut data_values: Vec<(usize, usize)> = vec![];
    let is = |at: usize, what: &[u8]| b.get(at..at + what.len()).is_some_and(|v| v.eq_ignore_ascii_case(what));
    // The end of the tag starting at `from` (past its `>`), and whether it closes itself. An
    // element's `data:` values are noted, and in its other values (a `style`, a `fill`) the data
    // URL of each `url(…)`, up to its closing quote or `)`: what follows it, `display:none` say,
    // stays. The document type's quoted values are entities, whose markup becomes elements, so
    // none of them is. Where a URL's end is unclear, less is left out, never more.
    // The first `what` or `quote` at or after `at`: a data URL's end, or its value's.
    let next = |at: usize, what: u8, quote: u8| {
        b.get(at..)
            .and_then(|rest| rest.iter().position(|c| *c == what || *c == quote))
            .map(|n| at + n)
    };
    let mut tag_end = |from: usize, element: bool| {
        let mut quote = None;
        let mut i = from;
        while let Some(&c) = b.get(i) {
            match quote {
                None if c == b'"' || c == b'\'' => {
                    quote = Some(c);
                    // A `data:` value: one search for its closing quote, not a step a byte.
                    if element && is(i + 1, b"data:") {
                        let Some(end) = next(i + 1, c, c) else {
                            return (b.len(), false);
                        };
                        data_values.push((i + 1, end));
                        i = end;
                        continue;
                    }
                }
                None if c == b'>' => return (i + 1, b.get(i.wrapping_sub(1)) == Some(&b'/')),
                Some(q) if c == q => quote = None,
                Some(q) if element && is(i, b"url(") => {
                    let at = b
                        .get(i + 4..)
                        .and_then(|rest| rest.iter().position(|c| !c.is_ascii_whitespace()))
                        .map_or(b.len(), |n| i + 4 + n);
                    let (at, close) = match b.get(at) {
                        Some(&inner @ (b'"' | b'\'')) if inner != q => (at + 1, inner),
                        _ => (at, b')'),
                    };
                    // Its data URL, up to the byte that closes it; a value that ends first keeps it.
                    if is(at, b"data:") {
                        let Some(end) = next(at, close, q) else {
                            return (b.len(), false);
                        };
                        if b.get(end) == Some(&close) {
                            data_values.push((at, end));
                        }
                        i = end;
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        (b.len(), false)
    };
    // (now, deepest) of the elements, and of the markup inside the document type.
    let (mut elements, mut entities) = ((0usize, 0usize), (0usize, 0usize));
    let mut doctype_end = 0;
    let mut i = 0;
    while let Some(at) = b
        .get(i..)
        .and_then(|rest| rest.iter().position(|c| *c == b'<'))
        .map(|at| i + at)
    {
        let rest = b.get(at..).unwrap_or_default();
        let depth = if at < doctype_end { &mut entities } else { &mut elements };
        i = if rest.starts_with(b"<!--") {
            find(at, b"-->").unwrap_or(b.len())
        } else if rest.starts_with(b"<![CDATA[") {
            find(at, b"]]>").unwrap_or(b.len())
        } else if rest.starts_with(b"<?") {
            find(at, b"?>").unwrap_or(b.len())
        } else if rest.starts_with(b"<!DOCTYPE") {
            // Up to the `>` that ends it: after its internal subset (`[` … `]`) when it has one.
            let plain = tag_end(at, false).0;
            let subset = b.get(at..plain).is_some_and(|head| head.contains(&b'['));
            doctype_end = if subset {
                find(at, b"]>").unwrap_or(b.len())
            } else {
                plain
            };
            at + 2
        } else if rest.starts_with(b"<!") {
            // A declaration of the document type: the markup in its value is counted as it comes.
            at + 2
        } else if rest.starts_with(b"</") {
            depth.0 = depth.0.saturating_sub(1);
            tag_end(at, false).0
        } else if at < doctype_end {
            // In an entity's value, itself in quotes: up to the tag's `>`.
            let end = find(at, b">").unwrap_or(b.len());
            depth.1 = depth.1.max(depth.0 + 1);
            depth.0 += usize::from(b.get(end.wrapping_sub(2)) != Some(&b'/'));
            end
        } else {
            let (end, empty) = tag_end(at, true);
            depth.1 = depth.1.max(depth.0 + 1);
            depth.0 += usize::from(!empty);
            end
        };
        if elements.1.saturating_add(entities.1.saturating_mul(10)) > most {
            return Prescan {
                too_deep: true,
                markers: Cow::Borrowed(svg),
            };
        }
    }
    let markers = if data_values.is_empty() {
        Cow::Borrowed(svg)
    } else {
        let mut text = String::with_capacity(
            svg.len()
                .saturating_sub(data_values.iter().map(|(start, end)| end.saturating_sub(*start)).sum()),
        );
        let mut from = 0;
        for &(start, end) in &data_values {
            // Each end is at a quote or a `)`, so both are character boundaries.
            text.push_str(svg.get(from..start).unwrap_or_default());
            from = end;
        }
        text.push_str(svg.get(from..).unwrap_or_default());
        Cow::Owned(text)
    };
    Prescan {
        too_deep: false,
        markers,
    }
}

#[cfg(test)]
mod tests;
