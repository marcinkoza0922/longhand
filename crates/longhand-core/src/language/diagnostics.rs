//! From Harper's lints to Longhand's diagnostics: corrections to some
//! rules, fixes as labels, and each lint kind as a diagnostic kind.

use std::collections::BTreeMap;

use harper_core::Span;
use harper_core::linting::{Lint, LintKind, Suggestion};

use super::tokens::CharOffsets;
use super::{Diagnostic, DiagnosticKind, Fix};

/// Corrections to Harper's lints, by rule.
pub(super) fn adjust(lints: &mut BTreeMap<String, Vec<Lint>>, chars: &[char]) {
    // "had had" is grammatical.
    if let Some(repeated) = lints.get_mut("RepeatedWords") {
        repeated.retain(|lint| !lint.span.get_content_string(chars).eq_ignore_ascii_case("had had"));
    }
    // Harper flags the second of two initials: "J." in "T. J. Eckleburg".
    if let Some(spelling) = lints.get_mut("SpellCheck") {
        spelling.retain(|lint| !matches!(lint.span.get_content(chars), [c, '.'] if c.is_uppercase()));
    }
    // SplitWords fires on words not in the dictionary ("comin" → "co min"),
    // as does SpellCheck, which it would hide. Keep the spelling diagnostic,
    // so "Add to dictionary" applies, with both rules' suggestions.
    let split = lints.remove("SplitWords").unwrap_or_default();
    let spelling = lints.entry("SpellCheck".to_owned()).or_default();
    let mut rest = Vec::new();
    for lint in split {
        match spelling.iter_mut().find(|s| s.span == lint.span) {
            Some(s) => {
                for suggestion in lint.suggestions {
                    if !s.suggestions.contains(&suggestion) {
                        s.suggestions.push(suggestion);
                    }
                }
            }
            None => rest.push(lint),
        }
    }
    if !rest.is_empty() {
        lints.insert("SplitWords".to_owned(), rest);
    }
}

/// A diagnostic for `lint` at character range `span` in the document.
pub(super) fn diagnostic(rule: String, lint: &Lint, span: Span<char>, offsets: &CharOffsets) -> Diagnostic {
    let range = offsets.byte(span.start)..offsets.byte(span.end);
    let fixes = lint
        .suggestions
        .iter()
        .map(|suggestion| match suggestion {
            Suggestion::ReplaceWith(chars) => {
                let text: String = chars.iter().collect();
                let label = match text.as_str() {
                    "" => "Remove".to_owned(),
                    " " => "Replace with a space".to_owned(),
                    t => format!("Replace with “{t}”"),
                };
                Fix { range: range.clone(), text, label }
            }
            Suggestion::InsertAfter(chars) => {
                let text: String = chars.iter().collect();
                let label = match text.as_str() {
                    " " => "Insert a space".to_owned(),
                    t => format!("Insert “{t}”"),
                };
                Fix { range: range.end..range.end, text, label }
            }
            Suggestion::Remove => Fix { range: range.clone(), text: String::new(), label: "Remove".to_owned() },
        })
        .collect();
    Diagnostic { range, kind: kind(lint.lint_kind), rule, message: lint.message.clone(), fixes }
}

fn kind(kind: LintKind) -> DiagnosticKind {
    use LintKind::*;
    match kind {
        Spelling => DiagnosticKind::Spelling,
        Typo | Grammar | Agreement | BoundaryError | Capitalization | Eggcorn | Malapropism | Nonstandard
        | Repetition | Usage | WordChoice | WordOrder => DiagnosticKind::Grammar,
        Punctuation | Formatting => DiagnosticKind::Punctuation,
        Style | Enhancement | Readability | Redundancy | Regionalism => DiagnosticKind::Style,
        Miscellaneous => DiagnosticKind::Other,
    }
}
