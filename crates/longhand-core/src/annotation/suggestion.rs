//! Preserve the original target independently of the moving document anchor.

use super::{Anchor, Annotation, ApplyError, Kind, DocumentAnnotations};
use std::ops::Range;

impl Annotation {
    pub(super) fn capture_expected(&mut self) {
        if self.kind != Kind::Suggestion || self.expected.is_some() {
            return;
        }
        self.expected = match self.extra.get("returned") {
            Some(origin) => origin.get("anchor").and_then(|v| serde_json::from_value(v.clone()).ok()),
            None => self.anchor.clone(),
        };
    }
}

impl Anchor {
    /// A hint alone cannot distinguish repeated occurrences when applying an edit.
    fn unambiguous(&self, text: &str, range: &Range<usize>) -> bool {
        let context = format!("{}{}{}", self.prefix, self.quote, self.suffix);
        if context.is_empty() {
            return text.is_empty();
        }
        if !self.quote.is_empty() && super::attach::occurrences(text, &self.quote).take(2).count() == 1 {
            return true;
        }
        let mut matches = super::attach::occurrences(text, &context);
        matches.next().is_some_and(|start| start + self.prefix.len() == range.start) && matches.next().is_none()
    }
}

impl DocumentAnnotations {
    /// Check the original target against the current selection before applying.
    /// Successful reattachment alone cannot authorize a replacement
    /// (`docs/spec/review.md#review-017`).
    pub fn suggestion_edit(&self, id: &str, prose: &str) -> Result<(Range<usize>, String), ApplyError> {
        let a = self.get(id).ok_or(ApplyError::NotASuggestion)?;
        let (Kind::Suggestion, Some(replacement)) = (&a.kind, &a.replacement) else {
            return Err(ApplyError::NotASuggestion);
        };
        if !a.status.is_open() {
            return Err(ApplyError::NotASuggestion);
        }
        let range = self.range(id).ok_or(ApplyError::Orphaned)?;
        let expected = a.expected.as_ref().ok_or(ApplyError::StaleReturn)?;
        let current = Anchor::new(prose, range.clone());
        let before = expected.prefix == current.prefix;
        let after = expected.suffix == current.suffix;
        if prose.get(range.clone()).is_none() || !expected.unambiguous(prose, &range) {
            if a.extra.contains_key("returned") {
                return Err(ApplyError::StaleReturn);
            }
            return Err(ApplyError::Changed { now: current.quote });
        }
        if a.extra.contains_key("returned") {
            let context = if range.is_empty() { before && after } else { before || after };
            if !a.status.is_open() || !context || current.quote != expected.quote {
                return Err(ApplyError::StaleReturn);
            }
        } else if current.quote != expected.quote || (range.is_empty() && !(before && after)) {
            return Err(ApplyError::Changed { now: current.quote });
        }
        Ok((range, replacement.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_anchor_moves_but_the_expected_text_survives() {
        let raw = r#"{"id":"a","kind":"suggestion","anchor":{"quote":"blue","hint":0},"replacement":"grey"}"#;
        let mut notes = DocumentAnnotations::parse(raw).0;
        notes.attach("blue eyes");
        notes.apply_edit(0..4, 5);
        let saved = notes.to_jsonl("green eyes");
        let mut reopened = DocumentAnnotations::parse(&saved).0;
        reopened.attach("green eyes");
        assert_eq!(reopened.get("a").unwrap().expected.as_ref().unwrap().quote, "blue");
        assert!(matches!(reopened.suggestion_edit("a", "green eyes"), Err(ApplyError::Changed { .. })));
    }
}
