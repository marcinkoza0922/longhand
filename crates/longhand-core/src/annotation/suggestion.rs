//! Preserve the original target independently of the moving scene anchor.

use super::{Anchor, Annotation, ApplyError, Kind, SceneAnnotations};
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

impl SceneAnnotations {
    /// Check the original target against the current selection before applying.
    pub fn suggestion_edit(&self, id: &str, prose: &str) -> Result<(Range<usize>, String), ApplyError> {
        let a = self.get(id).ok_or(ApplyError::NotASuggestion)?;
        let (Kind::Suggestion, Some(replacement)) = (&a.kind, &a.replacement) else {
            return Err(ApplyError::NotASuggestion);
        };
        let range = self.range(id).ok_or(ApplyError::Orphaned)?;
        let expected = a.expected.as_ref().ok_or(ApplyError::StaleReturn)?;
        let current = Anchor::new(prose, range.clone());
        let before = expected.prefix == current.prefix;
        let after = expected.suffix == current.suffix;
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
        let mut notes = SceneAnnotations::parse(raw).0;
        notes.attach("blue eyes");
        notes.apply_edit(0..4, 5);
        let saved = notes.to_jsonl("green eyes");
        let mut reopened = SceneAnnotations::parse(&saved).0;
        reopened.attach("green eyes");
        assert_eq!(reopened.get("a").unwrap().expected.as_ref().unwrap().quote, "blue");
        assert!(matches!(reopened.suggestion_edit("a", "green eyes"), Err(ApplyError::Changed { .. })));
    }
}
