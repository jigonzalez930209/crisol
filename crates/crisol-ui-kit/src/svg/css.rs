//! The CSS cascade usvg applies, read the same way so the nesting it makes can be measured.

/// Why a style sheet could not be read.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);

/// An element's computed properties, by name.
pub type StyleMap = std::collections::HashMap<String, String>;

fn svg_error(path_name: &str, message: &str) -> Error {
    Error(format!("{path_name}: {message}"))
}

/// Most warnings one read keeps; the rest are counted.
const MAX_SVG_WARNINGS: usize = 64;
/// Selector tests across the whole document: rules × elements styled, plus each parent,
/// ancestor or sibling a combinator walks.
pub(crate) const MAX_CSS_SELECTOR_CHECKS: usize = 5_000_000;

fn push_warning(warnings: &mut Vec<String>, dropped: &mut usize, message: String) {
    if warnings.contains(&message) {
        return;
    }
    if warnings.len() < MAX_SVG_WARNINGS {
        warnings.push(message);
    } else {
        *dropped = dropped.saturating_add(1);
    }
}

pub const MAX_CSS_BYTES: usize = 1024 * 1024;
const MAX_CSS_RULES: usize = 10_000;
const MAX_CSS_PROPERTIES: usize = 32;
const SUPPORTED_STYLE_PROPERTIES: &[&str] = &[
    "display",
    "visibility",
    "fill",
    "fill-rule",
    "stroke",
    "stroke-width",
    "color",
    "clip-path",
    "mask",
    "filter",
];

/// Whether the cascade tracks `property`: the properties above and [`Kind::PROPERTIES`].
fn supported(extra: &[&str], property: &str) -> bool {
    SUPPORTED_STYLE_PROPERTIES.contains(&property) || extra.contains(&property)
}

type CssPriority = (bool, u32, u32, u32, usize);
type CascadeWinners = std::collections::HashMap<String, (CssPriority, String)>;

mod selector;
use selector::*;

#[derive(Clone)]
pub(crate) struct CssRule {
    selectors: Vec<SimpleSelector>,
    declarations: StyleMap,
    important: std::collections::HashSet<String>,
    order: usize,
}

/// CSS block at-rules whose content never styles geometry; skipped without a warning.
const QUIET_AT_RULES: &[&str] = &[
    "font-face",
    "keyframes",
    "-webkit-keyframes",
    "page",
    "counter-style",
    "charset",
    "namespace",
];

pub(crate) fn parse_stylesheets(
    root: roxmltree::Node<'_, '_>,
    extra: &[&str],
    path_name: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<CssRule>, Error> {
    let mut rules = Vec::new();
    let mut dropped = 0usize;
    let mut warn = |message: String| push_warning(warnings, &mut dropped, message);
    for node in root
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "style")
    {
        if let Some(media) = node.attribute("media")
            && !matches!(media.trim(), "" | "all" | "screen")
        {
            continue;
        }
        let stylesheet = node.text().unwrap_or("");
        if stylesheet.len() > MAX_CSS_BYTES {
            return Err(svg_error(path_name, "CSS stylesheet exceeds the 1 MiB limit"));
        }
        let stylesheet = strip_css_comments(stylesheet);
        let mut rest = stylesheet.as_str();
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            if let Some(at_rule) = rest.strip_prefix('@') {
                let name: String = at_rule
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
                    .take(64)
                    .collect::<String>()
                    .to_ascii_lowercase();
                let quiet = QUIET_AT_RULES.contains(&name.as_str());
                match (rest.find('{'), rest.find(';')) {
                    (Some(open), semi) if semi.is_none_or(|semi| open < semi) => {
                        let close =
                            matching_brace(rest, open).ok_or_else(|| svg_error(path_name, "malformed CSS at-rule"))?;
                        if !quiet {
                            warn(format!("CSS @{name} block ignored; its rules are not applied"));
                        }
                        rest = rest.get(close + 1..).unwrap_or("");
                    }
                    (_, Some(semi)) => {
                        if !quiet {
                            warn(format!("CSS @{name} ignored (external stylesheets are not loaded)"));
                        }
                        rest = rest.get(semi + 1..).unwrap_or("");
                    }
                    _ => return Err(svg_error(path_name, "malformed CSS at-rule")),
                }
                continue;
            }
            let (Some(open), Some(close)) = (rest.find('{'), rest.find('}')) else {
                return Err(svg_error(path_name, "malformed CSS rule"));
            };
            if close < open {
                return Err(svg_error(path_name, "malformed CSS rule"));
            }
            let selector_text = rest.get(..open).unwrap_or("").trim();
            let raw_declarations = rest.get(open + 1..close).unwrap_or("");
            rest = rest.get(close + 1..).unwrap_or("");
            if selector_text.is_empty() {
                continue;
            }
            let (declarations, important) = parse_declarations(raw_declarations, extra, path_name)?;
            for selector in split_selector_list(selector_text) {
                let Some(parsed) = parse_selector(selector.trim()) else {
                    warn(format!(
                        "unsupported CSS selector {:?}; its rule is not applied",
                        selector.chars().take(64).collect::<String>()
                    ));
                    continue;
                };
                rules.push(CssRule {
                    selectors: vec![parsed],
                    declarations: declarations.clone(),
                    important: important.clone(),
                    order: rules.len(),
                });
                if rules.len() > MAX_CSS_RULES {
                    return Err(svg_error(path_name, "CSS exceeds the 10,000-rule limit"));
                }
            }
        }
    }
    if dropped > 0 {
        warnings.push(format!("…and {dropped} more CSS warnings"));
    }
    Ok(rules)
}

/// Byte index of the `}` closing the `{` at `open`, counting nested blocks.
fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_css_comments(raw: &str) -> String {
    let mut output = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("/*") {
        output.push_str(&rest[..start]);
        let Some(end) = rest[start + 2..].find("*/") else {
            return output;
        };
        rest = &rest[start + end + 4..];
    }
    output.push_str(rest);
    output
}

fn split_selector_list(raw: &str) -> Vec<&str> {
    let mut selectors = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in raw.char_indices() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                selectors.push(raw[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    selectors.push(raw[start..].trim());
    selectors
}

fn parse_declarations(
    raw: &str,
    extra: &[&str],
    path_name: &str,
) -> Result<(StyleMap, std::collections::HashSet<String>), Error> {
    let mut declarations = StyleMap::new();
    let mut important = std::collections::HashSet::new();
    for declaration in strip_css_comments(raw).split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            if !declaration.trim().is_empty() {
                return Err(svg_error(path_name, "malformed CSS declaration"));
            }
            continue;
        };
        let property = property.trim().to_ascii_lowercase();
        if !supported(extra, property.as_str()) {
            continue;
        }
        if declarations.len() >= MAX_CSS_PROPERTIES {
            return Err(svg_error(path_name, "CSS rule has too many declarations"));
        }
        let (value, is_important) = strip_important(value.trim());
        if is_important {
            important.insert(property.clone());
        }
        declarations.insert(property, value.trim().to_string());
    }
    Ok((declarations, important))
}

pub(crate) fn computed_style(
    node: roxmltree::Node<'_, '_>,
    inherited: &StyleMap,
    rules: &[CssRule],
    extra: &[&str],
    checks: &mut usize,
) -> StyleMap {
    let mut result = inherited.clone();
    result.remove("display");
    let mut winners = CascadeWinners::new();
    // SVG presentation attributes participate below every author stylesheet rule.
    for (property, value) in style_properties(node, extra) {
        result.insert(property, value);
    }
    for rule in rules {
        for selector in &rule.selectors {
            if selector.matches(node, checks) {
                let (ids, classes, tags) = selector.specificity;
                for (property, value) in &rule.declarations {
                    let priority = (rule.important.contains(property), ids, classes, tags, rule.order);
                    if winners
                        .get(property)
                        .is_none_or(|(old_priority, _)| priority >= *old_priority)
                    {
                        winners.insert(property.clone(), (priority, value.clone()));
                    }
                }
            }
        }
    }
    let mut important_winners = std::collections::HashSet::new();
    for (property, (priority, value)) in &winners {
        result.insert(property.clone(), value.clone());
        if priority.0 {
            important_winners.insert(property.clone());
        }
    }
    let mut inline_winners = std::collections::HashMap::<String, (bool, String)>::new();
    if let Some(inline) = node.attribute("style") {
        for declaration in inline.split(';') {
            let Some((property, value)) = declaration.split_once(':') else {
                continue;
            };
            let property = property.trim().to_ascii_lowercase();
            if !supported(extra, property.as_str()) {
                continue;
            }
            let (value, important) = strip_important(value.trim());
            if inline_winners
                .get(&property)
                .is_none_or(|(old_important, _)| important || !old_important)
            {
                inline_winners.insert(property, (important, value.to_string()));
            }
        }
    }
    for (property, (important, value)) in inline_winners {
        if important || !important_winners.contains(&property) {
            result.insert(property, value);
        }
    }
    result
}

fn strip_important(value: &str) -> (&str, bool) {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.ends_with("!important") {
        (&trimmed[..trimmed.len() - "!important".len()], true)
    } else {
        (trimmed, false)
    }
}

fn style_properties(node: roxmltree::Node<'_, '_>, extra: &[&str]) -> StyleMap {
    let mut properties = StyleMap::new();
    for key in SUPPORTED_STYLE_PROPERTIES.iter().chain(extra) {
        if let Some(value) = node.attribute(*key) {
            properties.insert((*key).to_string(), value.trim().to_string());
        }
    }
    if let Some(inline) = node.attribute("style") {
        for declaration in inline.split(';') {
            if let Some((property, value)) = declaration.split_once(':') {
                let property = property.trim().to_ascii_lowercase();
                if supported(extra, property.as_str()) {
                    let (value, _) = strip_important(value.trim());
                    properties.insert(property, value.trim().to_string());
                }
            }
        }
    }
    properties
}
