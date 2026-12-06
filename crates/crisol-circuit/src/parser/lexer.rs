//! The Boukamp DSL lexer.

use serde::{Deserialize, Serialize};

use crate::js;

/// Token category. Serialized names match the reference library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TokenType {
    /// An element code such as `Ws`.
    ElementCode,
    /// The digits after an element code.
    ElementId,
    /// `-`, the series operator.
    Dash,
    /// `p` before `(`.
    ParallelKw,
    /// `(`.
    Lparen,
    /// `)`.
    Rparen,
    /// `,`.
    Comma,
    /// `[`.
    Lbracket,
    /// `]`.
    Rbracket,
    /// `{`.
    Lbrace,
    /// `}`.
    Rbrace,
    /// A parameter value.
    Number,
}

impl TokenType {
    /// The kebab-case name, as error messages print it.
    pub fn name(self) -> &'static str {
        match self {
            TokenType::ElementCode => "element-code",
            TokenType::ElementId => "element-id",
            TokenType::Dash => "dash",
            TokenType::ParallelKw => "parallel-kw",
            TokenType::Lparen => "lparen",
            TokenType::Rparen => "rparen",
            TokenType::Comma => "comma",
            TokenType::Lbracket => "lbracket",
            TokenType::Rbracket => "rbracket",
            TokenType::Lbrace => "lbrace",
            TokenType::Rbrace => "rbrace",
            TokenType::Number => "number",
        }
    }
}

/// One token. `position` counts UTF-16 code units, as in the reference library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    /// Category (`type` in JSON).
    #[serde(rename = "type")]
    pub token_type: TokenType,
    /// Source text.
    pub value: String,
    /// Offset of the first character.
    pub position: usize,
}

/// Whether a DSL error came from the lexer or the parser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DslErrorKind {
    /// Bad character or element code.
    Lex,
    /// Bad structure.
    Parse,
}

/// A lex or parse error.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DslError {
    /// Lex or parse (`type` in JSON).
    #[serde(rename = "type")]
    pub kind: DslErrorKind,
    /// Offset in UTF-16 code units.
    pub position: usize,
    /// What the parser expected (parse errors only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    /// What it found.
    pub found: String,
    /// Human-readable message.
    pub message: String,
}

impl DslError {
    pub(crate) fn lex(position: usize, found: impl Into<String>, message: impl Into<String>) -> Self {
        DslError {
            kind: DslErrorKind::Lex,
            position,
            expected: None,
            found: found.into(),
            message: message.into(),
        }
    }

    pub(crate) fn parse(
        position: usize,
        expected: impl Into<String>,
        found: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        DslError {
            kind: DslErrorKind::Parse,
            position,
            expected: Some(expected.into()),
            found: found.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for DslError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DslError {}

/// Longest-match order, as in velo-spectroz.
const ELEMENT_CODES: [&str; 11] = ["Pdw", "Ws", "Wo", "CC", "HN", "R", "C", "L", "Q", "W", "G"];

/// The input as characters with their UTF-16 offsets.
pub(crate) struct Chars {
    chars: Vec<char>,
    offsets: Vec<usize>,
    len16: usize,
}

impl Chars {
    pub(crate) fn new(input: &str) -> Self {
        let mut offsets = Vec::with_capacity(input.len());
        let mut at = 0;
        let chars: Vec<char> = input
            .chars()
            .inspect(|ch| {
                offsets.push(at);
                at += ch.len_utf16();
            })
            .collect();
        Chars {
            chars,
            offsets,
            len16: at,
        }
    }

    fn get(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn pos(&self, i: usize) -> usize {
        self.offsets.get(i).copied().unwrap_or(self.len16)
    }

    fn starts_with(&self, i: usize, text: &str) -> bool {
        text.chars().enumerate().all(|(k, ch)| self.get(i + k) == Some(ch))
    }

    fn text(&self, from: usize, to: usize) -> String {
        self.chars.get(from..to).map(|s| s.iter().collect()).unwrap_or_default()
    }
}

/// Splits the DSL into tokens (`tokenize`). The caller trims the input first, as the
/// parser does.
pub fn tokenize(input: &str) -> Result<Vec<Token>, DslError> {
    let src = Chars::new(input);
    let mut tokens = Vec::new();
    let mut i = 0;
    let push = |tokens: &mut Vec<Token>, token_type, value: &str, position| {
        tokens.push(Token {
            token_type,
            value: value.to_owned(),
            position,
        });
    };

    while let Some(ch) = src.get(i) {
        if js::is_space(ch) {
            i += 1;
            continue;
        }
        let single = match ch {
            '-' => Some(TokenType::Dash),
            '(' => Some(TokenType::Lparen),
            ')' => Some(TokenType::Rparen),
            ',' => Some(TokenType::Comma),
            '[' => Some(TokenType::Lbracket),
            ']' => Some(TokenType::Rbracket),
            '{' => Some(TokenType::Lbrace),
            '}' => Some(TokenType::Rbrace),
            'p' if src.get(i + 1) == Some('(') => Some(TokenType::ParallelKw),
            _ => None,
        };
        if let Some(token_type) = single {
            push(&mut tokens, token_type, &ch.to_string(), src.pos(i));
            i += 1;
            continue;
        }

        if let Some(code) = ELEMENT_CODES.iter().find(|code| src.starts_with(i, code)) {
            push(&mut tokens, TokenType::ElementCode, code, src.pos(i));
            i += code.chars().count();
            let start = i;
            while src.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
            if start == i {
                return Err(DslError::lex(
                    src.pos(i),
                    *code,
                    format!("Element code '{code}' must be followed by a numeric id"),
                ));
            }
            push(&mut tokens, TokenType::ElementId, &src.text(start, i), src.pos(start));
            continue;
        }

        if matches!(ch, '0'..='9' | '.' | '+' | '-' | 'e' | 'E')
            && let Some(end) = match_number(&src, i)
        {
            push(&mut tokens, TokenType::Number, &src.text(i, end), src.pos(i));
            i = end;
            continue;
        }

        return Err(DslError::lex(
            src.pos(i),
            ch.to_string(),
            format!("Unexpected character '{ch}'"),
        ));
    }
    Ok(tokens)
}

/// `^[-+]?(?:\d*\.?\d+)(?:[eE][-+]?\d+)?` anchored at `start`; returns the end index.
fn match_number(src: &Chars, start: usize) -> Option<usize> {
    let digits_from = |mut i: usize| {
        while src.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        i
    };
    let mut i = start;
    if matches!(src.get(i), Some('+' | '-')) {
        i += 1;
    }
    let int_end = digits_from(i);
    let mut end = if src.get(int_end) == Some('.') && src.get(int_end + 1).is_some_and(|c| c.is_ascii_digit()) {
        digits_from(int_end + 1)
    } else if int_end > i {
        int_end
    } else {
        return None;
    };
    if matches!(src.get(end), Some('e' | 'E')) {
        let mut j = end + 1;
        if matches!(src.get(j), Some('+' | '-')) {
            j += 1;
        }
        let exp_end = digits_from(j);
        if exp_end > j {
            end = exp_end;
        }
    }
    Some(end)
}
