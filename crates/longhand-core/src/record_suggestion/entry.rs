//! Derive a typed change set from the two sheets and apply it to the latest one.

use super::{Decision, RecordSuggestion, Target};
use crate::agent::FieldError;
use crate::entity::{ALIASES_KEY, EntityFile, EntityMeta, Provenance};
use crate::{Error, Project, Result, Slug};
use std::collections::BTreeSet;

impl RecordSuggestion {
    pub(crate) fn entry_id(&self) -> Option<&Slug> {
        match &self.target {
            Target::Entity(id) => Some(id),
            Target::Event(id) if self.proposed.trim_start().starts_with("---") => Some(id),
            Target::Event(_)
            | Target::DeleteTravel(_) | Target::EntityType(_)
            | Target::Fact(_)
            | Target::Thread(_)
            | Target::Field { .. }
            | Target::FieldValue { .. }
            | Target::View(_) => None,
        }
    }
}

fn changed_keys<'a>(base: &'a EntityMeta, proposed: &'a EntityMeta) -> BTreeSet<&'a str> {
    base.extra
        .keys()
        .chain(proposed.extra.keys())
        .map(String::as_str)
        .chain(std::iter::once(ALIASES_KEY))
        .filter(|key| base.field(key) != proposed.field(key))
        .collect()
}

// Check each changed field independently so unrelated edits survive and
// retrying a partially saved decision is safe (`docs/spec/review.md#review-020`).
fn apply_change<T: PartialEq + Clone>(current: &mut T, base: &T, proposed: &T) -> Result<()> {
    if proposed != base {
        if current != base && current != proposed {
            return Err(Error::Invalid("A proposed value has changed.".into()));
        }
        current.clone_from(proposed);
    }
    Ok(())
}

impl Project {
    pub(crate) fn entry_changes(&self, suggestion: &RecordSuggestion) -> Result<Vec<String>> {
        let id = suggestion.entry_id().ok_or_else(|| Error::Invalid("Choose an entry.".into()))?;
        let current = self.entity(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let path = self.entity_path(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let parse = |text: &str| EntityFile::parse(&path, text, || current.meta().clone());
        let base = parse(&suggestion.base)?;
        let proposed = parse(&suggestion.proposed)?;
        let mut keys = changed_keys(base.meta(), proposed.meta()).into_iter().map(str::to_owned).collect::<Vec<_>>();
        if base.meta().name != proposed.meta().name {
            keys.push("name".into());
        }
        Ok(keys)
    }

    pub fn suggest_entry(
        &mut self,
        draft: &EntityFile,
        author: &str,
        reason: &str,
        issue: Option<Slug>,
    ) -> Result<String> {
        self.save_entry_suggestion(draft, author, reason, issue, None)
    }

    pub(crate) fn save_entry_suggestion(
        &mut self,
        draft: &EntityFile,
        author: &str,
        reason: &str,
        issue: Option<Slug>,
        agent: Option<&crate::agent::Agent>,
    ) -> Result<String> {
        let id = &draft.meta().id;
        self.check_entry_source(id)?;
        self.check_issue_link(issue.as_ref())?;
        self.validate_entry_edit(draft)?;
        let current = self.entity(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        if author.trim().is_empty() || current.meta() == draft.meta() && current.prose() == draft.prose() {
            return Err(Error::Invalid("Enter an author and a change.".into()));
        }
        let path = self.entity_path(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let record = RecordSuggestion {
            id: self.new_record_suggestion_id(),
            author: author.trim().into(),
            created: crate::annotation::now_rfc3339(),
            task: agent.and_then(|a| a.task.clone()),
            note: reason.trim().into(),
            target: Target::Entity(id.clone()),
            path: path
                .strip_prefix(self.root())
                .map_err(|e| Error::Invalid(e.to_string()))?
                .to_string_lossy()
                .into_owned(),
            base: current.to_text(),
            proposed: draft.to_text(),
            extra: agent.map_or_else(toml::Table::new, |_| toml::Table::from_iter([("explicit_review".into(), true.into())])),
            status: Decision::Open,
            decided_at: None,
            issue,
        };
        self.ensure_review_format()?;
        crate::fsutil::write_checked(
            &self.root().join(RecordSuggestion::file_path(&record.id)),
            None,
            &record.to_toml()?,
        )?;
        Ok(record.id)
    }

    pub(crate) fn validate_entry_edit(&self, draft: &EntityFile) -> Result<()> {
        let meta = draft.meta();
        let current = self.entity(&meta.id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?.meta();
        if meta.kind != current.kind
            || meta.name.trim().is_empty()
            || meta.provenance != current.provenance
            || meta.source_hashes != current.source_hashes
        {
            return Err(Error::Invalid("Check the entry's name, type and metadata.".into()));
        }
        let ty = self.resolved_entity_type(&meta.kind).ok_or_else(|| Error::Invalid("Missing type.".into()))?;
        for key in changed_keys(current, meta) {
            self.field_kind(meta, key)?;
            let value = meta.field(key);
            let validated = self
                .check_field(&ty, meta, key, value.as_ref().unwrap_or(&serde_json::Value::Null))
                .map_err(|e| match e {
                    FieldError::Unknown => Error::Invalid(format!("Missing field {key}.")),
                    FieldError::Invalid(message) => Error::Invalid(message),
                })?;
            if validated != value {
                return Err(Error::Invalid(format!("Invalid value for {key}.")));
            }
        }
        if current.changes != meta.changes {
            self.check_entity_changes(&ty, meta, &meta.changes).map_err(|errors| Error::Invalid(errors.join("\n")))?;
        }
        Ok(())
    }

    pub(crate) fn merge_entry_suggestion(&self, suggestion: &RecordSuggestion, id: &Slug) -> Result<EntityFile> {
        let current = self.entity(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let path = self.entity_path(id).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let parse = |text: &str| EntityFile::parse(&path, text, || current.meta().clone());
        let base = parse(&suggestion.base)?;
        let proposed = parse(&suggestion.proposed)?;
        let (old, new) = (base.meta(), proposed.meta());
        let mut meta = current.meta().clone();
        if old.id != *id || new.id != *id || old.kind != meta.kind || new.kind != meta.kind {
            return Err(Error::Invalid("The entry ID or type changed.".into()));
        }
        apply_change(&mut meta.name, &old.name, &new.name)?;
        apply_change(&mut meta.changes, &old.changes, &new.changes)?;
        if suggestion.author.starts_with("agent:") && old.source_hashes != new.source_hashes {
            for (document, hash) in &new.source_hashes {
                if old.source_hashes.get(document) != Some(hash) {
                    self.check_review_target(document)?;
                    if self.document_hash(document).as_ref() != Some(hash) {
                        return Err(Error::Invalid("A supporting scene changed.".into()));
                    }
                    meta.source_hashes.insert(document.clone(), hash.clone());
                }
            }
        }
        for key in changed_keys(old, new) {
            self.field_kind(&meta, key)?;
            let mut value = meta.field(key);
            apply_change(&mut value, &old.field(key), &new.field(key))?;
            meta.set_field(key, value);
        }
        let mut prose = current.prose().to_owned();
        apply_change(&mut prose, &base.prose().to_owned(), &proposed.prose().to_owned())?;
        let mut draft = current.clone();
        if &meta != current.meta() {
            draft.set_meta(meta)?;
        }
        if prose != current.prose() {
            draft.set_prose(prose);
        }
        let mut checked = draft.clone();
        let mut values = checked.meta().clone();
        values.source_hashes.clone_from(&current.meta().source_hashes);
        checked.set_meta(values)?;
        self.validate_entry_edit(&checked)?;
        // An explicit request for review can start on an unreviewed entry.
        // Automatic record suggestions still require a protected target (docs/spec/review.md#review-020).
        if suggestion.author.starts_with("agent:")
            && current.meta().provenance == Provenance::Agent
            && suggestion.extra.get("explicit_review").and_then(toml::Value::as_bool) != Some(true)
        {
            return Err(Error::Invalid("The agent now owns this entry. Review it again.".into()));
        }
        Ok(draft)
    }
}
