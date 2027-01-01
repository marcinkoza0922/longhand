//! Proofreading sidecars for plain and templated notes.
use super::*;
use crate::annotation::DocumentAnnotations;
use crate::fsutil::{read_optional, write_checked};

impl Project {
    pub(super) fn note_decision_path(path: &NotePath) -> String {
        format!("annotations/{}.jsonl", path.to_project())
    }

    pub fn note_decisions(&self, path: &NotePath) -> Result<DocumentAnnotations> {
        let mut notes = DocumentAnnotations::default();
        if let Some(raw) = read_optional(self.root(), &Self::note_decision_path(path))? {
            let (mut set, errors) = DocumentAnnotations::parse(&raw);
            if !errors.is_empty() || set.iter().next().is_some() {
                return Err(Error::Invalid(
                    "Invalid note proofreading decisions.".into(),
                ));
            }
            let note = self.note(path).ok_or_else(|| no_note(path))?;
            set.attach_ignored(|slot| match slot {
                crate::review::TextSlot::Notes => Some(note.prose().to_owned()),
                crate::review::TextSlot::Field(key) => note
                    .meta()?
                    .as_entity(path.name())
                    .field(key)?
                    .as_str()
                    .map(str::to_owned),
            });
            notes = set;
        }
        Ok(notes)
    }

    pub fn save_note_decisions(&self, path: &NotePath, notes: &DocumentAnnotations) -> Result<()> {
        self.check_note_on_disk(path)?;
        let relative = Self::note_decision_path(path);
        let file = self.root().join(&relative);
        let before = read_optional(self.root(), &relative)?;
        let mut text = String::new();
        notes.write_ignored(&mut text, None);
        if before.as_deref() == Some(&text) || before.is_none() && text.is_empty() {
            return Ok(());
        }
        if let Some(raw) = &before
            && !DocumentAnnotations::parse(raw).1.is_empty()
        {
            return Err(Error::ChangedOnDisk(file));
        }
        if text.is_empty() {
            return fs::remove_file(&file).map_err(|e| Error::io(&file, e));
        }
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        write_checked(&file, before.as_deref(), &text)
    }
}
