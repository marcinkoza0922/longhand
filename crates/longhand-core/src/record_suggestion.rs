//! Record suggestions from writers and agents
//! (`docs/design/agents/proposals.md`).
//!
//! Each `suggestions/<id>.toml` stores the original target (`base`) and
//! the suggested version (`proposed`). [`Project::record_suggestions`]
//! reads the folder on each call.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entity::EntityType;
use crate::{Error, Problem, Project, Result, Slug};

pub const SUGGESTIONS_DIR: &str = "suggestions";
mod entry;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    #[default]
    Open,
    Accepted,
    Rejected,
}

impl Decision {
    fn open(&self) -> bool { *self == Self::Open }
}

/// The record a suggestion changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "kebab-case")]
pub enum Target {
    Entity(Slug),
    EntityType(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
    Field { target: String, key: String },
    FieldValue { target: String, item: Slug, key: String },
    View(Slug),
    DeleteTravel(crate::agent::TravelDeletion),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordSuggestion {
    #[serde(default, skip_serializing_if = "Decision::open")]
    pub status: Decision,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<Slug>,
    /// `p-` and short random hex; also the file stem.
    pub id: String,
    /// The writer or agent who made the suggestion.
    pub author: String,
    /// RFC 3339, UTC.
    pub created: String,
    /// The title of the task it was made in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The reason for the change.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub target: Target,
    /// The target's file, relative to the project root, `/`-separated.
    pub path: String,
    /// The target file's text when the suggestion was made.
    pub base: String,
    /// The target as the writer or agent suggests it should be.
    pub proposed: String,
    /// Keys this version doesn't know, kept so they survive a rewrite.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// How a suggestion relates to its target as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordSuggestionState {
    /// The proposed values can be applied.
    Current,
    /// The change conflicts with the current target or schema.
    TargetChanged,
    /// The target no longer exists. Only rejection is available.
    TargetMissing,
}

impl RecordSuggestion {
    pub fn planning(&self) -> bool {
        matches!(self.target, Target::Field { .. } | Target::FieldValue { .. } | Target::View(_))
    }

    /// The suggestion as its file's text.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::serialize("suggestion", e))
    }

    /// The file a suggestion lives in, relative to the project root.
    pub fn file_path(id: &str) -> PathBuf {
        Path::new(SUGGESTIONS_DIR).join(format!("{id}.toml"))
    }
}

impl Project {
    /// Every suggestion in `suggestions/`, oldest first, and problems with
    /// files that don't parse (those are left alone).
    pub fn record_suggestions(&self) -> (Vec<RecordSuggestion>, Vec<Problem>) {
        let dir = self.root().join(SUGGESTIONS_DIR);
        let mut problems = Vec::new();
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), problems),
            Err(e) => return (Vec::new(), vec![Problem { path: dir, message: e.to_string() }]),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    problems.push(Problem { path: dir.clone(), message: e.to_string() });
                    continue;
                }
            };
            let path = entry.path();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
            if !path.is_file() || path.extension().is_none_or(|e| e != "toml") || stem.starts_with('.') {
                continue;
            }
            match self.record_suggestion(&stem) {
                Ok(p) if p.id == stem => out.push(p),
                Ok(p) => problems.push(Problem {
                    path,
                    message: format!("the suggestion's id is {:?}, but its file is named {stem}.toml", p.id),
                }),
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
        out.sort_by(|a, b| (&a.created, &a.id).cmp(&(&b.created, &b.id)));
        (out, problems)
    }

    pub fn open_record_suggestions(&self) -> (Vec<RecordSuggestion>, Vec<Problem>) {
        let (mut rows, problems) = self.record_suggestions();
        rows.retain(|p| p.status == Decision::Open);
        (rows, problems)
    }

    pub fn open_record_suggestion(&self, id: &str) -> Result<RecordSuggestion> {
        let record = self.record_suggestion(id)?;
        if !record.status.open() {
            return Err(Error::Invalid("This suggestion has already been decided.".into()));
        }
        Ok(record)
    }

    pub fn record_suggestion(&self, id: &str) -> Result<RecordSuggestion> {
        Slug::new(id)?;
        let path = self.root().join(RecordSuggestion::file_path(id));
        if !path.is_file() {
            return Err(Error::Invalid(format!("no suggestion {id}")));
        }
        let suggestion = read_record_suggestion(&crate::fsutil::checked_path(self.root(), &format!("suggestions/{id}.toml"))?)?;
        if suggestion.status.open() == suggestion.decided_at.is_some() {
            return Err(Error::Invalid("The decision and its date disagree.".into()));
        }
        if suggestion.id != id { return Err(Error::Invalid("The suggestion id does not match its file.".into())); }
        Ok(suggestion)
    }

    /// The current target path relative to the project root, if it exists.
    /// A type's folder may have moved since we saved `suggestion.path`.
    pub fn record_suggestion_target_path(&self, suggestion: &RecordSuggestion) -> Option<PathBuf> {
        let abs = match &suggestion.target {
            Target::Field { .. } => self.root().join("longhand.toml"),
            Target::FieldValue { target, item, .. } => if target == "scene" { self.document_path(item) }
                else { self.root().join(crate::structure::STRUCTURE_FILE) },
            Target::DeleteTravel(item) => self.root().join(item.path()),
            Target::View(id) => self.root().join(format!("views/{id}.toml")),
            Target::Entity(id) => self.entity_path(id)?,
            Target::EntityType(id) => {
                self.entity_type(id)?;
                self.entity_type_path(id)
            }
            Target::Event(id) => {
                self.record::<crate::story::Event>(id)?;
                self.record_path::<crate::story::Event>(id)
            }
            Target::Fact(id) => {
                self.record::<crate::story::Fact>(id)?;
                self.record_path::<crate::story::Fact>(id)
            }
            Target::Thread(id) => {
                self.record::<crate::story::Thread>(id)?;
                self.record_path::<crate::story::Thread>(id)
            }
        };
        abs.strip_prefix(self.root()).ok().map(Path::to_path_buf)
    }

    /// The text of the suggestion's target file now, if it exists.
    pub fn record_suggestion_current_text(&self, suggestion: &RecordSuggestion) -> Option<String> {
        if suggestion.planning() { return self.planning_base(&suggestion.target).ok(); }
        let relative = self.record_suggestion_target_path(suggestion)?;
        let path = crate::fsutil::checked_path(self.root(), &relative.to_string_lossy()).ok()?;
        fs::read_to_string(path).ok()
    }

    pub fn record_suggestion_state(&self, suggestion: &RecordSuggestion) -> RecordSuggestionState {
        if let Some(id) = suggestion.entry_id() {
            if self.entity(id).is_none() {
                return RecordSuggestionState::TargetMissing;
            }
            return if self.merge_entry_suggestion(suggestion, id).is_ok() {
                RecordSuggestionState::Current
            } else {
                RecordSuggestionState::TargetChanged
            };
        }
        if let Target::DeleteTravel(item) = &suggestion.target {
            return match self.record_suggestion_current_text(suggestion) {
                None => RecordSuggestionState::TargetMissing,
                Some(text) if text == suggestion.base && item.without_target(&text).is_ok_and(|after| after == suggestion.proposed) => RecordSuggestionState::Current,
                Some(_) => RecordSuggestionState::TargetChanged,
            };
        }
        match self.record_suggestion_current_text(suggestion) {
            None => RecordSuggestionState::TargetMissing,
            Some(text) if text == suggestion.base => {
                if suggestion.planning() && self.check_evidence(suggestion).is_err() { RecordSuggestionState::TargetChanged }
                else { RecordSuggestionState::Current }
            }
            Some(text) if !suggestion.planning() && text == suggestion.proposed => RecordSuggestionState::Current,
            Some(_) => RecordSuggestionState::TargetChanged,
        }
    }

    /// Apply only a still-current change and retain the decision in its file.
    pub fn accept_record_suggestion(&mut self, id: &str) -> Result<()> {
        let suggestion = self.open_record_suggestion(id)?;
        self.accept_reviewed(&suggestion)
    }

    pub fn accept_reviewed(&mut self, suggestion: &RecordSuggestion) -> Result<()> {
        let id = &suggestion.id;
        if self.open_record_suggestion(id)? != *suggestion || self.record_suggestion_state(suggestion) != RecordSuggestionState::Current {
            return Err(Error::Invalid("The suggestion or its target changed. Review it again.".into()));
        }
        if !matches!(suggestion.target, Target::DeleteTravel(_)) && !suggestion.planning() && self.record_suggestion_current_text(suggestion).as_ref() == Some(&suggestion.proposed) {
            return self.finish_decision(suggestion, Decision::Accepted);
        }
        if let Some(entry) = suggestion.entry_id() {
            self.check_entry_source(entry)?;
            let updated = self.merge_entry_suggestion(suggestion, entry)?;
            if self.entity(entry).is_some_and(|e| e.meta() != updated.meta() || e.prose() != updated.prose()) {
                self.write_entity(updated.meta().clone(), updated.prose(), true)?;
            }
            return self.finish_decision(suggestion, Decision::Accepted);
        }
        let missing = || Error::Invalid(format!("what suggestion {id} changes no longer exists; reject it instead"));
        match &suggestion.target {
            Target::Field { .. } | Target::FieldValue { .. } | Target::View(_) => {
                return self.accept_planning(std::slice::from_ref(suggestion));
            }
            Target::DeleteTravel(item) => self.accept_travel_deletion(item, suggestion)?,
            Target::Entity(_) => return Err(Error::Invalid("Invalid entry suggestion.".into())),
            Target::EntityType(target) => {
                self.entity_type(target).ok_or_else(missing)?;
                let ty: EntityType = toml::from_str(&suggestion.proposed)
                    .map_err(|e| Error::Invalid(format!("suggestion {id} isn't a valid entity type: {e}")))?;
                self.save_entity_type(target, ty)?;
            }
            Target::Event(target) => self.apply_story_suggestion::<crate::story::Event>(suggestion, target)?,
            Target::Fact(target) => self.apply_story_suggestion::<crate::story::Fact>(suggestion, target)?,
            Target::Thread(target) => self.apply_story_suggestion::<crate::story::Thread>(suggestion, target)?,
        }
        self.finish_decision(suggestion, Decision::Accepted)
    }

    /// Accept a suggestion for an event, fact or thread: the id can't change
    /// and the record keeps its provenance.
    fn apply_story_suggestion<R: crate::agent::story::AgentRecord>(&mut self, suggestion: &RecordSuggestion, target: &Slug) -> Result<()> {
        let id = &suggestion.id;
        let kind = R::KIND.key();
        let current = self.record::<R>(target).ok_or_else(|| {
            Error::Invalid(format!("the {kind} suggestion {id} changes no longer exists; reject it instead"))
        })?;
        let provenance = current.provenance();
        let mut record: R = crate::story::records::from_toml(&suggestion.proposed)
            .map_err(|e| Error::Invalid(format!("suggestion {id} isn't a valid {kind}: {e}")))?;
        if record.id() != target {
            return Err(Error::Invalid(format!("suggestion {id} changes the id of {target}; only the writer can do that")));
        }
        record.set_provenance(provenance);
        self.validate_story_suggestion(&record)?;
        self.check_record_on_disk::<R>(target)?;
        self.overwrite_record(record)
    }

    pub fn reject_record_suggestion(&mut self, id: &str) -> Result<()> {
        self.reject_reviewed(&self.open_record_suggestion(id)?)
    }

    pub fn reject_reviewed(&mut self, suggestion: &RecordSuggestion) -> Result<()> {
        if self.open_record_suggestion(&suggestion.id)? != *suggestion {
            return Err(Error::Invalid("The suggestion changed. Review it again.".into()));
        }
        self.finish_decision(suggestion, Decision::Rejected)
    }

    pub(crate) fn finish_decision(&mut self, before: &RecordSuggestion, status: Decision) -> Result<()> {
        let mut updated = before.clone();
        updated.status = status;
        updated.decided_at = Some(crate::annotation::now_rfc3339());
        self.replace_suggestion(before, &updated).map_err(|e| {
            if status == Decision::Accepted {
                Error::Invalid(format!("The target was saved. The decision is pending. {e}"))
            } else { e }
        })
    }

    pub(crate) fn replace_suggestion(&mut self, before: &RecordSuggestion, updated: &RecordSuggestion) -> Result<()> {
        let path = crate::fsutil::checked_path(self.root(), &format!("suggestions/{}.toml", before.id))?;
        let text = crate::fsutil::read_to_string(&path)?;
        if toml::from_str::<RecordSuggestion>(&text).ok().as_ref() != Some(before) || updated.id != before.id {
            return Err(Error::ChangedOnDisk(path));
        }
        crate::fsutil::write_checked(&path, Some(&text), &updated.to_toml()?)
    }
}

fn read_record_suggestion(path: &Path) -> Result<RecordSuggestion> {
    let text = fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
    toml::from_str(&text).map_err(|e| Error::parse(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::Provenance;

    fn project() -> (tempfile::TempDir, Project, Slug) {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let id = project.create_entity(&Slug::new("character").unwrap(), "Mara Voss").unwrap();
        (dir, project, id)
    }

    fn propose(project: &Project, target: &Slug, proposed: &str) -> RecordSuggestion {
        let path = project.entity_path(target).unwrap();
        let base = fs::read_to_string(&path).unwrap();
        let suggestion = RecordSuggestion {
            status: Default::default(),
            decided_at: None,
            issue: None,
            id: "p-1a2b".into(),
            author: "agent:claude".into(),
            created: "2026-12-14T10:00:00Z".into(),
            task: None,
            note: "Grey eyes in scene 12.".into(),
            target: Target::Entity(target.clone()),
            path: path.strip_prefix(project.root()).unwrap().to_string_lossy().into_owned(),
            base,
            proposed: proposed.into(),
            extra: toml::Table::new(),
        };
        let file = project.root().join(RecordSuggestion::file_path(&suggestion.id));
        fs::write(file, suggestion.to_toml().unwrap()).unwrap();
        suggestion
    }

    #[test]
    fn reads_accepts_and_rejects() {
        let (_dir, mut project, id) = project();
        let proposed = "---\nid: mara-voss\ntype: character\nname: Mara Voss\nprovenance: agent\n---\n\nGrey eyes.\n";
        let written = propose(&project, &id, proposed);
        let (all, problems) = project.open_record_suggestions();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(all, std::slice::from_ref(&written));
        assert_eq!(project.record_suggestion_state(&written), RecordSuggestionState::Current);

        project.accept_record_suggestion(&written.id).unwrap();
        let entity = project.entity(&id).unwrap();
        assert_eq!(entity.prose().trim(), "Grey eyes.");
        assert_eq!(entity.meta().provenance, Provenance::Human, "the record keeps its provenance");
        assert!(project.open_record_suggestions().0.is_empty());

        let again = propose(&project, &id, proposed);
        project.reject_record_suggestion(&again.id).unwrap();
        assert!(project.open_record_suggestions().0.is_empty());
    }

    #[test]
    fn notices_changed_and_missing_targets() {
        let (_dir, mut project, id) = project();
        let suggestion = propose(&project, &id, "---\nid: mara-voss\ntype: character\nname: Mara\n---\nNew text.");
        let meta = project.entity(&id).unwrap().meta().clone();
        project.save_entity(meta, "Edited since.").unwrap();
        assert_eq!(project.record_suggestion_state(&suggestion), RecordSuggestionState::TargetChanged);
        project.delete_entity(&id).unwrap();
        assert_eq!(project.record_suggestion_state(&suggestion), RecordSuggestionState::TargetMissing);
        assert!(project.accept_record_suggestion(&suggestion.id).is_err());
    }

    #[test]
    fn refuses_to_change_the_id() {
        let (_dir, mut project, id) = project();
        let suggestion = propose(&project, &id, "---\nid: someone-else\ntype: character\nname: Mara\n---\n");
        assert!(project.accept_record_suggestion(&suggestion.id).is_err());
        assert_eq!(project.open_record_suggestions().0.len(), 1, "a refused suggestion stays");
    }
}
