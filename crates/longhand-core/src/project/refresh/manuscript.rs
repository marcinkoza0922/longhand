//! Refreshing the manuscript: `longhand.toml`, `structure.toml`, scene
//! files and their annotations.

use std::collections::{BTreeSet, HashSet};

use super::{ExternalChanges, Seen, same_toml};
use crate::project::{
    ANNOTATIONS_DIR, FORMAT_VERSION, MANIFEST_FILE, Manifest, Problem, SCENES_DIR, STRUCTURE_FILE, SceneAnnotations,
    SceneFile, SceneMeta, Structure, files_with_extension, markdown_files,
};
use crate::{Error, Project, Slug};

impl Project {
    pub(super) fn refresh_manifest(&mut self, changes: &mut ExternalChanges) {
        let path = self.root.join(MANIFEST_FILE);
        if self.disk.check(&path) != Seen::Changed {
            return;
        }
        let Some(text) = self.read_or_report(&path) else { return };
        let manifest = match toml::from_str::<Manifest>(&text) {
            Ok(m) if m.format > FORMAT_VERSION => {
                let message = format!(
                    "this project now uses format {}, which this version of Longhand doesn't understand; \
                     kept the settings it opened with",
                    m.format
                );
                return self.report(&path, message);
            }
            Ok(m) => m,
            Err(e) => return self.report(&path, Error::parse(&path, e).to_string()),
        };
        self.replace_problems(&path, []);
        if !same_toml(&manifest, &self.manifest) {
            self.manifest = manifest;
            changes.manifest = true;
        }
    }

    pub(super) fn refresh_structure(&mut self, changes: &mut ExternalChanges) {
        let path = self.root.join(STRUCTURE_FILE);
        if self.disk.check(&path) != Seen::Changed {
            return;
        }
        let Some(text) = self.read_or_report(&path) else { return };
        let structure = toml::from_str::<Structure>(&text)
            .map_err(|e| Error::parse(&path, e))
            .and_then(|s| s.validate().map_err(|e| Error::parse(&path, e)).map(|()| s));
        match structure {
            Ok(structure) => {
                self.replace_problems(&path, []);
                if structure != self.structure {
                    self.structure = structure;
                    changes.structure = true;
                }
            }
            Err(e) => self.report(&path, e.to_string()),
        }
    }

    /// Returns the scenes added or removed, whose annotations files need
    /// another look.
    pub(super) fn refresh_scenes(&mut self, changes: &mut ExternalChanges) -> BTreeSet<Slug> {
        let mut listing = Vec::new();
        let listed = markdown_files(&self.root.join(SCENES_DIR), &mut listing);
        self.report_listing(listing);
        let mut touched = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = self.scenes.keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            self.scenes.remove(&id);
            self.words.remove(&id);
            self.mentions.remove_scene(&id);
            if self.annotations.remove(&id).is_some() | self.annotation_files.remove(&id).is_some() {
                changes.annotations.insert(id.clone());
            }
            let path = self.scene_path(&id);
            if self.structure.position(&id).is_some() {
                self.report(&path, format!("structure.toml lists scene {id}, but its file is gone"));
            } else {
                self.replace_problems(&path, []);
            }
            changes.scenes.insert(id.clone());
            touched.insert(id);
        }

        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.scenes.get(&id).is_some_and(|scene| scene.to_text() == text) {
                continue;
            }
            let fallback = (id.clone(), id.to_string());
            let scene = match SceneFile::parse(&path, &text, || SceneMeta::new(fallback.0, fallback.1)) {
                Ok(scene) => scene,
                Err(e) => {
                    self.report(&path, e.to_string());
                    continue;
                }
            };
            if scene.meta().id != id {
                let message =
                    format!("frontmatter id {} doesn't match the file name; using {id}", scene.meta().id);
                self.report(&path, message);
            } else {
                self.replace_problems(&path, []);
            }
            self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
            match self.scenes.insert(id.clone(), scene) {
                None => {
                    changes.scenes.insert(id.clone());
                    touched.insert(id.clone());
                }
                Some(old) => {
                    if let Some(new) = self.scenes.get(&id) {
                        if old.meta() != new.meta() || old.prose() != new.prose() {
                            changes.scenes.insert(id.clone());
                        }
                        if old.prose() != new.prose()
                            && let Some(annotations) = self.annotations.get_mut(&id)
                        {
                            annotations.reanchor(old.prose());
                            annotations.attach(new.prose());
                        }
                    }
                }
            }
            self.update_scene_mentions(&id);
        }
        touched
    }

    /// `touched`: scenes added or removed, whose annotations files are
    /// looked at even if they didn't change.
    pub(super) fn refresh_annotation_files(&mut self, touched: &BTreeSet<Slug>, changes: &mut ExternalChanges) {
        let mut listing = Vec::new();
        let listed = files_with_extension(&self.root.join(ANNOTATIONS_DIR), "jsonl", &mut listing);
        self.report_listing(listing);

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: BTreeSet<Slug> = (self.annotations.keys())
            .chain(self.annotation_files.keys())
            .filter(|id| !ids.contains(id))
            .cloned()
            .collect();
        for id in removed {
            self.annotations.remove(&id);
            self.annotation_files.remove(&id);
            let path = self.annotations_path(&id);
            self.replace_problems(&path, []);
            self.update_scene_mentions(&id);
            changes.annotations.insert(id);
        }

        for (id, path) in listed {
            match self.disk.check(&path) {
                Seen::Changed => {}
                Seen::Same if touched.contains(&id) => {}
                Seen::Same | Seen::Missing => continue,
            }
            let Some(prose) = self.scenes.get(&id).map(|s| s.prose().to_owned()) else {
                let message = format!("annotations for scene {id}, which doesn't exist (or didn't load); not loaded");
                self.report(&path, message);
                continue;
            };
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.annotation_files.get(&id).map_or("", String::as_str) == text {
                continue;
            }
            let (mut annotations, bad) = SceneAnnotations::parse(&text);
            let problems = bad.into_iter().map(|b| Problem {
                path: path.clone(),
                message: format!("line {}: {}", b.line, b.message),
            });
            self.replace_problems(&path, problems.collect::<Vec<_>>());
            annotations.attach(&prose);
            if annotations.is_empty() {
                self.annotations.remove(&id);
            } else {
                self.annotations.insert(id.clone(), annotations);
            }
            self.annotation_files.insert(id.clone(), text);
            self.update_scene_mentions(&id);
            changes.annotations.insert(id);
        }
    }
}
