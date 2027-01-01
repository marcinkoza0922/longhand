//! Consolidating a folder and combining document metadata.

use super::{no_document, split_merge::{is_relative_to, merged_meta}};
use crate::scene::{DocumentMeta, DocumentStatus};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Direct documents' document IDs in reading order. A nested folder rules out
    /// the entire operation, including when the binder is filtered.
    pub fn flat_documents(&self, folder: &Slug) -> Option<Vec<Slug>> {
        let order = &self.structure;
        let section = order.section(folder)?;
        if section.is_file(self.levels()) || section.is_manuscript(self.levels()) {
            return None;
        }
        let mut ids = section.scenes.clone();
        for index in order.direct_children(Some(folder)) {
            let child = order.sections.get(index)?;
            if !child.is_file(self.levels()) || child.scenes.is_empty()
                || !order.direct_children(Some(&child.id)).is_empty() {
                return None;
            }
            ids.extend(child.scenes.iter().cloned());
        }
        (!ids.is_empty() && ids.iter().all(|id| self.document(id).is_some())).then_some(ids)
    }

    /// Compare each nonblank value with the first one set anywhere in the
    /// selection. A blank between two different values can't hide a conflict.
    pub fn combined_meta(&self, ids: &[Slug]) -> Result<DocumentMeta> {
        let mut scenes = ids.iter().map(|id| self.document(id).map(|s| s.meta()).ok_or_else(|| no_document(id)));
        let first = scenes.next().ok_or_else(|| Error::Invalid("Choose documents to combine.".into()))??;
        let mut result = first.clone();
        let mut owners = [first; 3];
        for scene in scenes {
            let scene = scene?;
            if self.document_manuscript(&first.id) != self.document_manuscript(&scene.id) {
                return Err(Error::Invalid("Choose documents in the same manuscript.".into()));
            }
            for (owner, (field, set, differs)) in owners.iter_mut().zip([
                ("POV", result.pov.is_some(), result.pov != scene.pov && scene.pov.is_some()),
                ("location", result.location.is_some(), result.location != scene.location && scene.location.is_some()),
                ("timeline placement", result.time.is_some(), result.time != scene.time && scene.time.is_some()),
            ]) {
                if set && differs {
                    return Err(Error::Invalid(format!(
                        "“{}” and “{}” have different {field} values. Choose one before combining.",
                        owner.title, scene.title
                    )));
                }
                if !set {
                    *owner = scene;
                }
            }
            result = merged_meta(&result, scene);
        }
        if ids.len() > 1 && result.time.as_ref().is_some_and(|time| ids.iter().any(|id| is_relative_to(time, id))) {
            return Err(Error::Invalid("The timeline placement refers to a document being combined. Choose another placement first.".into()));
        }
        Ok(result)
    }

    /// Check all sources before writing. The target keeps its document ID,
    /// even when prepending. Consolidation reuses the folder's section ID
    /// and the first document's file ID (docs/spec/project.md#project-016).
    pub fn combine_documents(&mut self, ids: &[Slug], folder: Option<&Slug>, prepend: bool, status: DocumentStatus) -> Result<Slug> {
        self.combined_meta(ids)?;
        let (first, rest) = ids.split_first().ok_or_else(|| Error::Invalid("Choose documents to combine.".into()))?;
        if prepend && rest.len() != 1 {
            return Err(Error::Invalid("Choose two documents to prepend.".into()));
        }
        if let Some(folder) = folder && self.flat_documents(folder).as_deref() != Some(ids) {
            return Err(Error::Invalid("The folder changed. Try again.".into()));
        }
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root.join(crate::structure::STRUCTURE_FILE)));
        }
        for id in ids {
            self.check_document_files(id)?;
        }
        for other in rest {
            self.merge_into(first, other, false, prepend, Some(status))?;
        }
        if let Some(folder) = folder {
            let title = self.structure.section(folder).ok_or_else(|| Error::Invalid("Folder missing.".into()))?.title.clone();
            if self.document(first).is_some_and(|scene| scene.meta().title != title) {
                self.rename_document(first, &title)?;
            }
            let mut order = self.structure.clone();
            order.unplace_with_levels(first, self.levels());
            let section = order.section_mut(folder).ok_or_else(|| Error::Invalid("Folder missing.".into()))?;
            section.level = Slug::new("document").expect("valid level");
            section.role = None;
            section.scenes = vec![first.clone()];
            self.apply_move(&self.structure.clone(), order)?;
        }
        Ok(first.clone())
    }
}
