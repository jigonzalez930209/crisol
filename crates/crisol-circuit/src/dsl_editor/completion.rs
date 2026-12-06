//! Context-aware Boukamp DSL autocomplete (`dsl-completion-context.ts`, `dsl-completion.ts`).

use crate::domain::{CircuitNode, ElementKind};

/// Canonical catalog order (longest codes first for prefix matching).
pub const ELEMENT_CODES_ORDERED: [&str; 11] = ["Pdw", "Ws", "Wo", "CC", "HN", "R", "C", "L", "Q", "W", "G"];

/// Syntax position at the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompletionContextKind {
    /// Start of a series or after `-`.
    SeriesElement,
    /// Inside `p(...)` expecting a branch element.
    ParallelElement,
    /// Partial element code prefix typed (e.g., `W`).
    ElementPrefix,
    /// Inside `{...}` parameter block.
    ParamBlock,
    /// Immediately after a completed element.
    AfterElement,
    /// Inside `p(...)` after first complete branch.
    ParallelComma,
    /// Inside `p(...)` after two or more branches.
    ParallelClose,
    /// Inside `p(...)` where either `,` or `)` is valid.
    ParallelCommaOrClose,
    /// No completions suggested.
    None,
}

/// Detected completion context with byte replacement range `[from, to)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionContext {
    /// Kind of position.
    pub kind: CompletionContextKind,
    /// Replacement start byte offset.
    pub from: usize,
    /// Replacement end byte offset.
    pub to: usize,
    /// Partial prefix text, if any.
    pub partial: Option<String>,
}

/// One autocomplete suggestion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionItem {
    /// Text inserted into the DSL.
    pub insert_text: String,
    /// Short primary label.
    pub label: String,
    /// Secondary description.
    pub detail: String,
    /// Associated element kind, if this item inserts an element.
    pub element_kind: Option<ElementKind>,
    /// Replacement start byte offset.
    pub from: usize,
    /// Replacement end byte offset.
    pub to: usize,
}

fn clamp_char_boundary(s: &str, mut pos: usize) -> usize {
    pos = pos.min(s.len());
    while pos > 0 && !s.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn split_top_level_comma(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut brace = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => brace += 1,
            '}' => brace = brace.saturating_sub(1),
            ',' if brace == 0 => {
                if let Some(slice) = s.get(start..idx) {
                    parts.push(slice);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if let Some(tail) = s.get(start..) {
        parts.push(tail);
    }
    parts
}

fn find_parallel_inner(before: &str) -> Option<&str> {
    let mut paren_depth = 0usize;
    let mut parallel_open: Option<usize> = None;
    let mut prev: Option<char> = None;

    for (idx, ch) in before.char_indices() {
        if ch == '(' && prev == Some('p') && paren_depth == 0 {
            parallel_open = Some(idx + 1);
            paren_depth = 1;
            prev = Some(ch);
            continue;
        }
        if parallel_open.is_some() {
            if ch == '(' {
                paren_depth += 1;
            } else if ch == ')' {
                paren_depth = paren_depth.saturating_sub(1);
                if paren_depth == 0 {
                    parallel_open = None;
                }
            }
        }
        prev = Some(ch);
    }

    parallel_open.and_then(|start| before.get(start..))
}

fn ends_with_complete_element(s: &str) -> bool {
    let trimmed = s.trim_end();
    if trimmed.is_empty() {
        return false;
    }
    let body = if let Some(open_brace) = trimmed.rfind('{')
        && trimmed.ends_with('}')
    {
        trimmed.get(..open_brace).unwrap_or("")
    } else {
        trimmed
    };

    let digit_start = body
        .char_indices()
        .rev()
        .take_while(|&(_, ch)| ch.is_ascii_digit())
        .last()
        .map(|(idx, _)| idx);

    let Some(ds) = digit_start else {
        return false;
    };
    let prefix = body.get(..ds).unwrap_or("");
    ELEMENT_CODES_ORDERED.iter().any(|code| prefix.ends_with(code))
}

fn trailing_element_prefix(before: &str) -> Option<&'static str> {
    ELEMENT_CODES_ORDERED
        .iter()
        .copied()
        .find(|code| before.ends_with(code))
}

/// Detect the completion context at `cursor_byte` in `dsl`.
pub fn detect_completion_context(dsl: &str, cursor_byte: usize) -> CompletionContext {
    let pos = clamp_char_boundary(dsl, cursor_byte);
    let before = dsl.get(..pos).unwrap_or("");

    if let Some(open) = before.rfind('{')
        && !before.get(open..).unwrap_or("").contains('}')
    {
        return CompletionContext {
            kind: CompletionContextKind::ParamBlock,
            from: open + 1,
            to: pos,
            partial: None,
        };
    }

    if let Some(inner) = find_parallel_inner(before) {
        let branches = split_top_level_comma(inner);
        let last = branches.last().copied().unwrap_or("");
        let last_complete = ends_with_complete_element(last);
        let trimmed = before.trim_end();
        let at_open = trimmed.ends_with("p(");
        let at_comma = trimmed.ends_with(',');

        if at_open || at_comma || !last_complete {
            if let Some(prefix) = trailing_element_prefix(before) {
                return CompletionContext {
                    kind: CompletionContextKind::ElementPrefix,
                    from: pos.saturating_sub(prefix.len()),
                    to: pos,
                    partial: Some(prefix.to_owned()),
                };
            }
            return CompletionContext {
                kind: CompletionContextKind::ParallelElement,
                from: pos,
                to: pos,
                partial: None,
            };
        }

        let complete_count = branches.iter().filter(|b| ends_with_complete_element(b)).count();
        let kind = if complete_count <= 1 {
            CompletionContextKind::ParallelComma
        } else {
            CompletionContextKind::ParallelCommaOrClose
        };
        return CompletionContext {
            kind,
            from: pos,
            to: pos,
            partial: None,
        };
    }

    let trimmed = before.trim_end();
    if trimmed.is_empty() || trimmed.ends_with('-') {
        if let Some(prefix) = trailing_element_prefix(before) {
            return CompletionContext {
                kind: CompletionContextKind::ElementPrefix,
                from: pos.saturating_sub(prefix.len()),
                to: pos,
                partial: Some(prefix.to_owned()),
            };
        }
        return CompletionContext {
            kind: CompletionContextKind::SeriesElement,
            from: pos,
            to: pos,
            partial: None,
        };
    }

    if let Some(prefix) = trailing_element_prefix(before) {
        return CompletionContext {
            kind: CompletionContextKind::ElementPrefix,
            from: pos.saturating_sub(prefix.len()),
            to: pos,
            partial: Some(prefix.to_owned()),
        };
    }

    if trimmed.ends_with(')') || trimmed.ends_with('}') || ends_with_complete_element(trimmed) {
        return CompletionContext {
            kind: CompletionContextKind::AfterElement,
            from: pos,
            to: pos,
            partial: None,
        };
    }

    CompletionContext {
        kind: CompletionContextKind::None,
        from: pos,
        to: pos,
        partial: None,
    }
}

fn param_template(n: usize) -> String {
    if n <= 1 {
        "{}".to_owned()
    } else {
        format!("{{{}}}", ",".repeat(n - 1))
    }
}

fn next_element_id(root: &CircuitNode, kind: ElementKind) -> u64 {
    root.elements()
        .into_iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.id)
        .max()
        .map_or(0, |m| m + 1)
}

fn build_element_item(kind: ElementKind, ast: Option<&CircuitNode>, from: usize, to: usize) -> CompletionItem {
    let next_id = ast.map_or(0, |root| next_element_id(root, kind));
    let insert_text = format!("{}{}{}", kind.code(), next_id, param_template(kind.n_params()));
    CompletionItem {
        label: format!("{} — {}", kind.code(), kind.label()),
        detail: kind.label().to_owned(),
        insert_text,
        element_kind: Some(kind),
        from,
        to,
    }
}

/// Compute completion suggestions for `dsl` at `cursor_byte`.
pub fn compute_completions(dsl: &str, cursor_byte: usize, ast: Option<&CircuitNode>) -> Vec<CompletionItem> {
    let ctx = detect_completion_context(dsl, cursor_byte);
    match ctx.kind {
        CompletionContextKind::SeriesElement | CompletionContextKind::ParallelElement => ElementKind::ALL
            .iter()
            .map(|&kind| build_element_item(kind, ast, ctx.from, ctx.to))
            .collect(),
        CompletionContextKind::ElementPrefix => {
            let partial = ctx.partial.as_deref().unwrap_or("");
            ElementKind::ALL
                .iter()
                .filter(|kind| kind.code().starts_with(partial))
                .map(|&kind| build_element_item(kind, ast, ctx.from, ctx.to))
                .collect()
        }
        CompletionContextKind::AfterElement => vec![
            CompletionItem {
                insert_text: "-".to_owned(),
                label: "-  Series".to_owned(),
                detail: "Connect next element in series".to_owned(),
                element_kind: None,
                from: ctx.from,
                to: ctx.to,
            },
            CompletionItem {
                insert_text: "p(".to_owned(),
                label: "p(…)  Parallel".to_owned(),
                detail: "Start parallel group".to_owned(),
                element_kind: None,
                from: ctx.from,
                to: ctx.to,
            },
        ],
        CompletionContextKind::ParallelComma => vec![
            CompletionItem {
                insert_text: ",".to_owned(),
                label: ",  Next branch".to_owned(),
                detail: "Add parallel branch".to_owned(),
                element_kind: None,
                from: ctx.from,
                to: ctx.to,
            },
            CompletionItem {
                insert_text: ")".to_owned(),
                label: ")  Close group".to_owned(),
                detail: "Close parallel group".to_owned(),
                element_kind: None,
                from: ctx.from,
                to: ctx.to,
            },
        ],
        CompletionContextKind::ParallelClose | CompletionContextKind::ParallelCommaOrClose => vec![
            CompletionItem {
                insert_text: ",".to_owned(),
                label: ",  Next branch".to_owned(),
                detail: "Add another parallel branch".to_owned(),
                element_kind: None,
                from: ctx.from,
                to: ctx.to,
            },
            CompletionItem {
                insert_text: ")".to_owned(),
                label: ")  Close group".to_owned(),
                detail: "Close parallel group".to_owned(),
                element_kind: None,
                from: ctx.from,
                to: ctx.to,
            },
        ],
        CompletionContextKind::ParamBlock | CompletionContextKind::None => Vec::new(),
    }
}

/// Apply `item` to `dsl`, returning the updated DSL and new cursor byte offset.
pub fn apply_completion(dsl: &str, item: &CompletionItem) -> (String, usize) {
    let from = clamp_char_boundary(dsl, item.from);
    let to = clamp_char_boundary(dsl, item.to).max(from);
    let before = dsl.get(..from).unwrap_or("");
    let after = dsl.get(to..).unwrap_or("");
    let next = format!("{before}{}{after}", item.insert_text);
    // If inserting an element with `{}` params, place cursor inside braces.
    let cursor = if item.insert_text.ends_with("{}") {
        from + item.insert_text.len() - 1
    } else {
        from + item.insert_text.len()
    };
    (next, cursor)
}
