//! Loading Codex entity type definitions and entity sheets from `codex/`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::super::{Problem, files_with_extension, markdown_files, read_toml};
use crate::entity::{self, EntityFile, EntityMeta, EntityType, builtins};
use crate::fsutil::read_to_string;
use crate::{Project, Slug};

impl Project {
    pub(in crate::project) fn load_codex(&mut self, problems: &mut Vec<Problem>) {
        let types_dir = self.root.join(entity::TYPES_DIR);
        let mut on_disk: BTreeMap<Slug, (PathBuf, EntityType)> = BTreeMap::new();
        for (id, path) in files_with_extension(&types_dir, "toml", problems) {
            match read_toml::<EntityType>(&path) {
                Ok(mut ty) => {
                    ty.id = Some(id.clone());
                    on_disk.insert(id, (path, ty));
                }
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
        // Always materialize the 16 built-in top-level types, merging any
        // on-disk overlay.
        for raw_id in builtins::BUILTIN_IDS {
            let id = Slug::new(*raw_id).expect("built-in type id is a valid slug");
            let disk = on_disk.remove(&id).map(|(_, ty)| ty);
            self.entity_types.push((id.clone(), builtins::merge_builtin_type(&id, disk)));
        }
        // Remaining files on disk must be subtypes.
        for (id, (path, ty)) in on_disk {
            if ty.parent.is_some() {
                self.entity_types.push((id, ty));
            } else {
                problems.push(Problem {
                    path,
                    message: format!(
                        "top-level Codex types are built in; unknown top-level type \"{id}\" was skipped"
                    ),
                });
            }
        }
        self.entity_types.sort_by_key(|(_, ty)| ty.name.to_lowercase());

        let mut pending: Vec<(Slug, Slug, Slug, PathBuf)> = Vec::new();
        for (kind, ty) in &self.entity_types {
            let dir = self.root.join(entity::CODEX_DIR).join(ty.plural.as_str());
            if !dir.is_dir() {
                continue;
            }
            for (id, path) in markdown_files(&dir, problems) {
                pending.push((kind.clone(), ty.plural.clone(), id, path));
            }
        }

        let parse_one = |kind: &Slug, plural: &Slug, id: &Slug, path: &PathBuf| {
            let fallback = {
                let (id, kind) = (id.clone(), kind.clone());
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
            match read_to_string(path).and_then(|text| EntityFile::parse(path, &text, fallback)) {
                Ok(entity) if entity.meta().id != *id => Err(Problem {
                    path: path.clone(),
                    message: format!(
                        "frontmatter id {} doesn't match the file name; file skipped until they match",
                        entity.meta().id
                    ),
                }),
                Ok(entity) if entity.meta().kind != *kind => Err(Problem {
                    path: path.clone(),
                    message: format!(
                        "frontmatter type {} doesn't match the folder (codex/{plural} holds {kind} entries); \
                         file skipped",
                        entity.meta().kind
                    ),
                }),
                Ok(entity) => Ok((id.clone(), path.clone(), entity)),
                Err(e) => Err(Problem { path: path.clone(), message: e.to_string() }),
            }
        };

        let results = super::super::map_batch(pending, |(kind, plural, id, path)| {
            parse_one(&kind, &plural, &id, &path)
        });

        for result in results {
            match result {
                Ok((id, path, _)) if self.entities.contains_key(&id) => problems.push(Problem {
                    path,
                    message: format!(
                        "another entry already uses the ID {id}; IDs must be unique across all types"
                    ),
                }),
                Ok((id, _, entity)) => {
                    self.entities.insert(id, entity);
                }
                Err(problem) => problems.push(problem),
            }
        }
    }
}
