//! Explicit proofreading decisions, independent of feedback threads.

use super::{Anchor, DocumentAnnotations, edited};
use crate::language::{Diagnostic, DiagnosticKind};
use crate::review::TextSlot;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ignored {
    pub id: String,
    slot: TextSlot,
    rule: String,
    diagnostic: DiagnosticKind,
    pub(super) anchor: Anchor,
    #[serde(default)]
    source_hash: String,
}

impl Ignored {
    pub fn range(&self) -> Range<usize> {
        self.anchor.hint..self.anchor.hint.saturating_add(self.anchor.quote.len())
    }

    pub fn matches(&self, slot: &TextSlot, text: &str, issue: &Diagnostic) -> bool {
        &self.slot == slot
            && self.rule == issue.rule
            && self.diagnostic == issue.kind
            && self.range() == issue.range
            && self.valid(text)
    }

    fn valid(&self, text: &str) -> bool {
        let range = self.range();
        if text.get(range.clone()) != Some(self.anchor.quote.as_str()) {
            return false;
        }
        let word = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '’');
        self.diagnostic != DiagnosticKind::Spelling
            || !(text
                .get(..range.start)
                .and_then(|s| s.chars().next_back())
                .is_some_and(word)
                || text
                    .get(range.end..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(word))
    }

    fn attach(&mut self, text: &str) -> bool {
        let a = &self.anchor;
        if a.quote.is_empty() {
            return false;
        }
        if self.source_hash == crate::story::stale::prose_hash(text) {
            return self.valid(text);
        }
        let mut hits = text.match_indices(&a.quote).filter(|(start, quote)| {
            let end = start + quote.len();
            text.get(..*start).is_some_and(|s| s.ends_with(&a.prefix))
                && text.get(end..).is_some_and(|s| s.starts_with(&a.suffix))
        });
        let Some((start, _)) = hits.next() else {
            return false;
        };
        if hits.next().is_some() || (a.prefix.is_empty() && a.suffix.is_empty() && text != a.quote)
        {
            return false;
        }
        self.anchor.hint = start;
        self.valid(text)
    }
}

impl DocumentAnnotations {
    pub fn replace_ignored(&mut self, decisions: Vec<Ignored>) {
        self.ignored = decisions;
    }

    pub fn ignored(&self) -> &[Ignored] {
        &self.ignored
    }

    pub fn ignore(&mut self, slot: &TextSlot, text: &str, issue: &Diagnostic, quote: &str) -> bool {
        if quote.is_empty()
            || text.get(issue.range.clone()) != Some(quote)
            || self.ignored.iter().any(|i| i.matches(slot, text, issue))
        {
            return false;
        }
        self.ignored.push(Ignored {
            id: uuid::Uuid::new_v4().to_string(),
            slot: slot.clone(),
            rule: issue.rule.clone(),
            diagnostic: issue.kind,
            anchor: Anchor::new(text, issue.range.clone()),
            source_hash: crate::story::stale::prose_hash(text),
        });
        true
    }

    pub fn stop_ignoring(&mut self, id: &str) {
        self.ignored.retain(|i| i.id != id);
    }

    pub fn check_ignored(&mut self, slot: &TextSlot, text: &str) {
        self.ignored.retain_mut(|i| {
            if &i.slot != slot {
                return true;
            }
            if !i.valid(text) {
                return false;
            }
            i.anchor = Anchor::new(text, i.range());
            i.source_hash = crate::story::stale::prose_hash(text);
            true
        });
    }

    pub(super) fn edit_ignored(&mut self, edit: &Range<usize>, len: usize) {
        self.edit_ignored_slot(&TextSlot::Notes, edit, len);
    }

    pub fn edit_ignored_slot(&mut self, slot: &TextSlot, edit: &Range<usize>, len: usize) {
        self.ignored.retain_mut(|i| {
            if &i.slot != slot {
                return true;
            }
            let r = i.range();
            if edit.start < r.end && edit.end > r.start {
                return false;
            }
            let Some(next) = edited(r, edit, len) else {
                return false;
            };
            i.anchor.hint = next.start;
            true
        });
    }

    pub fn has_ignored_slot(&self, slot: &TextSlot) -> bool {
        self.ignored.iter().any(|i| &i.slot == slot)
    }

    pub(crate) fn attach_ignored(&mut self, source: impl Fn(&TextSlot) -> Option<String>) {
        self.ignored
            .retain_mut(|i| source(&i.slot).is_some_and(|s| i.attach(&s)));
    }

    pub(super) fn parse_ignored(&mut self, line: &str) -> bool {
        #[derive(Deserialize)]
        struct Record {
            kind: String,
            #[serde(flatten)]
            decision: Ignored,
        }
        let Ok(record) = serde_json::from_str::<Record>(line) else {
            return false;
        };
        if record.kind != "ignored-proofreading" {
            return false;
        }
        self.ignored.push(record.decision);
        true
    }

    pub(crate) fn write_ignored(&self, out: &mut String, prose: Option<&str>) {
        #[derive(Serialize)]
        struct Record<'a> {
            kind: &'static str,
            #[serde(flatten)]
            decision: &'a Ignored,
        }
        for i in &self.ignored {
            let mut decision = i.clone();
            if let Some(text) = prose {
                if !i.valid(text) {
                    continue;
                }
                decision.anchor = Anchor::new(text, i.range());
                decision.source_hash = crate::story::stale::prose_hash(text);
            }
            let record = Record {
                kind: "ignored-proofreading",
                decision: &decision,
            };
            out.push_str(
                &serde_json::to_string(&record).expect("proofreading decisions serialize"),
            );
            out.push('\n');
        }
    }
}
