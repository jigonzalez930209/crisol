//! The STAR syntax shared by CIF and mmCIF: tags, loops, quotes, and text fields.

/// One `loop_`: its tags, and its values in rows.
#[derive(Debug, Default)]
pub(crate) struct Table {
    /// Normalized tags, one per column.
    pub tags: Vec<String>,
    values: Vec<String>,
}

impl Table {
    /// The column of the first of `names` that is present.
    pub fn column(&self, names: &[&str]) -> Option<usize> {
        names
            .iter()
            .find_map(|name| self.tags.iter().position(|tag| tag == name))
    }

    /// Complete rows; a truncated last row is left out.
    pub fn rows(&self) -> impl Iterator<Item = &[String]> {
        self.values.chunks_exact(self.tags.len().max(1))
    }
}

/// One `data_` block.
#[derive(Debug, Default)]
pub(crate) struct Block {
    /// Single `tag value` pairs, in file order; a tag may repeat.
    pub items: Vec<(String, String)>,
    /// Loops, in file order.
    pub loops: Vec<Table>,
}

impl Block {
    /// The value of a single item.
    pub fn value(&self, tag: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|(name, _)| name == tag)
            .map(|(_, value)| value.as_str())
    }
}

/// A tag as the readers compare it: lower case, with the dot of the newer dictionaries
/// written as the underscore of the older one (`_atom_site.fract_x`, `_atom_site_fract_x`).
fn normalize(tag: &str) -> String {
    tag.to_ascii_lowercase().replace('.', "_")
}

/// Whether a value is one of the placeholders for "unknown" and "does not apply".
pub(crate) fn is_missing(value: &str) -> bool {
    matches!(value, "?" | "." | "")
}

enum Token {
    /// An unquoted word, which may be a keyword or a tag.
    Word(String),
    /// A quoted string or a text field, which is always a value.
    Value(String),
}

/// Split `text` into data blocks. Text before the first `data_` is a block of its own.
pub(crate) fn parse(text: &str) -> Vec<Block> {
    let mut blocks = vec![Block::default()];
    let mut pending: Option<String> = None;
    let mut table: Option<Table> = None;
    for token in tokens(text) {
        let Some(block) = blocks.last_mut() else {
            break;
        };
        let value = match token {
            Token::Word(word) if word.starts_with('_') => {
                let tag = normalize(&word);
                match &mut table {
                    Some(table) if table.values.is_empty() => table.tags.push(tag),
                    _ => {
                        block.loops.extend(table.take());
                        pending = Some(tag);
                    }
                }
                continue;
            }
            Token::Word(word) if word.eq_ignore_ascii_case("loop_") => {
                block.loops.extend(table.take());
                table = Some(Table::default());
                pending = None;
                continue;
            }
            Token::Word(word) if word.get(..5).is_some_and(|head| head.eq_ignore_ascii_case("data_")) => {
                block.loops.extend(table.take());
                pending = None;
                blocks.push(Block::default());
                continue;
            }
            Token::Word(value) | Token::Value(value) => value,
        };
        if let Some(tag) = pending.take() {
            block.items.push((tag, value));
        } else if let Some(table) = table.as_mut().filter(|table| !table.tags.is_empty()) {
            table.values.push(value);
        }
    }
    if let Some(block) = blocks.last_mut() {
        block.loops.extend(table);
    }
    blocks
}

fn tokens(text: &str) -> Vec<Token> {
    let mut result = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(first) = line.strip_prefix(';') {
            let mut field = first.trim_end().to_owned();
            for line in lines.by_ref() {
                if line.starts_with(';') {
                    break;
                }
                field.push('\n');
                field.push_str(line);
            }
            result.push(Token::Value(field.trim().to_owned()));
            continue;
        }
        let mut rest = line.trim_start();
        while let Some(first) = rest.chars().next() {
            if first == '#' {
                break;
            }
            if first == '\'' || first == '"' {
                let body = &rest[1..];
                // A quote closes only before white space: `'O5'' is the value `O5'`.
                let close = body
                    .char_indices()
                    .find(|(index, character)| {
                        *character == first && body[index + 1..].chars().next().is_none_or(char::is_whitespace)
                    })
                    .map_or(body.len(), |(index, _)| index);
                result.push(Token::Value(body[..close].to_owned()));
                rest = body.get(close + 1..).unwrap_or_default().trim_start();
                continue;
            }
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            result.push(Token::Word(rest[..end].to_owned()));
            rest = rest[end..].trim_start();
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_loops_quotes_and_text_fields_are_told_apart() {
        let blocks = parse(
            "data_one\n_Cell.Length_a 4.0 # edge\n_note\n;two\nlines\n;\nloop_\n_a\n_b\n1 'x y'\n2\n\"O5'\"\nloop_\n_c\nz\ndata_two\n_a 9\n",
        );
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[1].value("_cell_length_a"), Some("4.0"));
        assert_eq!(blocks[1].value("_note"), Some("two\nlines"));
        let rows = blocks[1].loops[0].rows().collect::<Vec<_>>();
        assert_eq!(rows, [["1", "x y"], ["2", "O5'"]]);
        assert_eq!(blocks[1].loops[1].tags, ["_c"]);
        assert_eq!(blocks[2].value("_a"), Some("9"));
    }

    #[test]
    fn unfinished_quotes_and_fields_do_not_panic() {
        for text in ["'", "\"é", ";", "loop_", "loop_ _a", "_a", "data_", "'é' é"] {
            let _ = parse(text);
        }
    }
}
