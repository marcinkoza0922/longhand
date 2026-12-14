//! Word-level marks inside a changed line: splitting a line and its new
//! version into words, spaces and punctuation, and marking the spans that
//! differ.

use similar::{Algorithm, ChangeTag, TextDiff};

use super::{MIN_WORD_RATIO, Span};
use crate::num::LossyFrom;

/// Split an edited line (or value) and its new version into spans, marking
/// the words that differ. Lines with little in common are left unmarked:
/// the whole line changed.
pub fn words(old: &str, new: &str) -> (Vec<Span>, Vec<Span>) {
    let (old_tokens, new_tokens) = (tokens(old), tokens(new));
    let diff = TextDiff::configure().algorithm(Algorithm::Patience).diff_slices(&old_tokens, &new_tokens);
    // Similarity by words, not counting the spaces between them.
    let count = |text: &str| text.split_whitespace().count();
    let same = diff.iter_all_changes().filter(|c| c.tag() == ChangeTag::Equal && !c.value().trim().is_empty()).count();
    let total = count(old) + count(new);
    if total == 0 || f32::lossy_from(2 * same) / f32::lossy_from(total) < MIN_WORD_RATIO {
        let whole = |text: &str| vec![Span { text: text.to_owned(), changed: false }];
        return (whole(old), whole(new));
    }
    let (mut old_spans, mut new_spans) = (Vec::new(), Vec::new());
    for change in diff.iter_all_changes() {
        let text = change.value();
        match change.tag() {
            ChangeTag::Equal => {
                push_span(&mut old_spans, text, false);
                push_span(&mut new_spans, text, false);
            }
            ChangeTag::Delete => push_span(&mut old_spans, text, !text.trim().is_empty()),
            ChangeTag::Insert => push_span(&mut new_spans, text, !text.trim().is_empty()),
        }
    }
    (absorb_spaces(old_spans), absorb_spaces(new_spans))
}

/// Words (letters and digits, with apostrophes inside), runs of spaces,
/// and single other characters: "Hale," is "Hale" and ",", so adding to a
/// list doesn't mark the item before the new one.
pub(super) fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let kind = |c: char| match c {
        c if c.is_alphanumeric() => 0,
        c if c.is_whitespace() => 1,
        _ => 2,
    };
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, &(at, c)) in chars.iter().enumerate() {
        if at == start {
            continue;
        }
        let Some(&(_, prev)) = i.checked_sub(1).and_then(|j| chars.get(j)) else { continue };
        let next = chars.get(i + 1).map(|&(_, n)| n);
        // An apostrophe between letters stays in the word (didn't, Mara's).
        let apostrophe = |c: char| c == '\'' || c == '’';
        let in_word = |c: char, before: char, after: Option<char>| {
            kind(c) == 0 || (apostrophe(c) && before.is_alphanumeric() && after.is_some_and(char::is_alphanumeric))
        };
        let same = match kind(prev) {
            0 => in_word(c, prev, next),
            1 => kind(c) == 1,
            _ => {
                apostrophe(prev)
                    && kind(c) == 0
                    && i.checked_sub(2).and_then(|j| chars.get(j)).is_some_and(|&(_, c)| c.is_alphanumeric())
            }
        };
        if !same {
            out.extend(text.get(start..at));
            start = at;
        }
    }
    if start < text.len() {
        out.extend(text.get(start..));
    }
    out
}

/// Add text to the last span if it is marked the same way, else start one.
fn push_span(spans: &mut Vec<Span>, text: &str, changed: bool) {
    match spans.last_mut() {
        Some(last) if last.changed == changed => last.text.push_str(text),
        _ => spans.push(Span { text: text.to_owned(), changed }),
    }
}

/// A run of spaces alone between two changed spans joins them, so "the
/// grey eyes" reads as one change, not two with a gap.
fn absorb_spaces(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    let mut iter = spans.into_iter().peekable();
    while let Some(span) = iter.next() {
        let between_changes = !span.changed
            && span.text.trim().is_empty()
            && out.last().is_some_and(|s| s.changed)
            && iter.peek().is_some_and(|s| s.changed);
        if between_changes {
            out.last_mut().expect("checked").text.push_str(&span.text);
            let next = iter.next().expect("checked");
            out.last_mut().expect("checked").text.push_str(&next.text);
            continue;
        }
        match out.last_mut() {
            Some(last) if last.changed == span.changed => last.text.push_str(&span.text),
            _ => out.push(span),
        }
    }
    out
}
