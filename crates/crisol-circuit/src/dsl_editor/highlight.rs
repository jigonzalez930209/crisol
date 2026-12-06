//! Syntax highlighting spans for Boukamp DSL text (`dsl-codemirror.ts`).

use crate::parser::lexer::{TokenType, tokenize};

/// Semantic category for a highlighted DSL span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighlightKind {
    /// Element code (`R`, `Ws`, `Pdw`, ...).
    Element,
    /// Numeric element ID suffix (`0`, `1`, ...).
    ElementId,
    /// Parameter number (`100`, `1e-5`, ...).
    Number,
    /// Series operator (`-`).
    Operator,
    /// Parallel keyword (`p`).
    Parallel,
    /// Parameter delimiters (`{`, `}`, `[`, `]`).
    ParamDelimiter,
    /// Group punctuation (`(`, `)`, `,`).
    Punctuation,
    /// Lex error region.
    Error,
}

/// Byte-offset span in the DSL string with a [`HighlightKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
    /// Token category.
    pub kind: HighlightKind,
}

fn utf16_to_byte_offset(s: &str, utf16_pos: usize) -> usize {
    let mut u16_count = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if u16_count >= utf16_pos {
            return byte_idx;
        }
        u16_count += ch.len_utf16();
    }
    s.len()
}

/// Produce non-overlapping byte-offset [`HighlightSpan`]s for `dsl`.
pub fn highlight_dsl(dsl: &str) -> Vec<HighlightSpan> {
    let Ok(tokens) = tokenize(dsl) else {
        if dsl.is_empty() {
            return Vec::new();
        }
        return vec![HighlightSpan {
            start: 0,
            end: dsl.len(),
            kind: HighlightKind::Error,
        }];
    };

    tokens
        .into_iter()
        .filter_map(|tok| {
            let start = utf16_to_byte_offset(dsl, tok.position);
            let end = (start + tok.value.len()).min(dsl.len());
            if start >= end {
                return None;
            }
            let kind = match tok.token_type {
                TokenType::ElementCode => HighlightKind::Element,
                TokenType::ElementId => HighlightKind::ElementId,
                TokenType::Number => HighlightKind::Number,
                TokenType::Dash => HighlightKind::Operator,
                TokenType::ParallelKw => HighlightKind::Parallel,
                TokenType::Lbrace | TokenType::Rbrace | TokenType::Lbracket | TokenType::Rbracket => {
                    HighlightKind::ParamDelimiter
                }
                TokenType::Lparen | TokenType::Rparen | TokenType::Comma => HighlightKind::Punctuation,
            };
            Some(HighlightSpan { start, end, kind })
        })
        .collect()
}

/// Find the byte range `(start, end)` of `element_id` (including its optional `{...}` or `[...]`
/// parameter block) inside `dsl`, using the Boukamp lexer.
pub fn find_element_dsl_span(dsl: &str, element_id: &str) -> Option<(usize, usize)> {
    let tokens = tokenize(dsl).ok()?;
    let mut i = 0usize;
    while let Some(tok) = tokens.get(i) {
        if tok.token_type == TokenType::ElementCode
            && let Some(id_tok) = tokens.get(i + 1)
            && id_tok.token_type == TokenType::ElementId
            && format!("{}{}", tok.value, id_tok.value) == element_id
        {
            let start = utf16_to_byte_offset(dsl, tok.position);
            let mut end = (utf16_to_byte_offset(dsl, id_tok.position) + id_tok.value.len()).min(dsl.len());
            if let Some(open_tok) = tokens.get(i + 2)
                && matches!(open_tok.token_type, TokenType::Lbrace | TokenType::Lbracket)
            {
                let close_kind = if open_tok.token_type == TokenType::Lbrace {
                    TokenType::Rbrace
                } else {
                    TokenType::Rbracket
                };
                let mut j = i + 3;
                while let Some(inner) = tokens.get(j) {
                    end = (utf16_to_byte_offset(dsl, inner.position) + inner.value.len()).min(dsl.len());
                    if inner.token_type == close_kind {
                        break;
                    }
                    j += 1;
                }
            }
            return Some((start, end));
        }
        i += 1;
    }
    None
}
