//! Refreshing the manuscript: `longhand.toml`, `structure.toml`, scene
//! files and their annotations.

use std::collections::{BTreeSet, HashSet};

use super::{ExternalChanges, Seen, same_toml};
use crate::project::{
    ANNOTATIONS_DIR, MANIFEST_FILE, Manifest, Problem, SCENES_DIR, STRUCTURE_FILE, SceneAnnotations,
    Structure, files_with_extension,
};
use crate::project::scenes::parse_scene;
use crate::{Error, Project, Slug};

impl Project {
    pub(super) fn refresh_reviews(&mut self, changes: &mut ExternalChanges) {
        use crate::project::reviews::{REVIEWS_DIR, SceneReviews};

        let dir = self.root.join(REVIEWS_DIR);
        let mut problems = Vec::new();
        let listed = files_with_extension(&dir, "jsonl", &mut problems);
        self.report_listing(problems);
        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let before = self.reviews.len();
        self.reviews.retain(|id, _| ids.contains(id));
        changes.reviews = before != self.reviews.len();
        for (id, path) in listed {
            if self.disk.check(&path) == Seen::Changed && let Some(text) = self.read_or_report(&path) {
                let (reviews, issues) = SceneReviews::read(&text, &path);
                self.replace_problems(&path, issues);
                if self.reviews.get(&id) != Some(&reviews) {
                    self.reviews.insert(id, reviews);
                    changes.reviews = true;
                }
            }
        }
        self.forget_problems_of_missing_files(&dir);
    }

    pub(super) fn refresh_manifest(&mut self, changes: &mut ExternalChanges) {
        let css = self.root.join("manuscript/longhand.css");
        if self.disk.check(&css) == Seen::Changed || !css.exists() {
            self.replace_problems(&css, []);
            if let Err(e) = self.sync_stylesheet(None) { self.report(&css, e.to_string()); }
        }
        let path = self.root.join(MANIFEST_FILE);
        if self.disk.check(&path) != Seen::Changed {
            return;
        }
        let Some(text) = self.read_or_report(&path) else { return };
        let manifest = match toml::from_str::<Manifest>(&text) {
            Ok(m) => match m.check_format()
                .and_then(|()| crate::project::review_format::check_version(&self.root, m.format))
            {
                Ok(()) => m,
                Err(e) => return self.report(&path, format!("{e}; kept the settings it opened with")),
            },
            Err(e) => return self.report(&path, Error::parse(&path, e).to_string()),
        };
        self.replace_problems(&path, []);
        if !same_toml(&manifest, &self.manifest) {
            let old = crate::scene::stylesheet(&self.manifest.styles);
            self.replace_manifest(manifest);
            self.replace_problems(&css, []);
            if let Err(e) = self.sync_stylesheet(Some(&old)) { self.report(&css, e.to_string()); }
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
            Ok(mut structure) => {
                if structure.normalize_legacy(&self.manifest.manuscript.levels) {
                    for sec in &mut structure.sections {
                        if let [scene_id] = sec.scenes.as_slice()
                            && sec.is_file(&self.manifest.manuscript.levels)
                            && let Some(scene) = self.scenes.get(scene_id)
                        {
                            sec.title.clone_from(&scene.meta().title);
                        }
                    }
                }
                if structure != self.structure {
                    self.structure = structure;
                    changes.structure = true;
                }
                let mistakes = self.structure_problems();
                self.replace_problems(&path, mistakes);
            }
            Err(e) => self.report(&path, e.to_string()),
        }
    }

    /// Returns the scenes added or removed, whose annotations files need
    /// another look.
    pub(super) fn refresh_scenes(&mut self, changes: &mut ExternalChanges) -> BTreeSet<Slug> {
        let mut listing = Vec::new();
        let listed = files_with_extension(&self.root.join(SCENES_DIR), "html", &mut listing);
        self.report_listing(listing);
        let mut touched = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = self.scenes.keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            self.scenes.remove(&id);
            self.words.remove(&id);
            self.mentions.remove_scene(&id);
            if let Some(notes) = self.annotations.get_mut(&id) {
                *notes = SceneAnnotations::parse(self.annotation_files.get(&id).map_or("", String::as_str)).0;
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
            if self.scenes.get(&id).is_some_and(|scene| scene.file_text() == text)
                && !self.problems.iter().any(|p| p.path == path) {
                continue;
            }
            let (scene, wrong_id) = match parse_scene(&id, &path, text, &crate::draft::effective_styles(&self.manifest.styles)) {
                Ok(parsed) => parsed,
                Err(e) => {
                    self.report(&path, e.to_string());
                    continue;
                }
            };
            self.replace_problems(&path, wrong_id);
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
                Seen::Same if touched.contains(&id) || self.problems.iter().any(|p| p.path == path) => {}
                Seen::Same | Seen::Missing => continue,
            }
            let prose = self.scenes.get(&id).map(|s| s.prose().to_owned());
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.annotation_files.get(&id).map_or("", String::as_str) == text && !touched.contains(&id)
                && !self.problems.iter().any(|p| p.path == path) {
                continue;
            }
            let (mut annotations, bad) = SceneAnnotations::parse(&text);
            let keep = !bad.is_empty() && self.annotations.contains_key(&id);
            let problems = bad.into_iter().map(|b| Problem {
                path: path.clone(),
                message: format!("line {}: {}", b.line, b.message),
            });
            self.replace_problems(&path, problems.collect::<Vec<_>>());
            if keep {
                changes.annotations.insert(id);
                continue;
            }
            if let Some(prose) = prose {
                annotations.attach(&prose);
            } else {
                self.report(&path, format!("annotations for missing scene {id}"));
            }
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
