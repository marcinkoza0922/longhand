//! Entity types: the Codex's `codex/types/*.toml` definitions, and
//! creating, checking, saving and renaming them.

use std::fs;
use std::path::PathBuf;

use super::{no_type, remove_file_if_exists, write_toml};
use crate::entity::{self, EntityType, FieldKind, builtins};
use crate::fsutil::write_atomic;
use crate::{Error, Project, Result, Slug};

mod delete;
mod hierarchy;

pub use delete::{DeleteTypeEntries, DeleteTypeOutcome, TypeDeletionImpact};
use hierarchy::derive_type_id;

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

    /// Create a subtype named `name` under an existing `parent` type.
    /// Top-level Codex types are built in and cannot be created.
    pub fn create_entity_subtype(&mut self, parent: &Slug, name: &str) -> Result<Slug> {
        if self.entity_type(parent).is_none() {
            return Err(no_type(parent));
        }
        let name = name.trim();
        let base_id = self.check_sibling_type_name(Some(parent), name, None)?;
        let id = Slug::unique(base_id, |s| self.entity_type(s).is_some() || self.entity_type_path(s).exists());
        let plural_base = Slug::new(english_plural(id.as_str())).unwrap_or_else(|_| id.clone());
        let plural = Slug::unique(plural_base, |s| {
            entity::RESERVED_FOLDERS.contains(&s.as_str()) || self.entity_types.iter().any(|(_, ty)| &ty.plural == s)
        });
        let ty = EntityType {
            id: Some(id.clone()),
            name: name.to_owned(),
            plural: plural.clone(),
            icon: None,
            parent: Some(parent.clone()),
            hidden_fields: Vec::new(),
            shown_fields: Vec::new(),
            no_auto_link: false,
            show_when_empty: None,
            fields: Vec::new(),
            extra: toml::Table::new(),
        };
        write_toml(&self.entity_type_path(&id), &ty, "entity type")?;
        let dir = self.root.join(entity::CODEX_DIR).join(plural.as_str());
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        self.entity_types.push((id.clone(), ty));
        self.sort_entity_types();
        Ok(id)
    }

    /// Show or hide a built-in or inherited field on `id`.
    ///
    /// If the requested visibility matches what `id` inherits from its parent
    /// chain (or visible by default for a top-level built-in type), both
    /// `hidden_fields` and `shown_fields` omit `key`, cleanly restoring
    /// inheritance.
    pub fn set_entity_field_visible(&mut self, id: &Slug, key: &str, visible: bool) -> Result<()> {
        let resolved = self.entity_type_resolved_fields(id);
        let Some(field) = resolved.iter().find(|f| f.def.key == key) else {
            return Err(Error::Invalid(format!("unknown field \"{key}\" on type \"{id}\"")));
        };
        let inherited_hidden = field.inherited_hidden;
        let mut ty = self.entity_type(id).ok_or_else(|| no_type(id))?.clone();
        ty.hidden_fields.retain(|k| k != key);
        ty.shown_fields.retain(|k| k != key);
        if !visible && !inherited_hidden {
            ty.hidden_fields.push(key.to_owned());
        } else if visible && inherited_hidden {
            ty.shown_fields.push(key.to_owned());
        }
        self.save_entity_type(id, ty)?;
        Ok(())
    }

    /// Replace an entity type's definition and write it. For built-in
    /// top-level types, only customizable metadata (`icon`, `show_when_empty`,
    /// `hidden_fields`, `extra`) and custom fields are written to disk. For
    /// subtypes, changing `plural` renames the sheets folder and changing
    /// `name` or `parent` re-derives the ID (and descendant IDs).
    pub fn save_entity_type(&mut self, id: &Slug, mut ty: EntityType) -> Result<Slug> {
        let current = self.entity_type(id).ok_or_else(|| no_type(id))?.clone();
        let path = self.entity_type_path(id);
        let is_builtin = builtins::is_builtin_top_level(id);
        if is_builtin {
            let on_disk = if path.is_file() {
                Some(super::read_toml::<EntityType>(&path)?)
            } else {
                None
            };
            let saved = builtins::merge_builtin_type(id, on_disk);
            if saved != current {
                return Err(Error::ChangedOnDisk(path));
            }
            ty.name = ty.name.trim().to_owned();
            self.validate_entity_type(id, &ty)?;
            let merged = builtins::merge_builtin_type(id, Some(ty));
            let disk = builtins::overlay_for_disk(id, &merged);
            write_toml(&path, &disk, "entity type")?;
            let dir = self.root.join(entity::CODEX_DIR).join(merged.plural.as_str());
            fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
            self.entity_type_slot(id)?.1 = merged;
            self.sort_entity_types();
            return Ok(id.clone());
        }
        let mut saved: EntityType = super::read_toml(&path)?;
        saved.id.clone_from(&current.id);
        if saved != current {
            return Err(Error::ChangedOnDisk(path));
        }
        let old_plural = current.plural.clone();
        let renamed = ty.name.trim() != current.name.trim() || ty.parent != current.parent;
        ty.name = ty.name.trim().to_owned();
        self.validate_entity_type(id, &ty)?;
        ty.id = Some(id.clone());

        let new_id = if renamed {
            let base = derive_type_id(ty.parent.as_ref(), &ty.name)?;
            if &base == id {
                id.clone()
            } else {
                Slug::unique(base, |s| s != id && (self.entity_type(s).is_some() || self.entity_type_path(s).exists()))
            }
        } else {
            id.clone()
        };
        // Pre-check disk state for any cascading ID rename before mutating files.
        if new_id != *id {
            self.check_subtree_rename_on_disk(id)?;
        }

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

        if new_id != *id {
            self.rename_entity_type_subtree(id, &new_id)?;
        }
        Ok(new_id)
    }

    pub(crate) fn validate_entity_type(&self, id: &Slug, ty: &EntityType) -> Result<()> {
        let invalid = |message: String| Err(Error::Invalid(message));
        if ty.name.is_empty() {
            return invalid("a type needs a name".into());
        }
        if let Some(builtin) = builtins::builtin_type(id) {
            if ty.parent.is_some() {
                return invalid(format!("{} is a built-in top-level type and cannot have a parent", builtin.name));
            }
            if ty.name != builtin.name {
                return invalid(format!("{} is a built-in Codex type and cannot be renamed", builtin.name));
            }
            if ty.plural != builtin.plural {
                return invalid(format!(
                    "{} is a built-in Codex type and its folder name cannot be changed",
                    builtin.name
                ));
            }
            if !ty.shown_fields.is_empty() {
                return invalid("shown_fields is only valid on subtypes".into());
            }
        } else {
            let Some(parent) = &ty.parent else {
                return invalid("top-level Codex types are built in; create a subtype under an existing type".into());
            };
            if parent == id {
                return invalid("a type can't be its own parent".into());
            }
            if self.entity_type(parent).is_none() {
                return invalid(format!("the parent type \"{parent}\" doesn't exist"));
            }
            if self.entity_type_ancestors(parent).iter().any(|a| a == id) {
                return invalid("a type can't inherit from one of its own subtypes".into());
            }
            // Subtypes cannot be reparented across top-level families.
            if self.entity_type(id).is_some() {
                let current_root = self.entity_type_root(id);
                let target_root = self.entity_type_root(parent);
                if current_root != target_root {
                    return invalid(format!(
                        "a subtype of \"{current_root}\" cannot be moved under \"{target_root}\""
                    ));
                }
            }
        }
        self.check_sibling_type_name(ty.parent.as_ref(), &ty.name, Some(id))?;
        if entity::RESERVED_FOLDERS.contains(&ty.plural.as_str()) {
            return invalid(format!("the folder name \"{}\" is reserved for the Codex's own files", ty.plural));
        }
        if let Some((other, other_ty)) = self.entity_types.iter().find(|(t, o)| t != id && o.plural == ty.plural) {
            return invalid(format!(
                "the folder name \"{}\" is already used by the type {} ({other})",
                ty.plural, other_ty.name
            ));
        }
        for key in &ty.hidden_fields {
            if ty.shown_fields.contains(key) {
                return invalid(format!("field \"{key}\" cannot be both hidden and shown"));
            }
        }
        let inherited = self.inherited_fields_of_parent(ty.parent.as_ref());
        let builtin_fields = builtins::builtin_fields(id);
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
            if let Some((_, _, origin_name)) = inherited.iter().find(|(f, _, _)| f.key == key) {
                return invalid(format!(
                    "the field key \"{key}\" is already inherited from {origin_name}; hide or show it instead"
                ));
            }
            if !seen.insert(key) {
                return invalid(format!("the field key \"{key}\" is used more than once"));
            }
            if field.kind == FieldKind::Enum && field.options.is_empty() {
                return invalid(format!("the choice field \"{key}\" needs at least one option"));
            }
            // Skip validation for unchanged built-in fields on top-level types
            // or already-existing fields on this type.
            if builtin_fields.iter().any(|b| b == field)
                || self.entity_type(id).is_some_and(|existing| existing.fields.contains(field))
            {
                continue;
            }
            if key == "aliases" && field.kind != FieldKind::List {
                return invalid("The aliases field must be a list".into());
            }
            field.field("").check_settings(self, Some(id))?;
        }
        let own_knowledge = ty.fields.iter().filter(|f| f.kind == FieldKind::Knowledge).count();
        let inherited_knowledge = inherited
            .iter()
            .filter(|(f, _, _)| f.kind == FieldKind::Knowledge)
            .count();
        if own_knowledge + inherited_knowledge > 1 {
            return invalid("a Codex type can only have one Knowledge field".into());
        }
        if own_knowledge > 0 {
            for desc in self.entity_type_descendants(id) {
                if let Some(desc_ty) = self.entity_type(&desc)
                    && desc_ty.fields.iter().any(|f| f.kind == FieldKind::Knowledge)
                {
                    return invalid(format!(
                        "subtype \"{}\" already defines a Knowledge field; a type can only have one",
                        desc_ty.name
                    ));
                }
            }
        }
        Ok(())
    }

    fn check_subtree_rename_on_disk(&self, root: &Slug) -> Result<()> {
        let mut ids = vec![root.clone()];
        ids.extend(self.entity_type_descendants(root));
        for tid in &ids {
            for (sid, entity) in &self.entities {
                if &entity.meta().kind == tid {
                    self.check_entity_unchanged_on_disk(sid)?;
                }
            }
            let notes = self.notes_of_template(tid);
            self.check_notes_on_disk(&notes)?;
        }
        Ok(())
    }

    fn rename_entity_type_subtree(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        self.change_entity_type_id(id, new_id)?;
        let children: Vec<(Slug, String)> = self
            .entity_type_children(Some(new_id))
            .into_iter()
            .map(|(cid, cty)| (cid.clone(), cty.name.clone()))
            .collect();
        for (child_id, child_name) in children {
            let base = derive_type_id(Some(new_id), &child_name)?;
            let next_child_id = if base == child_id {
                child_id.clone()
            } else {
                Slug::unique(base, |s| {
                    s != &child_id && (self.entity_type(s).is_some() || self.entity_type_path(s).exists())
                })
            };
            if next_child_id != child_id {
                self.rename_entity_type_subtree(&child_id, &next_child_id)?;
            }
        }
        Ok(())
    }

    /// Change a type's id: its file name, the `type` of every sheet, the
    /// `parent` of its direct subtypes, and fields/views/notes that refer to it.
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
            let mut changed = retarget_fields(other, id, new_id);
            if other.parent.as_ref() == Some(id) {
                other.parent = Some(new_id.clone());
                changed = true;
            }
            if changed {
                let other = other.clone();
                write_toml(&self.entity_type_path(&other_id), &other, "entity type")?;
            }
        }
        self.sort_entity_types();
        let views = self.view_entry_type_changes(id, new_id)?;
        self.write_view_changes(&views)?;
        notes.iter().try_for_each(|note| self.set_note_template(note, Some(new_id)))
    }

    /// The `(id, type)` entry for `id`, to replace in place.
    pub(super) fn entity_type_slot(&mut self, id: &Slug) -> Result<&mut (Slug, EntityType)> {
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
pub(super) fn retarget_fields(ty: &mut EntityType, old: &Slug, new: &Slug) -> bool {
    let mut changed = false;
    for field in &mut ty.fields {
        if field.kind == FieldKind::Ref && field.to.as_ref() == Some(old) {
            field.to = Some(new.clone());
            changed = true;
        }
    }
    changed
}
