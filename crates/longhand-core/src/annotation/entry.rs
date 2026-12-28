//! Read and place Codex feedback independently in each text slot.

use super::{Annotation, BadLine, Kind, Line, SceneAnnotations, Status};
use crate::review::TextSlot;

impl SceneAnnotations {
    pub(crate) fn parse_entry(text: &str) -> (Self, Vec<BadLine>) {
        let mut set = Self::default();
        let mut bad = Vec::new();
        for (ix, raw) in text.lines().enumerate() {
            if raw.trim().is_empty() {
                continue;
            }
            if set.parse_ignored(raw) { continue; }
            match serde_json::from_str::<Annotation>(raw) {
                Ok(mut item) if item.valid_entry() && set.get(&item.id).is_none() => {
                    item.extra.retain(|key, _| !crate::review::EVIDENCE_KEYS.contains(&key.as_str()));
                    set.append(item, None);
                }
                result => {
                    let message = result
                        .err()
                        .map_or_else(|| "Invalid or duplicate entry feedback.".to_owned(), |e| e.to_string());
                    bad.push(BadLine { line: ix + 1, message });
                    set.lines.push(Line::Raw(raw.into()));
                }
            }
        }
        for item in &set.items {
            if let Some(parent) = &item.reply_to
                && !set.get(parent).is_some_and(|root| root.kind == Kind::Comment && !root.is_reply())
            {
                bad.push(BadLine { line: 0, message: format!("Missing thread {parent}.") });
            }
        }
        (set, bad)
    }

    pub(crate) fn attach_entry(&mut self, source: impl Fn(&TextSlot) -> Option<String>) {
        self.attach_ignored(&source);
        let mut slots = std::collections::HashMap::new();
        for (item, range) in self.items.iter().zip(&mut self.ranges) {
            *range = None;
            if let Some(slot) = item.entry.as_ref().and_then(|e| e.slot())
                && let Some(text) = slots.entry(slot.clone()).or_insert_with(|| source(&slot))
                && let Some(anchor) = &item.anchor
            {
                *range = anchor.locate(text);
            }
        }
    }

    /// The anchors are already in their respective slots.
    pub(crate) fn entry_jsonl(&self) -> String {
        let mut copy = self.clone();
        copy.ranges.fill(None);
        let mut out = copy.to_jsonl("");
        self.write_ignored(&mut out, None);
        out
    }
}

impl Annotation {
    fn valid_entry(&self) -> bool {
        if self.id.is_empty()
            || self.target.is_some()
            || self.field.is_some()
            || self.field_value.is_some()
            || self.pass.is_some()
            || self.original.is_some()
        {
            return false;
        }
        if self.is_reply() {
            return self.kind == Kind::Comment
                && self.entry.is_none()
                && self.anchor.is_none()
                && self.expected.is_none()
                && self.replacement.is_none()
                && self.issue.is_none()
                && !self.body.trim().is_empty();
        }
        if !self.entry.as_ref().is_some_and(|e| e.valid(self.anchor.as_ref())) {
            return false;
        }
        match self.kind {
            Kind::Comment => {
                matches!(self.status, Status::Open | Status::Resolved)
                    && !self.body.trim().is_empty()
                    && self.anchor.as_ref().is_none_or(|a| !a.quote.trim().is_empty())
                    && self.expected.is_none()
                    && self.replacement.is_none()
                    && self.issue.is_none()
            }
            Kind::Suggestion => {
                self.anchor.is_some()
                    && self.expected.is_some()
                    && self.replacement.is_some()
                    && self.status != Status::Resolved
            }
            Kind::Link
            | Kind::NoLink
            | Kind::Revision
            | Kind::NextTime
            | Kind::Cut
            | Kind::SceneVersion
            | Kind::ReaderHighlight
            | Kind::Todo
            | Kind::Provisional
            | Kind::Other(_) => false,
        }
    }
}
