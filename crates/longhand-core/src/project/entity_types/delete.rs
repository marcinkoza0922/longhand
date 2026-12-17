//! Deleting a Codex type (and any subtypes under it), with impact analysis
//! and choices for existing entries.

use std::collections::HashSet;
use std::fs;

use super::retarget_fields;
use crate::entity::{self, FieldKind};
use crate::fsutil::write_atomic;
use crate::note::NotePath;
use crate::project::{no_type, remove_file_if_exists, write_toml};
use crate::{Error, Project, Result, Slug};

/// What becomes of a Codex type's entries when the type is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteTypeEntries {
    /// Refuse if the type (or its subtypes) still has entries.
    Forbid,
    /// Reassign every entry of this type (and its subtypes) to `target`,
    /// moving its sheet into `target`'s folder and preserving all its field
    /// values.
    Reassign(Slug),
    /// Move every entry of this type (and its subtypes) to Notes, preserving
    /// its fields and prose.
    MoveToNotes,
    /// Delete every entry of this type (and its subtypes) along with the type.
    Delete,
}

/// Summary of what deleting a Codex type affects, for confirmation dialogs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeDeletionImpact {
    pub entries: usize,
    pub subtypes: Vec<String>,
    pub references: usize,
    pub links: usize,
    pub template_notes: usize,
    pub ref_fields: usize,
}

/// What [`Project::delete_entity_type_with`] did to the type's entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeleteTypeOutcome {
    pub reassigned: Vec<Slug>,
    pub moved_to_notes: Vec<(Slug, NotePath)>,
    pub deleted: Vec<Slug>,
}

impl Project {
    /// Count entries, subtypes, references, templated notes and reference
    /// fields affected by deleting Codex type `id`.
    pub fn type_deletion_impact(&self, id: &Slug) -> Option<TypeDeletionImpact> {
        self.entity_type(id)?;
        let descendants = self.entity_type_descendants(id);
        let mut subtree: HashSet<Slug> = descendants.iter().cloned().collect();
        subtree.insert(id.clone());

        let mut impact = TypeDeletionImpact {
            subtypes: descendants
                .iter()
                .filter_map(|sub| self.entity_type(sub).map(|ty| ty.name.clone()))
                .collect(),
            ..Default::default()
        };
        for (eid, entity) in &self.entities {
            if subtree.contains(&entity.meta().kind) {
                impact.entries += 1;
                let uses = self.entity_uses(eid);
                impact.references += uses.references;
                impact.links += uses.links;
            }
        }
        impact.template_notes = subtree.iter().map(|tid| self.notes_of_template(tid).len()).sum();
        impact.ref_fields = self
            .entity_types
            .iter()
            .filter(|(other, _)| !subtree.contains(other))
            .flat_map(|(_, ty)| &ty.fields)
            .filter(|f| f.kind == FieldKind::Ref && f.to.as_ref().is_some_and(|to| subtree.contains(to)))
            .count()
            + self
                .manifest
                .manuscript
                .fields
                .iter()
                .filter(|f| f.kind == FieldKind::Ref && f.to.as_ref().is_some_and(|to| subtree.contains(to)))
                .count();
        Some(impact)
    }

    /// Delete an entity type (and any empty subtypes). Refused while it or any
    /// subtype has entities.
    pub fn delete_entity_type(&mut self, id: &Slug) -> Result<()> {
        self.delete_entity_type_with(id, DeleteTypeEntries::Forbid).map(|_| ())
    }

    /// Delete an entity type (and all descendant subtypes), handling any
    /// existing entries according to `entries`.
    pub fn delete_entity_type_with(
        &mut self,
        id: &Slug,
        entries: DeleteTypeEntries,
    ) -> Result<DeleteTypeOutcome> {
        let old_ty = self.entity_type(id).ok_or_else(|| no_type(id))?.clone();
        let descendants = self.entity_type_descendants(id);
        // Remove deepest subtypes first, ending with `id`.
        let mut removal_order: Vec<Slug> = descendants.into_iter().rev().collect();
        removal_order.push(id.clone());
        let subtree: HashSet<Slug> = removal_order.iter().cloned().collect();

        let mut sheet_ids: Vec<Slug> = self
            .entities
            .iter()
            .filter(|(_, e)| subtree.contains(&e.meta().kind))
            .map(|(s, _)| s.clone())
            .collect();
        sheet_ids.sort();
        let mut outcome = DeleteTypeOutcome::default();
        match entries {
            DeleteTypeEntries::Forbid => {
                let subtypes = self.entity_type_children(Some(id)).len();
                if subtypes > 0 {
                    return Err(Error::Invalid(format!(
                        "the type {} still has {subtypes} {}; delete or move them first",
                        old_ty.name,
                        if subtypes == 1 { "subtype" } else { "subtypes" }
                    )));
                }
                if !sheet_ids.is_empty() {
                    let count = sheet_ids.len();
                    return Err(Error::Invalid(format!(
                        "the type {} still has {count} {}; delete or move them first",
                        old_ty.name,
                        if count == 1 { "entry" } else { "entries" }
                    )));
                }
            }
            DeleteTypeEntries::Reassign(target) => {
                if subtree.contains(&target) {
                    return Err(Error::Invalid("choose a different type to reassign entries to".into()));
                }
                let target_ty = self.entity_type(&target).ok_or_else(|| no_type(&target))?.clone();
                for sheet in &sheet_ids {
                    self.check_entity_unchanged_on_disk(sheet)?;
                }
                let notes: Vec<NotePath> =
                    removal_order.iter().flat_map(|tid| self.notes_of_template(tid)).collect();
                self.check_notes_on_disk(&notes)?;
                let mut fields = self.manifest.manuscript.fields.clone();
                for field in &mut fields {
                    if field.kind == FieldKind::Ref && field.to.as_ref().is_some_and(|to| subtree.contains(to)) {
                        field.to = Some(target.clone());
                    }
                }
                if fields != self.manifest.manuscript.fields
                    && self.read_current_manifest()?.1.manuscript != self.manifest.manuscript
                {
                    return Err(Error::ChangedOnDisk(self.root.join(crate::manifest::MANIFEST_FILE)));
                }
                let mut view_changes = Vec::new();
                for tid in &removal_order {
                    view_changes.extend(self.view_entry_type_changes(tid, &target)?);
                }
                let target_dir = self.root.join(entity::CODEX_DIR).join(target_ty.plural.as_str());
                fs::create_dir_all(&target_dir).map_err(|e| Error::io(&target_dir, e))?;
                for sheet in &sheet_ids {
                    let old_kind = self.entities.get(sheet).expect("listed above").meta().kind.clone();
                    let old_plural = self.entity_type(&old_kind).ok_or_else(|| no_type(&old_kind))?.plural.clone();
                    let old_path = self.sheet_path(&old_plural, sheet);
                    let new_path = self.sheet_path(&target_ty.plural, sheet);
                    let file = self.entities.get_mut(sheet).expect("listed above");
                    let mut meta = file.meta().clone();
                    meta.kind = target.clone();
                    file.set_meta(meta)?;
                    write_atomic(&new_path, file.to_text().as_bytes())?;
                    if old_path != new_path {
                        remove_file_if_exists(&old_path)?;
                    }
                    outcome.reassigned.push(sheet.clone());
                }
                let others: Vec<Slug> =
                    self.entity_types.iter().map(|(t, _)| t.clone()).filter(|t| !subtree.contains(t)).collect();
                for other_id in others {
                    let Ok((_, other)) = self.entity_type_slot(&other_id) else { continue };
                    let mut changed = false;
                    for tid in &removal_order {
                        if retarget_fields(other, tid, &target) {
                            changed = true;
                        }
                    }
                    if changed {
                        let other = other.clone();
                        write_toml(&self.entity_type_path(&other_id), &other, "entity type")?;
                    }
                }
                self.set_fields(fields)?;
                self.write_view_changes(&view_changes)?;
                notes.iter().try_for_each(|note| self.set_note_template(note, Some(&target)))?;
            }
            DeleteTypeEntries::MoveToNotes => {
                for sheet in &sheet_ids {
                    self.check_entity_unchanged_on_disk(sheet)?;
                }
                for sheet in sheet_ids {
                    let path = self.entity_to_note(&sheet, None)?;
                    outcome.moved_to_notes.push((sheet, path));
                }
            }
            DeleteTypeEntries::Delete => {
                for sheet in &sheet_ids {
                    self.check_entity_unchanged_on_disk(sheet)?;
                }
                for sheet in sheet_ids {
                    self.delete_entity(&sheet)?;
                    outcome.deleted.push(sheet);
                }
            }
        }
        for tid in &removal_order {
            let plural = self.entity_type(tid).map(|t| t.plural.clone());
            remove_file_if_exists(&self.entity_type_path(tid))?;
            if let Some(ix) = self.entity_types.iter().position(|(t, _)| t == tid) {
                self.entity_types.remove(ix);
            }
            if let Some(plural) = plural {
                let dir = self.root.join(entity::CODEX_DIR).join(plural.as_str());
                if fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none()) {
                    fs::remove_dir(&dir).map_err(|e| Error::io(&dir, e))?;
                }
            }
        }
        self.rebuild_mentions();
        self.check_fields();
        Ok(outcome)
    }
}
