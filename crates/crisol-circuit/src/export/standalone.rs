//! An SVG that programs other than a browser draw correctly.

use std::collections::HashMap;

/// Width of a monospace character, in font sizes.
const CHARACTER_WIDTH: f64 = 0.61;
/// Space kept around a label that sticks out of the picture.
const MARGIN: f64 = 8.0;

/// Makes a circuit SVG self-contained: colors are written in place of the CSS variables,
/// the style sheet is dropped, the root gets a size in pixels, and the picture is widened
/// where a label sticks out of it.
///
/// The renderers follow the reference library, which leans on the style sheet of a web
/// page. Vector editors and rasterizers do not know `var(--name)` and draw nothing for it.
pub fn standalone_svg(svg: &str) -> String {
    let variables = variables(svg);
    let svg = resolve(&without_styles(svg), &variables);
    let Some((head, body)) = svg.split_once('>') else {
        return svg;
    };
    let Some(mut frame) = attribute(head, "viewBox").and_then(numbers) else {
        return svg;
    };
    widen(&mut frame, body);
    let [x, y, width, height] = frame;
    let mut root = "<svg".to_owned();
    for (name, value) in attributes(head) {
        if !matches!(name, "width" | "height" | "viewBox") {
            root.push_str(&format!(" {name}=\"{value}\""));
        }
    }
    format!("{root} width=\"{width}\" height=\"{height}\" viewBox=\"{x} {y} {width} {height}\">{body}")
}

/// `--name: value;` declarations of the style sheets.
fn variables(svg: &str) -> HashMap<&str, &str> {
    svg.split("<style>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</style>"))
        .flat_map(|(css, _)| css.split([';', '{', '}']))
        .filter_map(|declaration| declaration.trim().split_once(':'))
        .filter(|(name, _)| name.starts_with("--"))
        .map(|(name, value)| (name.trim(), value.trim()))
        .collect()
}

fn without_styles(svg: &str) -> String {
    let mut parts = svg.split("<style>");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(part.split_once("</style>").map_or("", |(_, rest)| rest));
    }
    out
}

/// Replaces `var(--name, fallback)` by the declared value, or else the fallback.
fn resolve(svg: &str, variables: &HashMap<&str, &str>) -> String {
    let mut parts = svg.split("var(");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let Some((inner, rest)) = part.split_once(')') else {
            out.push_str(part);
            continue;
        };
        let (name, fallback) = inner.split_once(',').unwrap_or((inner, "currentColor"));
        out.push_str(variables.get(name.trim()).copied().unwrap_or(fallback.trim()));
        out.push_str(rest);
    }
    out
}

/// The attributes of a tag. The renderers always write them as `name="value"`.
fn attributes(tag: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut parts = tag.split('"');
    std::iter::from_fn(move || {
        let name = parts.next()?.trim_end_matches('=').split_whitespace().next_back()?;
        Some((name, parts.next()?))
    })
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    attributes(tag)
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, value)| value)
}

fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let values: Vec<f64> = text
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    values.try_into().ok()
}

/// Grows `[x, y, width, height]` until it holds every label.
fn widen(frame: &mut [f64; 4], body: &str) {
    let [x, _, width, _] = frame;
    let (mut left, mut right) = (*x, *x + *width);
    let mut origin = 0.0;
    for tag in body.split('<') {
        let Some((head, text)) = tag.split_once('>') else {
            continue;
        };
        if let Some([node_x, _]) = attribute(head, "transform")
            .and_then(|value| value.strip_prefix("translate(")?.strip_suffix(')'))
            .and_then(numbers)
        {
            origin = node_x;
        }
        if !head.starts_with("text") {
            continue;
        }
        let number = |name| attribute(head, name).and_then(|value| value.parse::<f64>().ok());
        let (Some(center), Some(size)) = (number("x"), number("font-size")) else {
            continue;
        };
        let half = text.chars().count() as f64 * size * CHARACTER_WIDTH * 0.5 + MARGIN;
        left = left.min(origin + center - half);
        right = right.max(origin + center + half);
    }
    *x = left;
    *width = right - left;
}
