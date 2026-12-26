//! Create, discuss and decide saved feedback using document-qualified keys.

use crate::annotation::{Annotation, Kind, Status, now_rfc3339};
use crate::issue::{Issue, IssueKind, IssueStatus, id_base};
use crate::review::{Document, Reply, ReviewKey, Target, TextSlot};
use crate::{Error, Project, Result, Slug};

fn required(text: &str) -> Result<String> {
    if text.trim().is_empty() {
        return Err(Error::Invalid("Enter text.".into()));
    }
    Ok(text.trim().into())
}

impl Project {
    pub(crate) fn new_issue_id(&self, summary: &str) -> Slug {
        let suggestions = self.record_suggestions().0;
        Slug::unique(id_base(summary), |id| {
            self.finding_path(id).exists()
                || self.finding(id).is_some()
                || suggestions.iter().any(|p| p.issue.as_ref() == Some(id))
                || self
                    .annotations
                    .values()
                    .chain(self.entry_feedback.values().map(|f| &f.notes))
                    .any(|notes| notes.iter().any(|(a, _)| a.issue.as_ref() == Some(id)))
        })
    }

    pub fn report_issue(&mut self, kind: IssueKind, summary: &str, author: &str, target: &Target) -> Result<Slug> {
        self.report_with_evidence(kind, summary, author, target, Vec::new(), false)
    }

    pub fn report_with_evidence(&mut self, kind: IssueKind, summary: &str, author: &str, target: &Target, evidence: Vec<String>, uncertain: bool) -> Result<Slug> {
        let author = required(author)?;
        let summary = required(summary)?;
        let summary = summary.as_str();
        if let Target::Scene(id, range) = target {
            self.check_review_target(id)?;
            return self.create_review_finding(kind, summary, &author, &[(id.clone(), range.clone(), String::new())], vec![], evidence, uncertain);
        }
        self.check_issue_selection(target)?;
        let id = self.new_issue_id(summary);
        let mut issue = Issue::new(id.clone(), kind, summary, author, Vec::new());
        issue.evidence = evidence;
        issue.uncertain = uncertain;
        issue.entries.push(self.entry_location(target, "")?);
        self.write_finding(self.placed(issue))?;
        Ok(id)
    }

    pub fn add_issue_location(&mut self, id: &Slug, target: &Target, note: &str) -> Result<()> {
        if let Target::Scene(scene, range) = target {
            self.check_review_target(scene)?;
            return self.add_passage(id, scene, range.clone(), note);
        }
        self.check_issue_selection(target)?;
        let mut location = self.entry_location(target, note)?;
        location.extra.insert("added_by".into(), crate::annotation::AUTHOR_HUMAN.into());
        self.edit_finding(id, |project, placed| {
            if placed.finding().entries.iter().any(|old| project.same_entry_location(old, &location)) {
                return Err(Error::Invalid("This location is already linked.".into()));
            }
            if !placed.finding().status.is_open() {
                return Err(Error::Invalid("Reopen the issue first.".into()));
            }
            placed.edit(|issue| issue.entries.push(location));
            Ok(())
        })
    }

    fn check_issue_selection(&self, target: &Target) -> Result<()> {
        if let Target::EntryText(id, slot, range) = target
            && self.slot_text(id, slot)?.get(range.clone()).is_none_or(|s| s.trim().is_empty())
        {
            return Err(Error::Invalid("Select text for the issue.".into()));
        }
        Ok(())
    }

    pub fn comment(&mut self, target: &Target, author: &str, body: &str) -> Result<ReviewKey> {
        let mut note = Annotation::new(Kind::Comment, required(author)?);
        note.body = required(body)?;
        self.add_feedback(target, note)
    }

    /// Save the selected fixes together in one document's feedback file.
    pub fn suggest_fixes(&mut self, doc:&Document, fixes:&[(TextSlot, crate::language::Diagnostic, crate::language::Fix)]) -> Result<usize> {
        let mut notes = self.checked_notes(doc)?;
        let mut added = 0;
        for (slot, diagnostic,fix) in fixes {
            let target = match doc {
                Document::Scene(id) => Target::Scene(id.clone(),fix.range.clone()),
                Document::Entry(id) => Target::EntryText(id.clone(),slot.clone(),fix.range.clone()),
            };
            let source = self.review_source(&target)?;
            let quote = source.get(fix.range.clone()).ok_or_else(||Error::Invalid("The passage changed.".into()))?;
            if quote==fix.text || !diagnostic.fixes.contains(fix) {return Err(Error::Invalid("Review the fix again.".into()));}
            let mut note = Annotation::new(Kind::Suggestion,crate::annotation::AUTHOR_HARPER);
            if let Document::Entry(_) = doc {
                note.entry = Some(self.entry_location(&target,"")?.evidence);
            }
            let duplicate=notes.iter().any(|(old,range)|old.kind==Kind::Suggestion && old.status.is_open()
                && range==Some(&fix.range) && old.entry==note.entry && old.replacement.as_ref()==Some(&fix.text)
                && old.anchor.as_ref().is_some_and(|a|a.quote==quote));
            if duplicate {continue;}
            note.body.clone_from(&diagnostic.message);
            note.extra.insert("harper_rule".into(),diagnostic.rule.clone().into());
            note.replacement=Some(fix.text.clone());
            notes.add(note,Some(fix.range.clone()),&source);
            added+=1;
        }
        if added>0 {self.write_notes(doc,notes)?;}
        Ok(added)
    }

    pub fn suggest_text(
        &mut self,
        target: &Target,
        author: &str,
        replacement: &str,
        reason: &str,
        issue: Option<Slug>,
    ) -> Result<ReviewKey> {
        self.check_issue_link(issue.as_ref())?;
        let mut note = Annotation::new(Kind::Suggestion, required(author)?);
        note.body = reason.trim().into();
        note.replacement = Some(replacement.into());
        note.issue = issue;
        self.add_feedback(target, note)
    }

    /// Continue one interrupted typing gesture only while its exact saved version is open.
    pub fn save_typed_suggestion(
        &mut self,
        target: &Target,
        base: &str,
        saved: Option<&Annotation>,
        replacement: &str,
        reason: &str,
    ) -> Result<Option<Annotation>> {
        let (doc, range) = match target {
            Target::Scene(id, range) => (Document::Scene(id.clone()), range),
            Target::EntryText(id, TextSlot::Notes, range) => (Document::Entry(id.clone()), range),
            Target::Entry(_) | Target::Field(..) | Target::EntryText(..) => {
                return Err(Error::Invalid("Choose scene prose or entry Notes.".into()));
            }
        };
        let changed = || Error::Invalid("The passage or suggestion changed. Review it again.".into());
        if self.review_source(target)? != base {
            return Err(changed());
        }
        let original = base.get(range.clone()).ok_or_else(changed)?;
        let mut notes = self.checked_notes(&doc)?;
        let id = if let Some(previous) = saved {
            let id = &previous.id;
            if notes.get(id) != Some(previous) || previous.kind != Kind::Suggestion
                || previous.author != crate::annotation::AUTHOR_HUMAN || !previous.status.is_open()
                || previous.entry.is_some() != matches!(doc, Document::Entry(_))
            {
                return Err(changed());
            }
            if original == replacement {
                notes.set_status(id, Status::Rejected);
                self.write_notes(&doc, notes)?;
                return Ok(None);
            }
            notes.place(id, range.clone(), base);
            notes.update(id, |note| {
                note.expected = note.anchor.clone();
                note.replacement = Some(replacement.to_owned());
                note.body = reason.trim().into();
            });
            id.clone()
        } else {
            if original == replacement {
                return Ok(None);
            }
            let key = self.suggest_text(target, crate::annotation::AUTHOR_HUMAN, replacement, reason, None)?;
            let (_, id) = key.annotation()?;
            return self.checked_notes(&doc)?.get(id).cloned().map(Some).ok_or_else(changed);
        };
        self.write_notes(&doc, notes)?;
        self.checked_notes(&doc)?.get(&id).cloned().map(Some).ok_or_else(changed)
    }

    pub(crate) fn check_issue_link(&self, issue: Option<&Slug>) -> Result<()> {
        if let Some(id) = issue {
            self.check_finding_on_disk(id)?;
            if self.finding(id).is_none() {
                return Err(Error::Invalid("The issue is missing.".into()));
            }
        }
        Ok(())
    }

    fn add_feedback(&mut self, target: &Target, mut note: Annotation) -> Result<ReviewKey> {
        let (doc, range, source) = match target {
            Target::Scene(id, range) => {
                let source = self.scene(id).ok_or_else(|| Error::Invalid("Missing scene.".into()))?.prose();
                (Document::Scene(id.clone()), Some(range.clone()), source.to_owned())
            }
            Target::Entry(_) | Target::Field(..) | Target::EntryText(..) => {
                let location = self.entry_location(target, "")?;
                note.entry = Some(location.evidence);
                let (range, source) = if let Target::EntryText(id, slot, range) = target {
                    (Some(range.clone()), self.slot_text(id, slot)?)
                } else {
                    (None, String::new())
                };
                (Document::Entry(location.entry), range, source)
            }
        };
        let quote = range.as_ref().and_then(|r| source.get(r.clone()));
        if range.is_some() && quote.is_none()
            || note.kind == Kind::Comment && quote.is_some_and(|q| q.trim().is_empty())
            || note.kind == Kind::Suggestion && (quote.is_none() || quote == note.replacement.as_deref())
        {
            return Err(Error::Invalid("Select text or propose a change.".into()));
        }
        if let Document::Entry(id) = &doc {
            self.check_entry_source(id)?;
        }
        let mut notes = self.checked_notes(&doc)?;
        let id = notes.add(note, range, &source);
        self.write_notes(&doc, notes)?;
        Ok(match doc {
            Document::Scene(scene) => ReviewKey::Scene(scene, id),
            Document::Entry(entry) => ReviewKey::Entry(entry, id),
        })
    }

    pub fn reply(&mut self, key: &ReviewKey, author: &str, body: &str) -> Result<()> {
        let body = required(body)?;
        let author = required(author)?;
        if let ReviewKey::Issue(id) = key {
            let previous = self.finding(id).ok_or_else(|| Error::Invalid("Missing issue.".into()))?.finding().clone();
            self.follow_finding_file(id)?;
            let mut issue = self.finding(id).ok_or_else(|| Error::Invalid("Missing issue.".into()))?.finding().clone();
            if !issue.replies.starts_with(&previous.replies)
                || (Issue { replies: previous.replies.clone(), ..issue.clone() }) != previous
            {
                return Err(Error::ChangedOnDisk(self.finding_path(id)));
            }
            if !issue.status.is_open() {
                return Err(Error::Invalid("Reopen the issue first.".into()));
            }
            issue.replies.push(Reply {
                id: uuid::Uuid::new_v4().to_string(),
                author,
                body,
                created: now_rfc3339(),
                extra: toml::Table::new(),
            });
            return self.write_finding(self.placed(issue));
        }
        let (doc, id) = key.annotation()?;
        let mut notes = self.notes_for_reply(&doc, id)?;
        if !notes.get(id).is_some_and(|a| a.kind == Kind::Comment && !a.is_reply() && a.status.is_open()) {
            return Err(Error::Invalid("Choose an open comment.".into()));
        }
        let mut reply = Annotation::new(Kind::Comment, author);
        reply.body = body;
        reply.reply_to = Some(id.into());
        notes.add(reply, None, "");
        self.write_notes(&doc, notes)
    }

    pub fn resolve_thread(&mut self, key: &ReviewKey, resolved: bool) -> Result<()> {
        if let ReviewKey::Issue(id) = key {
            return self.set_finding_status(id, if resolved { IssueStatus::Resolved } else { IssueStatus::Open }, None);
        }
        let (doc, id) = key.annotation()?;
        let mut notes = self.checked_notes(&doc)?;
        if !notes.get(id).is_some_and(|a| a.kind == Kind::Comment && !a.is_reply()) {
            return Err(Error::Invalid("Choose a comment.".into()));
        }
        notes.set_status(id, if resolved { Status::Resolved } else { Status::Open });
        self.write_notes(&doc, notes)
    }

    pub fn link_suggestion(&mut self, key: &ReviewKey, issue: Option<Slug>) -> Result<()> {
        self.check_issue_link(issue.as_ref())?;
        if let ReviewKey::Record(id) = key {
            let mut record = self.record_suggestion(id)?;
            let before = record.clone();
            record.issue = issue;
            return self.replace_suggestion(&before, &record);
        }
        let (doc, id) = key.annotation()?;
        let mut notes = self.checked_notes(&doc)?;
        if !notes.get(id).is_some_and(|a| a.kind == Kind::Suggestion) {
            return Err(Error::Invalid("Choose a suggestion.".into()));
        }
        notes.update(id, |a| a.issue = issue);
        self.write_notes(&doc, notes)
    }

    pub fn decide_suggestion(&mut self, key: &ReviewKey, accept: bool) -> Result<()> {
        if let ReviewKey::Record(id) = key {
            return if accept { self.accept_proposal(id) } else { self.reject_proposal(id) };
        }
        let (doc, id) = key.annotation()?;
        let mut notes = self.checked_notes(&doc)?;
        let note = notes
            .get(id)
            .filter(|a| a.kind == Kind::Suggestion && a.status.is_open())
            .ok_or_else(|| Error::Invalid("Choose an open suggestion.".into()))?;
        if !accept {
            notes.set_status(id, Status::Rejected);
            return self.write_notes(&doc, notes);
        }
        let slot = note.entry.as_ref().and_then(|e| e.slot());
        let mut source = match &doc {
            Document::Scene(scene) => {
                self.scene(scene).ok_or_else(|| Error::Invalid("Missing scene.".into()))?.prose().to_owned()
            }
            Document::Entry(entry) => {
                self.check_entry_source(entry)?;
                self.slot_text(entry, slot.as_ref().ok_or_else(|| Error::Invalid("Missing slot.".into()))?)?
            }
        };
        let (range, replacement) = notes
            .suggestion_edit(id, &source)
            .map_err(|_| Error::Invalid("The passage changed. Review it again.".into()))?;
        let start = range.start;
        source.replace_range(range.clone(), &replacement);
        match &doc {
            Document::Scene(scene) => {
                notes.apply_edit(range, replacement.len());
                self.save_scene_prose(scene, &source)?;
            }
            Document::Entry(entry) => {
                let mut draft = self.entity(entry).ok_or_else(|| Error::Invalid("Missing entry.".into()))?.clone();
                match slot.ok_or_else(|| Error::Invalid("Missing slot.".into()))? {
                    TextSlot::Notes => draft.set_prose(&source),
                    TextSlot::Field(key) => {
                        let mut meta = draft.meta().clone();
                        if key == "name" {
                            meta.name.clone_from(&source);
                        } else {
                            meta.set_field(&key, Some(source.clone().into()));
                        }
                        draft.set_meta(meta)?;
                    }
                }
                self.validate_entry_edit(&draft)?;
                self.write_entity(draft.meta().clone(), draft.prose(), true)?;
            }
        }
        notes.place(id, start..start + replacement.len(), &source);
        notes.set_status(id, Status::Applied);
        self.write_notes(&doc, notes)
            .map_err(|e| Error::Invalid(format!("The text was saved. The decision is pending. {e}")))
    }

    /// Recover a pending text decision when the exact intended change is already present.
    pub fn mark_text_accepted(&mut self, key: &ReviewKey) -> Result<()> {
        let (doc, id) = key.annotation()?;
        let mut notes = self.checked_notes(&doc)?;
        let note = notes
            .get(id)
            .filter(|a| a.kind == Kind::Suggestion && a.status.is_open())
            .ok_or_else(|| Error::Invalid("Choose an open suggestion.".into()))?;
        let source = match &doc {
            Document::Scene(scene) => {
                self.scene(scene).ok_or_else(|| Error::Invalid("Missing scene.".into()))?.prose().to_owned()
            }
            Document::Entry(entry) => {
                self.check_entry_source(entry)?;
                let slot =
                    note.entry.as_ref().and_then(|e| e.slot()).ok_or_else(|| Error::Invalid("Missing slot.".into()))?;
                self.slot_text(entry, &slot)?
            }
        };
        let expected = note.expected.as_ref().ok_or_else(|| Error::Invalid("Missing original.".into()))?;
        let replacement = note.replacement.as_deref().ok_or_else(|| Error::Invalid("Missing replacement.".into()))?;
        let context = format!("{}{}{}", expected.prefix, replacement, expected.suffix);
        let mut matches = source.match_indices(&context);
        let start = matches
            .next()
            .filter(|_| matches.next().is_none())
            .ok_or_else(|| Error::Invalid("Review the original and current text again.".into()))?
            .0
            + expected.prefix.len();
        notes.place(id, start..start + replacement.len(), &source);
        notes.set_status(id, Status::Applied);
        self.write_notes(&doc, notes)
    }

    /// Repair placement without changing the original evidence or the text slot.
    pub fn place_feedback(&mut self, key: &ReviewKey, target: &Target) -> Result<()> {
        let (doc, id) = key.annotation()?;
        let mut notes = self.checked_notes(&doc)?;
        let note = notes
            .get(id)
            .filter(|a| !a.is_reply() && matches!(a.kind, Kind::Comment | Kind::Suggestion))
            .ok_or_else(|| Error::Invalid("Choose a comment or suggestion.".into()))?;
        let (range, source) = match (&doc, target) {
            (Document::Scene(scene), Target::Scene(id, range)) if scene == id => {
                let scene = self.scene(id).ok_or_else(|| Error::Invalid("Missing scene.".into()))?;
                (range, scene.prose().to_owned())
            }
            (Document::Entry(entry), Target::EntryText(id, slot, range))
                if entry == id && note.entry.as_ref().and_then(|e| e.slot()).as_ref() == Some(slot) =>
            {
                self.check_entry_source(id)?;
                (range, self.slot_text(id, slot)?)
            }
            _ => return Err(Error::Invalid("Select text in the original source.".into())),
        };
        if source.get(range.clone()).is_none_or(|text| text.is_empty() && note.kind == Kind::Comment) {
            return Err(Error::Invalid("Check the selection.".into()));
        }
        notes.place(id, range.clone(), &source);
        self.write_notes(&doc, notes)
    }
}

impl ReviewKey {
    fn annotation(&self) -> Result<(Document, &str)> {
        match self {
            Self::Scene(id, note) => Ok((Document::Scene(id.clone()), note)),
            Self::Entry(id, note) => Ok((Document::Entry(id.clone()), note)),
            Self::Issue(_) | Self::Record(_) | Self::Language { .. } | Self::Stale(_) => {
                Err(Error::Invalid("Choose an annotation.".into()))
            }
        }
    }
}
