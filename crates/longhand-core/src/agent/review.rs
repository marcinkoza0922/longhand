//! Resolve exact quotes and check document-qualified feedback permissions.

use std::ops::Range;
use std::path::PathBuf;

use super::{Agent, annotations::locate_quote, invalid};
use crate::annotation::Kind;
use crate::review::{Document, ReviewKey, Target, TextSlot};
use crate::{Project, Result, Slug};

pub enum Position {
    Before,
    After,
}

impl Project {
    /// Older records have no attribution for their source hashes.
    pub fn review_record_author(&self, record: &crate::story::RecordRef) -> Option<&str> {
        use crate::story::{Event, Fact, RecordRef, Thread};
        match record {
            RecordRef::Entity(id) => self.entity(id)?.meta().extra.get("source_agent")?.as_str(),
            RecordRef::Event(id) => self.record::<Event>(id)?.extra.get("source_agent")?.as_str(),
            RecordRef::Fact(id) => self.record::<Fact>(id)?.extra.get("source_agent")?.as_str(),
            RecordRef::Thread(id) => self.record::<Thread>(id)?.extra.get("source_agent")?.as_str(),
        }
    }

    pub fn agent_quote(
        &self,
        document: &Document,
        slot: Option<TextSlot>,
        quote: &str,
        paragraph: Option<usize>,
        occurrence: Option<usize>,
    ) -> Result<Target> {
        if quote.trim().is_empty() {
            return Err(invalid("Give a nonblank exact quote."));
        }
        match (document, slot) {
            (Document::Scene(id), None) => {
                self.check_review_target(id)?;
                let text = self.scene(id).ok_or_else(|| invalid("Missing scene."))?.prose();
                let range = locate_quote(text, quote, paragraph, occurrence).map_err(invalid)?;
                Ok(Target::Scene(id.clone(), range))
            }
            (Document::Entry(id), Some(slot)) => {
                self.check_entry_source(id)?;
                let text = self.slot_text(id, &slot)?;
                let range = locate_quote(&text, quote, paragraph, occurrence).map_err(invalid)?;
                Ok(Target::EntryText(id.clone(), slot, range))
            }
            (Document::Entry(_), None) | (Document::Scene(_), Some(_)) => Err(invalid("Check the text slot.")),
        }
    }

    pub fn agent_suggest_text(
        &mut self,
        agent: &Agent,
        mut target: Target,
        position: Option<Position>,
        replacement: &str,
        body: &str,
        issue: Option<Slug>,
    ) -> Result<ReviewKey> {
        let range: &mut Range<usize> = match &mut target {
            Target::Scene(_, range) | Target::EntryText(_, _, range) => range,
            Target::Entry(_) | Target::Field(..) => return Err(invalid("Give a quote or use suggest_entry_change.")),
        };
        if range.start >= range.end {
            return Err(invalid("Give a nonempty reference quote."));
        }
        match position {
            Some(Position::Before) => range.end = range.start,
            Some(Position::After) => range.start = range.end,
            None => {}
        }
        self.suggest_text(&target, &agent.author(), replacement, body, issue)
    }

    pub fn agent_resolve_feedback(&mut self, agent: &Agent, document: &Document, id: &str) -> Result<PathBuf> {
        let (notes, key, path) = match document {
            Document::Scene(scene) => (
                self.saved_annotations(scene),
                ReviewKey::Scene(scene.clone(), id.into()),
                self.annotations_path(scene),
            ),
            Document::Entry(entry) => (
                self.entry_annotations(entry)
                    .ok_or_else(|| invalid("Missing entry feedback."))?,
                ReviewKey::Entry(entry.clone(), id.into()),
                self.entry_feedback_path(entry),
            ),
        };
        let note = notes.get(id).ok_or_else(|| invalid(format!("no annotation `{id}`")))?;
        if let Some(root) = &note.reply_to {
            return Err(invalid(format!("{id} is a reply. Resolve the thread at {root}.")));
        }
        if !note.status.is_open() {
            return Err(invalid("Choose an open root annotation."));
        }
        if note.author != agent.author() {
            return Err(invalid(format!(
                "This annotation is by {}. You can only resolve your own annotations. Reply instead",
                if note.author == "human" {
                    "the writer"
                } else {
                    &note.author
                }
            )));
        }
        match note.kind {
            Kind::Comment => self.resolve_thread(&key, true)?,
            Kind::Suggestion => self.decide_suggestion(&key, false)?,
            Kind::Link
            | Kind::NoLink
            | Kind::Revision
            | Kind::NextTime
            | Kind::Cut
            | Kind::SceneVersion
            | Kind::ReaderHighlight
            | Kind::Todo
            | Kind::Provisional
            | Kind::Other(_) => return Err(invalid("Only comments and suggestions can be resolved.")),
        }
        Ok(self.relative(&path))
    }
}
