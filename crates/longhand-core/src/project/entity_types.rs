//! Entity types: the Codex's `codex/types/*.toml` definitions, and
//! creating, checking, renaming and deleting them.

use std::fs;
use std::path::PathBuf;

use super::{no_type, remove_file_if_exists, write_toml};
use crate::entity::{self, EntityType, FieldDef, FieldKind};
use crate::fsutil::write_atomic;
use crate::note::NotePath;
use crate::{Error, Project, Result, Slug};

/// What becomes of a Codex type's entries when the type is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteTypeEntries {
    /// Refuse if the type still has entries.
    Forbid,
    /// Reassign every entry of this type to `target`, moving its sheet into
    /// `target`'s folder and preserving all its field values.
    Reassign(Slug),
    /// Move every entry of this type to Notes, preserving its fields and prose.
    MoveToNotes,
    /// Delete every entry of this type along with the type itself.
    Delete,
}

/// Summary of what deleting a Codex type affects, for confirmation dialogs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeDeletionImpact {
    pub entries: usize,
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
    /// Entity types, sorted by name.
    pub fn entity_types(&self) -> impl Iterator<Item = (&Slug, &EntityType)> {
        self.entity_types.iter().map(|(id, ty)| (id, ty))
    }

    pub fn entity_type(&self, id: &Slug) -> Option<&EntityType> {
        self.entity_types.iter().find(|(t, _)| t == id).map(|(_, ty)| ty)
    }

    /// `codex/types/<id>.toml`.
    pub fn entity_type_path(&self, id: &Slug) -> PathBuf {
        self.root.join(entity::TYPES_DIR).join(format!("{id}.toml"))
    }

    /// Create an entity type named `name` (plural folder derived from it),
    /// starting with an `aliases` list and a `summary` field.
    pub fn create_entity_type(&mut self, name: &str) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("a type needs a name".into()));
        }
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("type").expect("valid"));
        // The plural comes from the name, not the de-duplicated id, so a
        // second "Ship" gets `ships-2` rather than `ship-2s`.
        let plural = Slug::new(english_plural(base.as_str())).expect("plural of a slug is a slug");
        let id = Slug::unique(base, |s| self.entity_type(s).is_some() || self.entity_type_path(s).exists());
        let plural = Slug::unique(plural, |s| {
            entity::RESERVED_FOLDERS.contains(&s.as_str()) || self.entity_types.iter().any(|(_, ty)| &ty.plural == s)
        });
        let mut aliases = FieldDef::new("aliases", FieldKind::List);
        aliases.help = format!("Other names for this {}. Used for automatic links.", name.to_lowercase());
        let ty = EntityType {
            id: Some(id.clone()),
            name: name.to_owned(),
            plural: plural.clone(),
            icon: None,
            groups: Vec::new(),
            fields: vec![aliases, FieldDef::new("summary", FieldKind::Longtext)],
            extra: toml::Table::new(),
        };
        write_toml(&self.entity_type_path(&id), &ty, "entity type")?;
        let dir = self.root.join(entity::CODEX_DIR).join(plural.as_str());
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        self.entity_types.push((id.clone(), ty));
        self.sort_entity_types();
        Ok(id)
    }

    /// Replace an entity type's definition and write it. If `plural` changed,
    /// its sheets' folder is renamed.
    pub fn save_entity_type(&mut self, id: &Slug, mut ty: EntityType) -> Result<()> {
        let current = self.entity_type(id).ok_or_else(|| no_type(id))?;
        let path = self.entity_type_path(id);
        let mut saved: EntityType = super::read_toml(&path)?;
        saved.id.clone_from(&current.id);
        if &saved != current {
            return Err(Error::ChangedOnDisk(path));
        }
        let old_plural = current.plural.clone();
        ty.name = ty.name.trim().to_owned();
        self.validate_entity_type(id, &ty)?;
        ty.id = Some(id.clone());

        let codex = self.root.join(entity::CODEX_DIR);
        let (old_dir, new_dir) = (codex.join(old_plural.as_str()), codex.join(ty.plural.as_str()));
        let moved = old_plural != ty.plural && old_dir.exists();
        if moved {
            if new_dir.exists() {
                let empty = fs::read_dir(&new_dir).map_err(|e| Error::io(&new_dir, e))?.next().is_none();
                if !empty {
                    return Err(Error::Invalid(format!(
                        "can't rename the folder to codex/{}: it already exists and isn't empty",
                        ty.plural
                    )));
                }
                fs::remove_dir(&new_dir).map_err(|e| Error::io(&new_dir, e))?;
            }
            fs::rename(&old_dir, &new_dir).map_err(|e| Error::io(&old_dir, e))?;
        }
        if let Err(e) = write_toml(&self.entity_type_path(id), &ty, "entity type") {
            if moved {
                // Best effort to put the folder back; the write error is what the writer needs to see.
                fs::rename(&new_dir, &old_dir).ok();
            }
            return Err(e);
        }
        self.entity_type_slot(id)?.1 = ty;
        self.sort_entity_types();
        Ok(())
    }

    pub(crate) fn validate_entity_type(&self, id: &Slug, ty: &EntityType) -> Result<()> {
        let invalid = |message: String| Err(Error::Invalid(message));
        if ty.name.is_empty() {
            return invalid("a type needs a name".into());
        }
        if entity::RESERVED_FOLDERS.contains(&ty.plural.as_str()) {
            return invalid(format!("the folder name \"{}\" is reserved for the Codex's own files", ty.plural));
        }
        if let Some((other, other_ty)) = self.entity_types.iter().find(|(t, o)| t != id && o.plural == ty.plural) {
            return invalid(format!(
                "the folder name \"{}\" is already used by the type {} ({other})",
                ty.plural, other_ty.name
            ));
        }
        let mut groups = std::collections::HashSet::new();
        for group in &ty.groups {
            if group.name.trim().is_empty() {
                return invalid(format!("the group {} needs a name", group.id));
            }
            if !groups.insert(&group.id) {
                return invalid(format!("the group id \"{}\" is used more than once", group.id));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for (n, field) in ty.fields.iter().enumerate() {
            let key = field.key.as_str();
            if key.is_empty() {
                return invalid(format!("field {} has no key", n + 1));
            }
            if !crate::fields::valid_key(key) {
                return invalid(format!(
                    "the field key \"{key}\" may only use lowercase letters, digits and underscores"
                ));
            }
            if entity::RESERVED_KEYS.contains(&key) {
                return invalid(format!("\"{key}\" is built in and can't be used as a field key"));
            }
            if !seen.insert(key) {
                return invalid(format!("the field key \"{key}\" is used more than once"));
            }
            if field.kind == FieldKind::Enum && field.options.is_empty() {
                return invalid(format!("the choice field \"{key}\" needs at least one option"));
            }
            if self.entity_type(id).is_some_and(|existing| existing.fields.contains(field)) {
                continue;
            }
            if key == "aliases" && field.kind != FieldKind::List {
                return invalid("The aliases field must be a list".into());
            }
            field.field("").check_settings(self, Some(id))?;
        }
        Ok(())
    }

    /// Change a type's id: its file name and the `type` of every sheet.
    /// Fields of other types that refer to it (`to`) are updated too.
    pub fn change_entity_type_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        let mut ty = self.entity_type(id).ok_or_else(|| no_type(id))?.clone();
        if id == new_id {
            return Ok(());
        }
        if self.entity_type(new_id).is_some() || self.entity_type_path(new_id).exists() {
            return Err(Error::Invalid(format!("a type with the id {new_id} already exists")));
        }
        let sheets: Vec<Slug> =
            self.entities.iter().filter(|(_, e)| &e.meta().kind == id).map(|(s, _)| s.clone()).collect();
        for sheet in &sheets {
            self.check_entity_unchanged_on_disk(sheet)?;
        }
        let notes = self.notes_of_template(id);
        self.check_notes_on_disk(&notes)?;
        let mut fields = self.manifest.manuscript.fields.clone();
        for field in &mut fields {
            if field.kind == FieldKind::Ref && field.to.as_ref() == Some(id) {
                field.to = Some(new_id.clone());
            }
        }
        if fields != self.manifest.manuscript.fields && self.read_current_manifest()?.1.manuscript != self.manifest.manuscript {
            return Err(Error::ChangedOnDisk(self.root.join(crate::manifest::MANIFEST_FILE)));
        }

        let old_path = self.entity_type_path(id);
        ty.id = Some(new_id.clone());
        retarget_fields(&mut ty, id, new_id);
        write_toml(&self.entity_type_path(new_id), &ty, "entity type")?;
        let plural = ty.plural.clone();
        *self.entity_type_slot(id)? = (new_id.clone(), ty);
        remove_file_if_exists(&old_path)?;

        for sheet in &sheets {
            let path = self.sheet_path(&plural, sheet);
            let file = self.entities.get_mut(sheet).expect("listed above");
            let mut meta = file.meta().clone();
            meta.kind = new_id.clone();
            file.set_meta(meta)?;
            write_atomic(&path, file.to_text().as_bytes())?;
        }
        // One type at a time, written as it changes, so a failed write leaves
        // the types after it unchanged in memory as on disk.
        let others: Vec<Slug> = self.entity_types.iter().map(|(t, _)| t.clone()).filter(|t| t != new_id).collect();
        for other_id in others {
            let Ok((_, other)) = self.entity_type_slot(&other_id) else { continue };
            if retarget_fields(other, id, new_id) {
                let other = other.clone();
                write_toml(&self.entity_type_path(&other_id), &other, "entity type")?;
            }
        }
        self.sort_entity_types();
        self.set_fields(fields)?;
        let views = self.view_entry_type_changes(id, new_id)?;
        self.write_view_changes(&views)?;
        notes.iter().try_for_each(|note| self.set_note_template(note, Some(new_id)))
    }

    /// Count entries, references, templated notes and reference fields affected
    /// by deleting Codex type `id`.
    pub fn type_deletion_impact(&self, id: &Slug) -> Option<TypeDeletionImpact> {
        self.entity_type(id)?;
        let mut impact = TypeDeletionImpact::default();
        for (eid, entity) in &self.entities {
            if &entity.meta().kind == id {
                impact.entries += 1;
                let uses = self.entity_uses(eid);
                impact.references += uses.references;
                impact.links += uses.links;
            }
        }
        impact.template_notes = self.notes_of_template(id).len();
        impact.ref_fields = self
            .entity_types
            .iter()
            .filter(|(other, _)| other != id)
            .flat_map(|(_, ty)| &ty.fields)
            .filter(|f| f.kind == FieldKind::Ref && f.to.as_ref() == Some(id))
            .count()
            + self
                .manifest
                .manuscript
                .fields
                .iter()
                .filter(|f| f.kind == FieldKind::Ref && f.to.as_ref() == Some(id))
                .count();
        Some(impact)
    }

    /// Delete an entity type. Refused while it has entities.
    pub fn delete_entity_type(&mut self, id: &Slug) -> Result<()> {
        self.delete_entity_type_with(id, DeleteTypeEntries::Forbid).map(|_| ())
    }

    /// Delete an entity type, handling any existing entries according to `entries`.
    pub fn delete_entity_type_with(
        &mut self,
        id: &Slug,
        entries: DeleteTypeEntries,
    ) -> Result<DeleteTypeOutcome> {
        let ix = self.entity_types.iter().position(|(t, _)| t == id).ok_or_else(|| no_type(id))?;
        let old_ty = self.entity_types.get(ix).ok_or_else(|| no_type(id))?.1.clone();
        let mut sheet_ids: Vec<Slug> = self
            .entities
            .iter()
            .filter(|(_, e)| &e.meta().kind == id)
            .map(|(s, _)| s.clone())
            .collect();
        sheet_ids.sort();
        let mut outcome = DeleteTypeOutcome::default();
        match entries {
            DeleteTypeEntries::Forbid => {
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
                if &target == id {
                    return Err(Error::Invalid("choose a different type to reassign entries to".into()));
                }
                let target_ty = self.entity_type(&target).ok_or_else(|| no_type(&target))?.clone();
                for sheet in &sheet_ids {
                    self.check_entity_unchanged_on_disk(sheet)?;
                }
                let notes = self.notes_of_template(id);
                self.check_notes_on_disk(&notes)?;
                let mut fields = self.manifest.manuscript.fields.clone();
                for field in &mut fields {
                    if field.kind == FieldKind::Ref && field.to.as_ref() == Some(id) {
                        field.to = Some(target.clone());
                    }
                }
                if fields != self.manifest.manuscript.fields
                    && self.read_current_manifest()?.1.manuscript != self.manifest.manuscript
                {
                    return Err(Error::ChangedOnDisk(self.root.join(crate::manifest::MANIFEST_FILE)));
                }
                let views = self.view_entry_type_changes(id, &target)?;
                let target_dir = self.root.join(entity::CODEX_DIR).join(target_ty.plural.as_str());
                fs::create_dir_all(&target_dir).map_err(|e| Error::io(&target_dir, e))?;
                for sheet in &sheet_ids {
                    let old_path = self.sheet_path(&old_ty.plural, sheet);
                    let new_path = self.sheet_path(&target_ty.plural, sheet);
                    let file = self.entities.get_mut(sheet).expect("listed above");
                    let mut meta = file.meta().clone();
                    meta.kind = target.clone();
                    if let Some(group) = &meta.group
                        && target_ty.group(group).is_none()
                    {
                        meta.group = None;
                    }
                    file.set_meta(meta)?;
                    write_atomic(&new_path, file.to_text().as_bytes())?;
                    if old_path != new_path {
                        remove_file_if_exists(&old_path)?;
                    }
                    outcome.reassigned.push(sheet.clone());
                }
                let others: Vec<Slug> = self.entity_types.iter().map(|(t, _)| t.clone()).filter(|t| t != id).collect();
                for other_id in others {
                    let Ok((_, other)) = self.entity_type_slot(&other_id) else { continue };
                    if retarget_fields(other, id, &target) {
                        let other = other.clone();
                        write_toml(&self.entity_type_path(&other_id), &other, "entity type")?;
                    }
                }
                self.set_fields(fields)?;
                self.write_view_changes(&views)?;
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
        remove_file_if_exists(&self.entity_type_path(id))?;
        let ix = self.entity_types.iter().position(|(t, _)| t == id).ok_or_else(|| no_type(id))?;
        self.entity_types.remove(ix);
        let dir = self.root.join(entity::CODEX_DIR).join(old_ty.plural.as_str());
        if fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none()) {
            fs::remove_dir(&dir).map_err(|e| Error::io(&dir, e))?;
        }
        self.rebuild_mentions();
        self.check_fields();
        Ok(outcome)
    }

    /// The `(id, type)` entry for `id`, to replace in place.
    fn entity_type_slot(&mut self, id: &Slug) -> Result<&mut (Slug, EntityType)> {
        self.entity_types.iter_mut().find(|(t, _)| t == id).ok_or_else(|| no_type(id))
    }

    pub(super) fn sort_entity_types(&mut self) {
        self.entity_types.sort_by(|(a, x), (b, y)| x.name.to_lowercase().cmp(&y.name.to_lowercase()).then(a.cmp(b)));
    }
}

/// A naive English plural: `city` → `cities`, `class` → `classes`,
/// `faction` → `factions`.
pub(super) fn english_plural(word: &str) -> String {
    let consonant_y = word.strip_suffix('y').filter(|stem| {
        stem.chars().next_back().is_some_and(|c| c.is_ascii_alphabetic() && !"aeiou".contains(c))
    });
    if let Some(stem) = consonant_y {
        format!("{stem}ies")
    } else if ["s", "x", "ch", "sh"].iter().any(|end| word.ends_with(end)) {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}

/// Point a type's fields that refer to type `old` at `new`. Returns whether
/// anything changed.
fn retarget_fields(ty: &mut EntityType, old: &Slug, new: &Slug) -> bool {
    let mut changed = false;
    for field in &mut ty.fields {
        if field.kind == FieldKind::Ref && field.to.as_ref() == Some(old) {
            field.to = Some(new.clone());
            changed = true;
        }
    }
    changed
}
