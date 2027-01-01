//! Moving a note to the Codex, where it becomes an entry, and an entry to
//! Notes. An entry's id, group and fields stay with the note, so that going
//! back restores everything that referred to it.

use super::no_note;
use crate::entity::{EntityFile, FieldKind};
use crate::filename::safe_name;
use crate::note::{Note, NoteMeta, NotePath};
use crate::project::entities::retarget_value;
use crate::project::{StoryTarget, no_entity, no_type};
use crate::related::{Kind as RelatedKind, Relations};
use crate::{Error, Project, Result, Slug};

/// What refers to an entity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EntityUses {
    /// Fields of documents, sheets and story records that name it.
    pub references: usize,
    /// Documents with a passage the writer linked to it.
    pub links: usize,
}

impl Project {
    pub fn entity_uses(&self, id: &Slug) -> EntityUses {
        let story = self.plan_retarget(&StoryTarget::Entity(id.clone()), id).refs.len();
        EntityUses { references: self.references_to(id).len() + story, links: self.documents_linking_to(id).len() }
    }

    /// Make a note an entity of type `kind`, called what its file is, and
    /// take the note away. It has the id it had in the Codex before, if
    /// that is free.
    pub fn note_to_codex(&mut self, path: &NotePath, kind: &Slug) -> Result<Slug> {
        let records = crate::items::records::Index::read(self.root())?;
        if crate::items::ItemPath::from_note(path).and_then(|item| records.find(&item))
            .and_then(|id| records.record(id)).is_some_and(|record| !record.attachments.is_empty()) {
            return Err(Error::Invalid("Remove the attachments from this page before moving it to the Codex. The files will stay in the project.".into()));
        }
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        let plural = self.entity_type(kind).ok_or_else(|| no_type(kind))?.plural.clone();
        self.check_note_on_disk(path)?;
        // A plain text file is prose, whatever it starts with.
        let note = match path.is_plain_text() {
            true => Note::with_meta(NoteMeta { template: kind.to_string(), ..NoteMeta::default() }, note.prose())?,
            false => note.with_template(kind)?,
        };
        let meta = note.meta().ok_or_else(|| no_note(path))?.clone();
        let before = meta.codex_id.as_deref().and_then(|id| Slug::new(id).ok());
        let related = Relations::read(self.root())?;
        let restored = before.clone();
        let base = before.or_else(|| Slug::from_title(path.name()));
        let base = base.unwrap_or_else(|| Slug::new("entity").expect("valid"));
        let id = Slug::unique(base, |id| self.entity_id_taken(id) || (Some(id) != restored.as_ref() && related.reserved(RelatedKind::Entry, id)));
        let entity = EntityFile::new(meta.into_entity(id.clone(), kind.clone(), path.name()), note.prose())?;
        crate::items::records::recovery::convert(self.root(), &self.note_file(path), &self.sheet_path(&plural, &id), &entity.to_text())?;
        self.entities.insert(id.clone(), entity);
        self.rebuild_mentions();
        self.notes.notes.remove(path);
        Ok(id)
    }

    /// Make an entity a note with its fields, in `folder`, and take its
    /// sheet away. References to it are left and point nowhere, as when it
    /// is deleted.
    pub fn entity_to_note(&mut self, id: &Slug, folder: Option<&NotePath>) -> Result<NotePath> {
        let sheet = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        let entity = self.entity(id).ok_or_else(|| no_entity(id))?;
        self.check_folder(folder)?;
        self.check_entity_unchanged_on_disk(id)?;
        let note = Note::with_meta(NoteMeta::from_entity(entity.meta())?, entity.prose())?;
        let path = self.free_note_path(folder, &safe_name(&entity.meta().name), ".md", None);
        // Nothing is lost on the way, whatever is in its fields.
        if Note::parse(&path, &note.to_text()).meta() != note.meta() {
            return Err(Error::Invalid(format!("the fields of {id} can't be kept in a note")));
        }
        self.check_reservation(&path)?;
        crate::items::records::recovery::convert(self.root(), &sheet, &self.note_file(&path), &note.to_text())?;
        self.notes.notes.insert(path.clone(), note);
        self.entities.remove(id);
        self.rebuild_mentions();
        Ok(path)
    }

    /// The notes with the fields of type `kind`.
    pub(in crate::project) fn notes_of_template(&self, kind: &Slug) -> Vec<NotePath> {
        let uses = |note: &Note| note.meta().is_some_and(|meta| meta.template == kind.as_str());
        self.pages().filter(|(_, note)| uses(note)).map(|(path, _)| path.clone()).collect()
    }

    /// The notes with a reference to an entity in their fields. They don't
    /// count as something that refers to it, but follow a change of its id.
    pub(in crate::project) fn notes_naming(&self, kind: FieldKind, id: &Slug) -> Vec<NotePath> {
        let names = |note: &Note| {
            let Some(meta) = note.meta() else { return false };
            let Some(ty) = meta.kind().and_then(|kind| self.resolved_entity_type(&kind)) else { return false };
            ty.fields.iter().filter(|f| f.kind == kind).any(|f| {
                meta.extra.get(&f.key).is_some_and(|value| crate::entity::changes::value_mentions_id(value, id))
                    || meta.changes.iter().any(|c| c.field == f.key && crate::entity::changes::value_mentions_id(&c.value, id))
            })
        };
        self.pages().filter(|(_, note)| names(note)).map(|(path, _)| path.clone()).collect()
    }

    pub(in crate::project) fn check_notes_on_disk(&self, paths: &[NotePath]) -> Result<()> {
        paths.iter().try_for_each(|path| self.check_note_on_disk(path))
    }

    /// Point the references in the fields of `paths` at `new`.
    pub(in crate::project) fn retarget_notes(
        &mut self,
        paths: &[NotePath],
        kind: FieldKind,
        old: &Slug,
        new: &Slug,
    ) -> Result<()> {
        for path in paths {
            let note = self.note(path).ok_or_else(|| no_note(path))?;
            let Some(mut meta) = note.meta().cloned() else { continue };
            let ty = meta.kind().and_then(|kind| self.resolved_entity_type(&kind));
            let refs = ty.as_ref().into_iter().flat_map(|ty| &ty.fields).filter(|f| f.kind == kind);
            for field in refs {
                if let Some(value) = meta.extra.get_mut(&field.key) {
                    *value = retarget_value(value.take(), old, new);
                }
            }
            crate::entity::changes::retarget_changes(&mut meta.changes, ty.as_ref(), None, None, None, Some((kind, old)), new);
            let note = note.edited(Some(&meta), note.prose())?;
            self.write_note(path, note)?;
        }
        Ok(())
    }
}
