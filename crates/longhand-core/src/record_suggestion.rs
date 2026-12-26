//! Proposals: an agent's change to a record it may not overwrite
//! (`docs/design/agents/proposals.md`).
//!
//! A proposal is a file, `suggestions/<id>.toml`, holding the whole file as
//! it was (`base`) and as the agent wants it (`proposed`). Proposals aren't
//! cached in [`Project`]: [`Project::proposals`] reads the folder.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entity::{EntityFile, EntityMeta, EntityType};
use crate::{Error, Problem, Project, Result, Slug};

pub const SUGGESTIONS_DIR: &str = "suggestions";

/// The record a proposal changes.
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordSuggestion {
    /// `p-` and short random hex; also the file stem.
    pub id: String,
    /// `agent:<name>`.
    pub author: String,
    /// RFC 3339, UTC.
    pub created: String,
    /// The title of the task it was made in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The agent's reason for the change.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub target: Target,
    /// The target's file, relative to the project root, `/`-separated.
    pub path: String,
    /// The target file's text when the proposal was made.
    pub base: String,
    /// The whole file as the agent wants it.
    pub proposed: String,
    /// Keys this version doesn't know, kept so they survive a rewrite.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// How a proposal relates to its target as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordSuggestionState {
    /// The target still matches `base`.
    Current,
    /// The target changed since the proposal was made; diff against the
    /// current file, and ask before accepting.
    TargetChanged,
    /// The target no longer exists; the proposal can only be rejected.
    TargetMissing,
}

impl RecordSuggestion {
    pub fn planning(&self) -> bool {
        matches!(self.target, Target::Field { .. } | Target::FieldValue { .. } | Target::View(_))
    }

    /// The proposal as its file's text.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::serialize("proposal", e))
    }

    /// The file a proposal lives in, relative to the project root.
    pub fn file_path(id: &str) -> PathBuf {
        Path::new(SUGGESTIONS_DIR).join(format!("{id}.toml"))
    }
}

impl Project {
    /// Every proposal in `suggestions/`, oldest first, and problems with
    /// files that don't parse (those are left alone).
    pub fn proposals(&self) -> (Vec<RecordSuggestion>, Vec<Problem>) {
        let dir = self.root().join(SUGGESTIONS_DIR);
        let mut problems = Vec::new();
        let Ok(entries) = fs::read_dir(&dir) else { return (Vec::new(), problems) };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
            if !path.is_file() || path.extension().is_none_or(|e| e != "toml") || stem.starts_with('.') {
                continue;
            }
            match read_proposal(&path) {
                Ok(p) if p.id == stem => out.push(p),
                Ok(p) => problems.push(Problem {
                    path,
                    message: format!("the proposal's id is {:?}, but its file is named {stem}.toml", p.id),
                }),
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
        out.sort_by(|a, b| (&a.created, &a.id).cmp(&(&b.created, &b.id)));
        (out, problems)
    }

    /// One proposal, by id.
    pub fn proposal(&self, id: &str) -> Result<RecordSuggestion> {
        Slug::new(id)?;
        let path = self.root().join(RecordSuggestion::file_path(id));
        if !path.is_file() {
            return Err(Error::Invalid(format!("no proposal {id}")));
        }
        let proposal = read_proposal(&crate::fsutil::checked_path(self.root(), &format!("suggestions/{id}.toml"))?)?;
        if proposal.id != id { return Err(Error::Invalid("The proposal id does not match its file.".into())); }
        Ok(proposal)
    }

    /// The target's file now, relative to the project root, if the target
    /// exists. (Not `proposal.path`: a type's folder may have moved since.)
    pub fn proposal_target_path(&self, proposal: &RecordSuggestion) -> Option<PathBuf> {
        let abs = match &proposal.target {
            Target::Field { .. } => self.root().join("longhand.toml"),
            Target::FieldValue { target, item, .. } => if target == "scene" { self.scene_path(item) }
                else { self.root().join(crate::structure::STRUCTURE_FILE) },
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

    /// The text of the proposal's target file now, if it exists.
    pub fn proposal_current_text(&self, proposal: &RecordSuggestion) -> Option<String> {
        if proposal.planning() { return self.planning_base(&proposal.target).ok(); }
        let path = self.root().join(self.proposal_target_path(proposal)?);
        fs::read_to_string(path).ok()
    }

    pub fn proposal_state(&self, proposal: &RecordSuggestion) -> RecordSuggestionState {
        match self.proposal_current_text(proposal) {
            None => RecordSuggestionState::TargetMissing,
            Some(text) if text == proposal.base => {
                if proposal.planning() && self.check_evidence(proposal).is_err() { RecordSuggestionState::TargetChanged }
                else { RecordSuggestionState::Current }
            }
            Some(_) => RecordSuggestionState::TargetChanged,
        }
    }

    /// Write the proposed text over the target, through the same checks as
    /// a save from the app (an entity keeps its id, type and provenance),
    /// and delete the proposal file. Accepts a changed target too: the
    /// caller asks the writer first ([`RecordSuggestionState::TargetChanged`]).
    pub fn accept_proposal(&mut self, id: &str) -> Result<()> {
        let proposal = self.proposal(id)?;
        let missing = || Error::Invalid(format!("what proposal {id} changes no longer exists; reject it instead"));
        match &proposal.target {
            Target::Field { .. } | Target::FieldValue { .. } | Target::View(_) => {
                return self.accept_planning(&[proposal]);
            }
            Target::Entity(target) => {
                let current = self.entity(target).ok_or_else(missing)?;
                let (kind, provenance) = (current.meta().kind.clone(), current.meta().provenance);
                let path = self.entity_path(target).ok_or_else(missing)?;
                let fallback = || EntityMeta::new(target.clone(), kind.clone(), target.to_string());
                let doc = EntityFile::parse(&path, &proposal.proposed, fallback)?;
                let mut meta = doc.meta().clone();
                if &meta.id != target || meta.kind != kind {
                    return Err(Error::Invalid(format!(
                        "proposal {id} changes the id or type of {target}; only the writer can do that"
                    )));
                }
                meta.provenance = provenance;
                self.overwrite_entity(meta, doc.prose())?;
            }
            Target::EntityType(target) => {
                self.entity_type(target).ok_or_else(missing)?;
                let ty: EntityType = toml::from_str(&proposal.proposed)
                    .map_err(|e| Error::Invalid(format!("proposal {id} isn't a valid entity type: {e}")))?;
                self.save_entity_type(target, ty)?;
            }
            Target::Event(target) => {
                if proposal.proposed.trim_start().starts_with("---") {
                    let current = self.entity(target).ok_or_else(missing)?;
                    let (kind, provenance) = (current.meta().kind.clone(), current.meta().provenance);
                    let path = self.entity_path(target).ok_or_else(missing)?;
                    let fallback = || EntityMeta::new(target.clone(), kind.clone(), target.to_string());
                    let doc = EntityFile::parse(&path, &proposal.proposed, fallback)?;
                    let mut meta = doc.meta().clone();
                    if &meta.id != target || meta.kind != kind {
                        return Err(Error::Invalid(format!(
                            "proposal {id} changes the id or type of {target}; only the writer can do that"
                        )));
                    }
                    meta.provenance = provenance;
                    self.overwrite_entity(meta, doc.prose())?;
                } else {
                    self.accept_record_proposal::<crate::story::Event>(&proposal, target)?;
                }
            }
            Target::Fact(target) => self.accept_record_proposal::<crate::story::Fact>(&proposal, target)?,
            Target::Thread(target) => self.accept_record_proposal::<crate::story::Thread>(&proposal, target)?,
        }
        self.reject_proposal(id)
    }

    /// Accept a proposal for an event, fact or thread: the id can't change
    /// and the record keeps its provenance.
    fn accept_record_proposal<R: crate::project::Stored>(&mut self, proposal: &RecordSuggestion, target: &Slug) -> Result<()> {
        let id = &proposal.id;
        let kind = R::KIND.key();
        let current = self.record::<R>(target).ok_or_else(|| {
            Error::Invalid(format!("the {kind} proposal {id} changes no longer exists; reject it instead"))
        })?;
        let provenance = current.provenance();
        let mut record: R = crate::story::records::from_toml(&proposal.proposed)
            .map_err(|e| Error::Invalid(format!("proposal {id} isn't a valid {kind}: {e}")))?;
        if record.id() != target {
            return Err(Error::Invalid(format!("proposal {id} changes the id of {target}; only the writer can do that")));
        }
        record.set_provenance(provenance);
        self.overwrite_record(record)
    }

    /// Delete the proposal file.
    pub fn reject_proposal(&mut self, id: &str) -> Result<()> {
        self.proposal(id)?;
        let path = self.root().join(RecordSuggestion::file_path(id));
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))
    }
}

fn read_proposal(path: &Path) -> Result<RecordSuggestion> {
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
        let proposal = RecordSuggestion {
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
        let file = project.root().join(RecordSuggestion::file_path(&proposal.id));
        fs::write(file, proposal.to_toml().unwrap()).unwrap();
        proposal
    }

    #[test]
    fn reads_accepts_and_rejects() {
        let (_dir, mut project, id) = project();
        let proposed = "---\nid: mara-voss\ntype: character\nname: Mara Voss\nprovenance: agent\n---\n\nGrey eyes.\n";
        let written = propose(&project, &id, proposed);
        let (all, problems) = project.proposals();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(all, std::slice::from_ref(&written));
        assert_eq!(project.proposal_state(&written), RecordSuggestionState::Current);

        project.accept_proposal(&written.id).unwrap();
        let entity = project.entity(&id).unwrap();
        assert_eq!(entity.prose().trim(), "Grey eyes.");
        assert_eq!(entity.meta().provenance, Provenance::Human, "the record keeps its provenance");
        assert!(project.proposals().0.is_empty());

        let again = propose(&project, &id, proposed);
        project.reject_proposal(&again.id).unwrap();
        assert!(project.proposals().0.is_empty());
    }

    #[test]
    fn notices_changed_and_missing_targets() {
        let (_dir, mut project, id) = project();
        let proposal = propose(&project, &id, "---\nid: mara-voss\ntype: character\nname: Mara\n---\n");
        let meta = project.entity(&id).unwrap().meta().clone();
        project.save_entity(meta, "Edited since.").unwrap();
        assert_eq!(project.proposal_state(&proposal), RecordSuggestionState::TargetChanged);
        project.delete_entity(&id).unwrap();
        assert_eq!(project.proposal_state(&proposal), RecordSuggestionState::TargetMissing);
        assert!(project.accept_proposal(&proposal.id).is_err());
    }

    #[test]
    fn refuses_to_change_the_id() {
        let (_dir, mut project, id) = project();
        let proposal = propose(&project, &id, "---\nid: someone-else\ntype: character\nname: Mara\n---\n");
        assert!(project.accept_proposal(&proposal.id).is_err());
        assert_eq!(project.proposals().0.len(), 1, "a refused proposal stays");
    }
}
