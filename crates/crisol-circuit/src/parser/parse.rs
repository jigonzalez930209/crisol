//! The Boukamp DSL parser.

use super::lexer::{DslError, Token, TokenType, tokenize};
use super::registry::assign_param_offsets;
use crate::domain::{CircuitElement, CircuitNode, ElementKind, Span};
use crate::js;

const ELEMENT_CODE_LIST: &str = "R, C, L, Q, W, Ws, Wo, G, Pdw, CC, HN";

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    input_len: usize,
    next_offset: usize,
}

type Parsed<T> = Result<T, DslError>;

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_type(&self) -> Option<TokenType> {
        self.peek().map(|t| t.token_type)
    }

    fn consume(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        token
    }

    fn expect(&mut self, token_type: TokenType, context: &str) -> Parsed<Token> {
        match self.consume() {
            Some(token) if token.token_type == token_type => Ok(token),
            other => {
                let position = other.as_ref().map_or(self.input_len, |t| t.position);
                let found = other
                    .as_ref()
                    .map_or_else(|| "end of input".to_owned(), |t| t.value.clone());
                let mut message = if context.is_empty() {
                    format!("Expected {}", token_type.name())
                } else {
                    context.to_owned()
                };
                if other.is_some() {
                    message.push_str(&format!(", but found '{found}' at position {position}"));
                } else {
                    message.push_str(", but reached end of input");
                }
                Err(DslError::parse(position, token_type.name(), found, message))
            }
        }
    }

    fn parse_circuit(&mut self) -> Parsed<CircuitNode> {
        let mut items = vec![self.parse_atom()?];
        while self.peek_type() == Some(TokenType::Dash) {
            self.consume();
            if self.peek().is_none() {
                return Err(DslError::parse(
                    self.input_len,
                    "element or parallel group",
                    "end of input",
                    format!(
                        "Unexpected end of input after series operator \"-\". Expected an element ({ELEMENT_CODE_LIST}) or parallel group p(...)"
                    ),
                ));
            }
            items.push(self.parse_atom()?);
        }
        if items.len() == 1
            && let Some(only) = items.pop()
        {
            return Ok(only);
        }
        Ok(CircuitNode::Series { children: items })
    }

    fn parse_atom(&mut self) -> Parsed<CircuitNode> {
        let Some(token) = self.peek().cloned() else {
            return Err(DslError::parse(
                self.input_len,
                "element or parallel group",
                "end of input",
                format!(
                    "Unexpected end of input. Expected an element code ({ELEMENT_CODE_LIST}) or parallel group p(...)"
                ),
            ));
        };
        match token.token_type {
            TokenType::ParallelKw => self.parse_parallel(),
            TokenType::ElementCode => self.parse_element(),
            _ => Err(DslError::parse(
                token.position,
                "element or parallel group",
                token.value.clone(),
                format!(
                    "Unexpected token '{}' at position {}. Expected an element code ({ELEMENT_CODE_LIST}) or parallel group p(...)",
                    token.value, token.position
                ),
            )),
        }
    }

    fn parse_parallel(&mut self) -> Parsed<CircuitNode> {
        self.expect(TokenType::ParallelKw, "Expected parallel keyword \"p\"")?;
        self.expect(TokenType::Lparen, "Expected \"(\" after parallel keyword \"p\"")?;
        let mut branches = vec![self.parse_circuit()?];
        if self.peek_type() != Some(TokenType::Comma) {
            let position = self.peek().map_or(self.input_len, |t| t.position);
            let found = self
                .peek()
                .map_or_else(|| "end of input".to_owned(), |t| t.value.clone());
            return Err(DslError::parse(
                position,
                "comma",
                found.clone(),
                format!(
                    "Parallel group p(...) requires at least 2 branches separated by commas. Found '{found}' at position {position}"
                ),
            ));
        }
        while self.peek_type() == Some(TokenType::Comma) {
            self.consume();
            if matches!(self.peek_type(), None | Some(TokenType::Rparen)) {
                let position = self.peek().map_or(self.input_len, |t| t.position);
                let found = self
                    .peek()
                    .map_or_else(|| "end of input".to_owned(), |t| t.value.clone());
                return Err(DslError::parse(
                    position,
                    "element or parallel group",
                    found,
                    "Expected a circuit branch after comma in parallel group, but found nothing",
                ));
            }
            branches.push(self.parse_circuit()?);
        }
        self.expect(TokenType::Rparen, "Expected closing \")\" for parallel group p(...)")?;
        Ok(CircuitNode::Parallel { children: branches })
    }

    fn parse_embedded_params(&mut self) -> Parsed<Option<Vec<Option<f64>>>> {
        let (close, label) = match self.peek_type() {
            Some(TokenType::Lbracket) => (TokenType::Rbracket, ']'),
            Some(TokenType::Lbrace) => (TokenType::Rbrace, '}'),
            _ => return Ok(None),
        };
        self.consume();
        let mut params = Vec::new();
        while let Some(token) = self.peek().cloned() {
            if token.token_type == close {
                break;
            }
            match token.token_type {
                TokenType::Number => {
                    self.consume();
                    params.push(Some(parse_float(&token.value)));
                }
                TokenType::Comma => {
                    self.consume();
                    if matches!(self.peek_type(), Some(t) if t == TokenType::Comma || t == close) {
                        params.push(None);
                    }
                }
                _ => break,
            }
        }
        self.expect(close, &format!("Expected \"{label}\" to close parameters"))?;
        Ok(Some(params))
    }

    fn parse_element(&mut self) -> Parsed<CircuitNode> {
        let code = self.expect(
            TokenType::ElementCode,
            &format!("Expected element code ({ELEMENT_CODE_LIST})"),
        )?;
        let id_token = self.expect(
            TokenType::ElementId,
            &format!("Expected numeric id after element code \"{}\"", code.value),
        )?;
        let kind = ElementKind::from_code(&code.value).ok_or_else(|| {
            DslError::parse(
                code.position,
                "circuit",
                code.value.clone(),
                format!("Unknown element code: {}", code.value),
            )
        })?;
        let id = parse_id(&id_token.value).ok_or_else(|| {
            DslError::parse(
                id_token.position,
                "element id",
                id_token.value.clone(),
                format!("Element id '{}' is too large", id_token.value),
            )
        })?;
        let embedded = self.parse_embedded_params()?;
        let span_end = if embedded.is_some() {
            self.pos
                .checked_sub(1)
                .and_then(|i| self.tokens.get(i))
                .map_or(id_token.position, |t| t.position)
                + 1
        } else {
            id_token.position + id_token.value.len()
        };
        let param_offset = self.next_offset;
        self.next_offset += kind.n_params();

        let params = embedded.as_ref().and_then(|values| {
            values
                .iter()
                .any(|v| v.is_some_and(f64::is_finite))
                .then(|| embedded_to_filled(values, kind.n_params()))
        });

        Ok(CircuitNode::Element(CircuitElement {
            kind,
            id,
            param_offset,
            params,
            embedded,
            span: Some(Span {
                start: code.position,
                end: span_end,
            }),
            kind_ids: None,
        }))
    }
}

/// `parseInt` on an id: the digits rounded to the nearest double, like JavaScript.
///
/// Ids at or above 2^64 are rejected; the reference library would keep them as an
/// imprecise float.
fn parse_id(digits: &str) -> Option<u64> {
    if let Ok(exact) = digits.parse::<u64>() {
        // Above 2^53 JavaScript keeps only the nearest double.
        let rounded = digits.parse::<f64>().ok()?;
        if rounded < 9_007_199_254_740_992.0 {
            return Some(exact);
        }
        // `as` is exact here: the value is an integer below 2^64.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        return (rounded < 18_446_744_073_709_551_616.0).then_some(rounded as u64);
    }
    None
}

/// `parseFloat` on a lexed number token.
fn parse_float(text: &str) -> f64 {
    text.parse::<f64>().unwrap_or(f64::NAN)
}

fn embedded_to_filled(embedded: &[Option<f64>], n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| match embedded.get(i).copied().flatten() {
            Some(v) if v.is_finite() => v,
            _ => f64::NAN,
        })
        .collect()
}

/// Parses a Boukamp DSL string into a circuit (`parseBoukamp`).
///
/// Accepts `R0-p(R1,C1)` and inline parameters in braces or brackets (`R0{50}`,
/// `Q1[5e-5,0.8]`). Token positions refer to the trimmed input.
pub fn parse_boukamp(input: &str) -> Result<CircuitNode, DslError> {
    let trimmed = js::trim(input);
    if trimmed.is_empty() {
        return Err(DslError::parse(
            0,
            "circuit",
            "empty input",
            "Cannot parse empty circuit string. Provide a valid Boukamp DSL expression (e.g. \"R0\", \"R0-C1\", \"R0-p(R1,C1)\")",
        ));
    }
    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return Err(DslError::parse(
            0,
            "circuit",
            "no tokens",
            "Input produced no tokens. Provide a valid Boukamp DSL expression.",
        ));
    }
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        input_len: js::utf16_len(input),
        next_offset: 0,
    };
    let result = parser.parse_circuit()?;
    if let Some(remaining) = parser.peek() {
        return Err(DslError::parse(
            remaining.position,
            "end of input",
            remaining.value.clone(),
            format!(
                "Unexpected token '{}' after complete circuit expression",
                remaining.value
            ),
        ));
    }
    Ok(assign_param_offsets(&result))
}
