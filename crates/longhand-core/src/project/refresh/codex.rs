//! Refreshing the Codex: entity types and entity sheets.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use super::{ExternalChanges, Seen, same_toml};
use crate::project::{EntityFile, EntityMeta, EntityType, entity, files_with_extension, markdown_files};
use crate::{Error, Project, Slug};

impl Project {
    /// Returns the types added or changed, whose sheets are all looked at.
    pub(super) fn refresh_entity_types(&mut self, changes: &mut ExternalChanges) -> BTreeSet<Slug> {
        let mut listing = Vec::new();
        let listed = files_with_extension(&self.root.join(entity::TYPES_DIR), "toml", &mut listing);
        self.report_listing(listing);
        let mut touched = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let mut changed = false;
        // Never evict a built-in top-level type if its overlay file disappears:
        // reset it to its hardcoded default instead.
        let mut keep_types = Vec::with_capacity(self.entity_types.len());
        for (id, ty) in std::mem::take(&mut self.entity_types) {
            if ids.contains(&id) {
                keep_types.push((id, ty));
            } else if entity::builtins::is_builtin_top_level(&id) {
                let default = entity::builtins::merge_builtin_type(&id, None);
                if !same_toml(&ty, &default) {
                    changed = true;
                    changes.entity_types.insert(id.clone());
                    touched.insert(id.clone());
                }
                keep_types.push((id, default));
            } else {
                changed = true;
                changes.entity_types.insert(id);
            }
        }
        self.entity_types = keep_types;

        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            let mut ty = match toml::from_str::<EntityType>(&text) {
                Ok(ty) => ty,
                Err(e) => {
                    self.report(&path, Error::parse(&path, e).to_string());
                    continue;
                }
            };
            if entity::builtins::is_builtin_top_level(&id) {
                self.replace_problems(&path, []);
                ty = entity::builtins::merge_builtin_type(&id, Some(ty));
            } else if ty.parent.is_none() {
                self.report(
                    &path,
                    format!(
                        "top-level Codex types are built in; unknown top-level type \"{id}\" was skipped"
                    ),
                );
                continue;
            } else {
                self.replace_problems(&path, []);
                ty.id = Some(id.clone());
            }
            match self.entity_types.iter_mut().find(|(t, _)| t == &id) {
                Some((_, old)) if same_toml(old, &ty) => continue,
                Some((_, old)) => *old = ty,
                None => self.entity_types.push((id.clone(), ty)),
            }
            changed = true;
            changes.entity_types.insert(id.clone());
            touched.insert(id);
        }
        if changed {
            self.sort_entity_types();
        }
        touched
    }

    /// `touched`: types whose sheets are all read, changed or not. Returns
    /// whether any entity's names (or the set of entities) changed.
    pub(super) fn refresh_entities(&mut self, touched: &BTreeSet<Slug>, changes: &mut ExternalChanges) -> bool {
        let mut listing = Vec::new();
        let mut listed = Vec::new();
        for (kind, ty) in &self.entity_types {
            let dir = self.root.join(entity::CODEX_DIR).join(ty.plural.as_str());
            if dir.is_dir() {
                for (id, path) in markdown_files(&dir, &mut listing) {
                    listed.push((kind.clone(), ty.plural.clone(), id, path));
                }
            }
        }
        self.report_listing(listing);
        let mut names_changed = false;

        let paths: HashSet<&PathBuf> = listed.iter().map(|(_, _, _, path)| path).collect();
        let removed: Vec<Slug> = (self.entities.keys())
            .filter(|id| self.entity_path(id).is_none_or(|path| !paths.contains(&path)))
            .cloned()
            .collect();
        for id in removed {
            self.entities.remove(&id);
            changes.entities.insert(id);
            names_changed = true;
        }

        for (kind, plural, id, path) in listed {
            match self.disk.check(&path) {
                Seen::Changed => {}
                Seen::Same if touched.contains(&kind) => {}
                Seen::Same | Seen::Missing => continue,
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match self.entities.get(&id) {
                Some(entity) if entity.meta().kind != kind => {
                    let message = format!("another entry already uses the ID {id}; IDs must be unique across all types");
                    self.report(&path, message);
                    continue;
                }
                Some(entity) if entity.to_text() == text => continue,
                _ => {}
            }
            let fallback = {
                let (id, kind) = (id.clone(), kind.clone());
                // As when the project opens (`Project::load_codex`).
                move || EntityMeta {
                    name: id.to_string(),
                    id,
                    kind,
                    aliases: Vec::new(),
                    provenance: Default::default(),
                    source_hashes: Default::default(),
                    changes: Vec::new(),
                    extra: Default::default(),
                }
            };
            let entity = match EntityFile::parse(&path, &text, fallback) {
                Ok(entity) => entity,
                Err(e) => {
                    self.report(&path, e.to_string());
                    continue;
                }
            };
            if entity.meta().id != id {
                let message = format!(
                    "frontmatter id {} doesn't match the file name; file skipped until they match",
                    entity.meta().id
                );
                self.report(&path, message);
                continue;
            }
            if entity.meta().kind != kind {
                let message = format!(
                    "frontmatter type {} doesn't match the folder (codex/{plural} holds {kind} entries); file skipped",
                    entity.meta().kind
                );
                self.report(&path, message);
                continue;
            }
            self.replace_problems(&path, []);
            match self.entities.insert(id.clone(), entity) {
                None => {
                    names_changed = true;
                    changes.entities.insert(id);
                }
                Some(old) => {
                    let Some(new) = self.entities.get(&id) else { continue };
                    let old_meta = old.meta();
                    if entity::link_names(old_meta) != entity::link_names(new.meta()) {
                        names_changed = true;
                    }
                    if old_meta != new.meta() || old.prose() != new.prose() {
                        changes.entities.insert(id);
                    }
                }
            }
        }
        names_changed
    }
}
