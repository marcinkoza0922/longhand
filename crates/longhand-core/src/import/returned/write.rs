//! The sole writing step. Validate the entire selection first, then use
//! the existing per-document annotation writer. Never write manuscript text.

use std::collections::BTreeMap;

use crate::annotation::{Kind, DocumentAnnotations};
use crate::{Error, Project, Result, Slug};

use super::{Anchor, Annotation, Comparison, Item, Place, imported, submission};

impl Comparison {
    /// Each key is an item index, its value the place explicitly chosen
    /// for it. A retry skips existing identities, even on closed threads.
    pub fn bring_into_review(&self, project: &mut Project, choices: &BTreeMap<usize, usize>) -> Result<usize> {
        let stale = || Error::Invalid("The draft or selection changed. Compare the returned file again.".into());
        if submission::baseline(project.root(), &self.draft)? != self.record {
            return Err(stale());
        }
        let mut known = imported(project);
        let mut batch: BTreeMap<Slug, DocumentAnnotations> = BTreeMap::new();
        let mut count = 0;
        for (&index, &choice) in choices {
            let item = self.items.get(index).ok_or_else(stale)?;
            if known.contains(&item.key) {
                continue;
            }
            let place = item.places.get(choice).ok_or_else(stale)?;
            let id = &place.scene;
            let scene = self.scenes.get(id).ok_or_else(stale)?;
            let book = self.draft.submission.as_ref().and_then(|s| s.manuscript.as_ref());
            if project.document_manuscript(id).map(|s| &s.id) != book
                || project.structure.section_of(id).is_none()
                || project.document(id).is_none_or(|s| s.prose() != scene.prose)
                || scene.prose.get(place.range.clone()).is_none()
            {
                return Err(stale());
            }
            if !batch.contains_key(id) {
                project.check_review_target(id)?;
            }
            let set = batch.entry(id.clone()).or_insert_with(|| project.annotations(id));
            let note = self.annotation(item, place, &scene.prose);
            set.add(note, Some(place.range.clone()), &scene.prose);
            known.insert(item.key.clone());
            count += 1;
        }
        for (id, notes) in batch {
            project.set_annotations(&id, notes)?;
        }
        Ok(count)
    }

    fn annotation(&self, item: &Item, place: &Place, text: &str) -> Annotation {
        let kind = if item.comment.is_some() { Kind::Comment } else { Kind::Suggestion };
        let mut note = Annotation::new(kind, format!("reader:{}", item.author));
        if !item.date.is_empty() {
            note.created.clone_from(&item.date);
        }
        note.body =
            item.comment.clone().unwrap_or_else(|| format!("{} · {}\n{}", self.draft.name, item.detail, place.context));
        note.replacement.clone_from(&place.replacement);
        note.extra.insert(
            "returned".into(),
            serde_json::json!({
                "submission": self.draft.id,
                "file_blake3": self.fingerprint,
                "item": item.key,
                "anchor": Anchor::new(text, place.range.clone()),
            }),
        );
        note
    }
}
