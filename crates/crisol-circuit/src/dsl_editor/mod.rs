//! Pure DSL editor helpers: completion, syntax highlighting, and equation chips.

pub mod completion;
pub mod equation;
pub mod highlight;

pub use completion::{
    CompletionContext, CompletionContextKind, CompletionItem, ELEMENT_CODES_ORDERED, apply_completion,
    compute_completions, detect_completion_context,
};
pub use equation::{EquationChip, build_equation_chips};
pub use highlight::{HighlightKind, HighlightSpan, find_element_dsl_span, highlight_dsl};
