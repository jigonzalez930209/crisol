//! Reading the rows of one catalog.

use std::collections::{BTreeSet, HashMap};

type Rows = HashMap<(String, String), String>;

/// The rows of `text`, and one problem (`line N: …`) per row skipped. Of a row defined
/// twice, the first is kept.
pub(super) fn parse(text: &str) -> (Rows, Vec<String>) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Rows::new();
    let mut problems = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_row(line) {
            Ok((key, _)) if rows.contains_key(&key) => {
                problems.push(format!("line {}: defined twice; the first is kept", i + 1));
            }
            Ok((key, translation)) => {
                rows.insert(key, translation);
            }
            Err(error) => problems.push(format!("line {}: {error}", i + 1)),
        }
    }
    (rows, problems)
}

fn parse_row(line: &str) -> Result<((String, String), String), String> {
    let columns: Vec<&str> = line.split('\t').collect();
    let [context, source, translation] = columns.as_slice() else {
        return Err(format!("{} columns; expected 3", columns.len()));
    };
    if line.chars().any(|c| c != '\t' && (c.is_control() || c == '\u{feff}')) {
        return Err("invisible character in the row".into());
    }
    let (context, source, translation) = (unescape(context)?, unescape(source)?, unescape(translation)?);
    if source.is_empty() || translation.is_empty() {
        return Err("empty source text or translation".into());
    }
    if placeholders(&source) != placeholders(&translation) {
        return Err("placeholders differ from the source text".into());
    }
    Ok(((context, source), translation))
}

fn unescape(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            other => {
                return Err(format!(
                    "unknown escape \\{}",
                    other.map(String::from).unwrap_or_default()
                ));
            }
        }
    }
    Ok(out)
}

/// The `{name}` placeholders of `text`.
fn placeholders(text: &str) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = rest.get(start + 1..).unwrap_or("");
        let Some(end) = after.find('}') else { break };
        found.insert(after.get(..end).unwrap_or(""));
        rest = after.get(end + 1..).unwrap_or("");
    }
    found
}

/// A language's name in that language, for the codes apps commonly ship.
pub(super) fn native_name(code: &str) -> Option<&'static str> {
    Some(match code {
        "en" => "English",
        "es" => "Español",
        "fr" => "Français",
        "de" => "Deutsch",
        "pt" => "Português",
        "it" => "Italiano",
        "nl" => "Nederlands",
        "ca" => "Català",
        "pl" => "Polski",
        "ru" => "Русский",
        "uk" => "Українська",
        "tr" => "Türkçe",
        "ar" => "العربية",
        "he" => "עברית",
        "fa" => "فارسی",
        "hi" => "हिन्दी",
        "ja" => "日本語",
        "ko" => "한국어",
        "zh" => "中文",
        _ => return None,
    })
}
