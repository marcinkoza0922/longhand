//! Move entry feedback and retarget saved suggestions on an explicit ID change.

use crate::entity::EntityFile;
use crate::record_suggestion::{RecordSuggestion, Target};
use crate::{Error, Project, Result, Slug};

impl Project {
    pub(in crate::project) fn record_target_reserved(&self, id: &Slug, entry: bool) -> bool {
        self.record_suggestions().0.iter().any(|p| match &p.target {
            Target::Entity(target) | Target::Event(target) => entry && target == id,
            Target::Fact(target) | Target::Thread(target) => !entry && target == id,
            Target::DeleteTravel(_) | Target::EntityType(_) | Target::Field { .. } | Target::FieldValue { .. } | Target::View(_) => false,
        })
    }

    pub(in crate::project) fn retarget_story_suggestions<R: crate::project::Stored>(
        &self, old: &Slug, new: &Slug,
    ) -> Result<Vec<(RecordSuggestion, RecordSuggestion)>> {
        let target = |id: &Slug| match R::KIND {
            crate::story::RecordKind::Event => Target::Event(id.clone()),
            crate::story::RecordKind::Fact => Target::Fact(id.clone()),
            crate::story::RecordKind::Thread => Target::Thread(id.clone()),
        };
        let rename = |text: &str| -> Result<String> {
            let mut record = crate::project::story::parse_record::<R>(text, old).map_err(Error::Invalid)?;
            record.set_id(new.clone());
            crate::story::records::to_toml(&record)
        };
        self.record_suggestions().0.into_iter().filter(|p| p.target == target(old)).map(|original| {
            let mut updated = original.clone();
            updated.target = target(new);
            updated.base = rename(&original.base)?;
            updated.proposed = rename(&original.proposed)?;
            Ok((original, updated))
        }).collect()
    }

    pub(in crate::project) fn prepare_review_rename(
        &self,
        old: &Slug,
        new: &Slug,
    ) -> Result<Vec<(RecordSuggestion, RecordSuggestion)>> {
        self.checked_notes(&crate::review::Document::Entry(old.clone()))?;
        let current = self.entity(old).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let path = self.entity_path(old).ok_or_else(|| Error::Invalid("Missing entry.".into()))?;
        let rename = |text: &str| -> Result<String> {
            let mut doc = EntityFile::parse(&path, text, || current.meta().clone())?;
            let mut meta = doc.meta().clone();
            if &meta.id != old {
                return Err(Error::Invalid("The suggestion has a different ID.".into()));
            }
            meta.id = new.clone();
            doc.set_meta(meta)?;
            Ok(doc.to_text())
        };
        let mut changes = Vec::new();
        for original in self.record_suggestions().0.into_iter().filter(|p| p.entry_id() == Some(old)) {
            let mut updated = original.clone();
            updated.target = if matches!(original.target, Target::Event(_)) {
                Target::Event(new.clone())
            } else {
                Target::Entity(new.clone())
            };
            updated.base = rename(&original.base)?;
            updated.proposed = rename(&original.proposed)?;
            changes.push((original, updated));
        }
        Ok(changes)
    }

    pub(in crate::project) fn finish_review_rename(
        &mut self,
        old: &Slug,
        new: &Slug,
        changes: Vec<(RecordSuggestion, RecordSuggestion)>,
    ) -> Result<()> {
        if self.entry_feedback.contains_key(old) {
            let from = self.entry_feedback_path(old);
            let to = self.entry_feedback_path(new);
            std::fs::hard_link(&from, &to).map_err(|e| Error::io(&to, e))?;
            std::fs::remove_file(&from).map_err(|e| Error::io(&from, e))?;
            if let Some(file) = self.entry_feedback.remove(old) {
                self.entry_feedback.insert(new.clone(), file);
            }
        }
        self.write_renamed_suggestions(changes)
    }

    pub(in crate::project) fn write_renamed_suggestions(&mut self, changes: Vec<(RecordSuggestion, RecordSuggestion)>) -> Result<()> {
        for (original, mut updated) in changes {
            if let Some(path) = self.record_suggestion_target_path(&updated) {
                updated.path = path.to_string_lossy().into_owned();
            }
            self.replace_suggestion(&original, &updated)?;
        }
        Ok(())
    }
}
