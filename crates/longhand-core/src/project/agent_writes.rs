//! Writes for `agent.rs`, which checks what an agent may write; these only
//! write. Unlike `save_entity`, they never turn `agent` into `human`.

use std::fs;
use std::path::PathBuf;

use super::{no_type, write_toml};
use crate::entity::{self, EntityFile, EntityType};
use crate::fsutil::write_atomic;
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Whether a new entity may take `id`: no entity, and no sheet file of
    /// any type (one that didn't load, say), has it.
    pub(crate) fn entity_id_free(&self, id: &Slug) -> bool {
        !self.entity_id_taken(id)
    }

    /// Fail with [`Error::ChangedOnDisk`] if an entity's file no longer holds
    /// what Longhand last read or wrote.
    pub(crate) fn check_entity_on_disk(&self, id: &Slug) -> Result<()> {
        self.check_entity_unchanged_on_disk(id)
    }

    /// Check a type definition as [`Self::save_entity_type`] would.
    pub(crate) fn check_entity_type(&self, id: &Slug, ty: &EntityType) -> Result<()> {
        self.validate_entity_type(id, ty)
    }

    /// Write an entity's file exactly as given, provenance included, adding
    /// the entity if it is new. An existing entity keeps its type, and its
    /// file must not have changed on disk since it was read. Returns the
    /// file's path.
    pub(crate) fn put_entity(&mut self, entity: EntityFile) -> Result<PathBuf> {
        let id = entity.meta().id.clone();
        let kind = entity.meta().kind.clone();
        let plural = self.entity_type(&kind).ok_or_else(|| no_type(&kind))?.plural.clone();
        let old_names = match self.entities.get(&id) {
            Some(old) if old.meta().kind != kind => {
                return Err(Error::Invalid(format!("{id} is a {}; an entity's type can't be changed", old.meta().kind)));
            }
            Some(old) => {
                self.check_entity_unchanged_on_disk(&id)?;
                Some((old.meta().name.clone(), old.meta().aliases.clone()))
            }
            None => None,
        };
        let path = self.sheet_path(&plural, &id);
        write_atomic(&path, entity.to_text().as_bytes())?;
        let names_changed =
            old_names.is_none_or(|(name, aliases)| name != entity.meta().name || aliases != entity.meta().aliases);
        self.entities.insert(id, entity);
        if names_changed {
            self.rebuild_mentions();
        }
        Ok(path)
    }

    /// Add a new entity type, checked as [`Self::save_entity_type`] checks
    /// a change, and make its sheets' folder. Returns the type file's path.
    pub(crate) fn add_entity_type(&mut self, id: &Slug, mut ty: EntityType) -> Result<PathBuf> {
        if self.entity_type(id).is_some() || self.entity_type_path(id).exists() {
            return Err(Error::Invalid(format!("a type with the id {id} already exists")));
        }
        ty.name = ty.name.trim().to_owned();
        self.validate_entity_type(id, &ty)?;
        ty.id = Some(id.clone());
        let path = self.entity_type_path(id);
        write_toml(&path, &ty, "entity type")?;
        let dir = self.root.join(entity::CODEX_DIR).join(ty.plural.as_str());
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        self.entity_types.push((id.clone(), ty));
        self.sort_entity_types();
        Ok(path)
    }
}
