//! Splitting a scene in two and merging two into one
//! (`docs/design/editor/split-and-merge.md`): the prose, and everything
//! that is anchored to it or refers to the scene.
//!
//! The new text is written before the old is cut or deleted, so if a write
//! fails in between, text is in two places rather than in none. Callers
//! commit a snapshot first.

use std::ops::Range;

use super::{StoryTarget, no_scene};
use crate::annotation::Annotation;
use crate::finding::PlacedFinding;
use crate::scene::SceneMeta;
use crate::scene::compose::{self, Composed};
use crate::story::records::RecordRef;
use crate::story::time::TimeSpec;
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Put the prose of scene `id` after `at` in a new scene right after it,
    /// with its status and POV, and return the new scene's id. Annotations
    /// and findings' passages go with their text; one on both sides of the
    /// split stays with the first, trimmed. What refers to the scene as a
    /// whole (events shown in it, changes in facts, times) stays with the
    /// first. A record based on the scene is now based on both, and is no
    /// more stale than it was.
    ///
    /// Fails if there would be no text in one of them, or if a file it
    /// changes was changed by someone else.
    pub fn split_scene(&mut self, id: &Slug, at: usize, title: &str) -> Result<Slug> {
        let scene = self.scene(id).ok_or_else(|| no_scene(id))?;
        let (first, second) = compose::split(scene.prose(), at)
            .ok_or_else(|| Error::Invalid("a scene is split between two pieces of text".into()))?;
        let (status, pov) = (scene.meta().status, scene.meta().pov.clone());
        let template = scene.meta().template.clone();
        self.check_scene_files(id)?;
        let based = self.up_to_date_with(&[id]);

        let (first_notes, second_notes) =
            self.annotations(id).split(|note, range| match (first.place(0, range), second.place(0, range)) {
                (Some(range), _) => (false, Some(range)),
                (None, Some(range)) => (true, Some(range)),
                (None, None) => (false, lost(note, &first)),
            });
        let findings = self.placed_in(&[id]);

        let fill = |meta: &mut SceneMeta| {
            meta.status = status;
            meta.pov = pov;
            meta.template = template;
        };
        if let Some(item) = self.structure.section_of(id)
            && item.is_file(self.levels())
            && (item.is_manuscript(self.levels()) || item.is_chapter(self.levels())
                || item.role.is_some() && item.prints_heading(self.levels()))
        {
            self.make_folder(id)?;
        }
        let leaf_place = self
            .structure
            .section_of(id)
            .filter(|s| s.is_file(self.levels()) && s.scenes.len() == 1)
            .map(|s| {
                let parent = s.parent.clone();
                let children = self.structure.direct_children(parent.as_ref());
                let pos = self
                    .structure
                    .section_index(&s.id)
                    .and_then(|ix| children.iter().position(|c| *c == ix))
                    .map_or(children.len(), |p| p + 1);
                (s.level.clone(), s.role, parent, pos)
            });
        let new = if let Some((_, Some(role), parent, pos)) = leaf_place {
            self.create_document(role, title, parent.as_ref(), Some(pos), second.text(), fill)?
        } else if let Some((level, None, parent, pos)) = leaf_place {
            if level.as_str() == "document" || self.levels().get(&level).is_none() {
                self.new_document(title, parent.as_ref(), Some(pos), None, second.text(), fill)?
            } else {
                self.create_leaf_item(&level, title, parent.as_ref(), Some(pos), second.text(), fill)?
            }
        } else {
            let place = self.structure.section_of(id).map(|s| s.id.clone()).zip(self.structure.position(id));
            match place {
                Some((section, (_, ix))) => self.create_scene_with(&section, ix + 1, title, second.text(), fill)?,
                None => self.create_unplaced_scene(title, second.text(), fill)?,
            }
        };
        self.set_annotations(&new, second_notes)?;
        self.overwrite_scene_prose(id, first.text())?;
        self.set_annotations(id, first_notes)?;

        for mut finding in findings {
            for (ix, range) in passages_in(&finding, id) {
                let here = range.as_ref().and_then(|range| first.place(0, range));
                match (here, range.and_then(|range| second.place(0, &range))) {
                    (None, Some(range)) => finding.move_to_scene(ix, &new, second.text(), Some(range)),
                    (here, _) => finding.move_to_scene(ix, id, first.text(), here),
                }
            }
            self.write_finding(finding)?;
        }
        self.stamp(based, &[id, &new])?;
        Ok(new)
    }

    /// Add the prose of scene `second` to the end of scene `first`, with a
    /// scene break between them or not, and delete `second`. What was
    /// anchored to its text or referred to it now does to `first`. The first
    /// keeps its details, and takes what it doesn't have from the second
    /// ([`merged_meta`]). Returns where the text of `second` starts now.
    ///
    /// Fails if a file it changes was changed by someone else.
    pub fn merge_scenes(&mut self, first: &Slug, second: &Slug, scene_break: bool) -> Result<usize> {
        self.merge_scenes_with_fields(first, second, scene_break, &Default::default())
    }

    /// Every conflicting field needs the writer's choice of one of the two answers.
    pub fn merge_scenes_with_fields(
        &mut self, first: &Slug, second: &Slug, scene_break: bool, choices: &crate::fields::Values,
    ) -> Result<usize> {
        if first == second {
            return Err(Error::Invalid("a scene can't be merged with itself".into()));
        }
        if self.scene_manuscript(first) != self.scene_manuscript(second) {
            return Err(Error::Invalid("Choose two documents in the same manuscript.".into()));
        }
        let mut scene = self.scene(first).ok_or_else(|| no_scene(first))?.clone();
        let other = self.scene(second).ok_or_else(|| no_scene(second))?;
        let joined = compose::join(scene.prose(), other.prose(), scene_break);
        let mut meta = merged_meta(scene.meta(), other.meta());
        for (key, value) in &other.meta().custom {
            if let Some(old) = meta.custom.get(key) && old != value {
                let choice = choices.get(key).filter(|v| *v == old || *v == value)
                    .ok_or_else(|| Error::Invalid(format!("Choose which value to keep for “{key}”")))?;
                meta.custom.insert(key.clone(), choice.clone());
            } else {
                meta.custom.insert(key.clone(), value.clone());
            }
        }
        let leaf_level = self.scene_level(first).map(|l| l.id.clone());
        super::fields::retarget(&self.manifest.manuscript.fields, None, &mut meta.custom,
            crate::fields::FieldKind::Scene, second, first);
        if let Some(level) = &leaf_level {
            super::fields::retarget(&self.manifest.manuscript.fields, Some(level), &mut meta.custom,
                crate::fields::FieldKind::Scene, second, first);
        }
        scene.set_meta(meta)?;
        scene.set_prose(joined.text());
        self.check_scene_files(first)?;
        self.check_scene_files(second)?;

        let mut plan = self.plan_retarget(&StoryTarget::Scene(second.clone()), first);
        // Their own times are in the merged details; the passages are below.
        plan.scenes.retain(|meta| &meta.id != first && &meta.id != second);
        plan.findings.clear();
        for meta in &mut plan.entities {
            if let Some(serde_json::Value::Array(items)) = meta.extra.get_mut("depicted_in") {
                let mut seen = Vec::new();
                items.retain(|scene| {
                    let new = !seen.contains(scene);
                    seen.push(scene.clone());
                    new
                });
            }
        }
        self.check_retarget(&plan)?;
        let based = self.up_to_date_with(&[first, second]);

        let place = |source| {
            let joined = &joined;
            move |note: &Annotation, range: &Range<usize>| joined.place(source, range).or_else(|| lost(note, joined))
        };
        let notes = self.annotations(first).moved(place(0)).join(self.annotations(second).moved(place(1)));
        let findings = self.placed_in(&[first, second]);

        self.write_scene(first, scene)?;
        self.set_annotations(first, notes)?;
        for mut finding in findings {
            let here = [(0, first), (1, second)].map(|(source, scene)| (source, passages_in(&finding, scene)));
            for (source, passages) in here {
                for (ix, range) in passages {
                    let range = range.and_then(|range| joined.place(source, &range));
                    finding.move_to_scene(ix, first, joined.text(), range);
                }
            }
            self.write_finding(finding)?;
        }
        self.apply_retarget(plan)?;
        self.stamp(based, &[first])?;
        self.delete_scene(second)?;
        Ok(joined.start_of(1))
    }

    /// Fail with [`Error::ChangedOnDisk`] if someone else changed a scene,
    /// its annotations, or a finding or record that goes with its text.
    fn check_scene_files(&self, id: &Slug) -> Result<()> {
        self.check_unchanged_on_disk(id)?;
        self.check_annotations_unchanged_on_disk(id)?;
        self.findings_in(id).iter().try_for_each(|finding| self.check_finding_on_disk(finding))
    }

    /// The findings with passages in any of `scenes`, as they are.
    fn placed_in(&self, scenes: &[&Slug]) -> Vec<PlacedFinding> {
        let mut ids: Vec<Slug> = scenes.iter().flat_map(|scene| self.findings_in(scene)).collect();
        ids.sort();
        ids.dedup();
        ids.iter().filter_map(|id| self.finding(id).cloned()).collect()
    }

    /// The records based on any of `scenes` that have what those say now.
    fn up_to_date_with(&self, scenes: &[&Slug]) -> Vec<RecordRef> {
        let mut records: Vec<RecordRef> = scenes.iter().flat_map(|scene| self.based_on(scene)).collect();
        records.sort();
        records.dedup();
        records.retain(|record| {
            self.source_hashes_of(record).is_some_and(|hashes| {
                scenes
                    .iter()
                    .all(|scene| hashes.get(scene).is_none_or(|hash| Some(hash) == self.scene_hash(scene).as_ref()))
            })
        });
        records
    }

    /// Base `records` on `scenes` as they are now: their text only moved.
    fn stamp(&mut self, records: Vec<RecordRef>, scenes: &[&Slug]) -> Result<()> {
        for record in records {
            let Some(mut hashes) = self.source_hashes_of(&record).cloned() else { continue };
            for scene in scenes {
                if let Some(hash) = self.scene_hash(scene) {
                    hashes.insert((*scene).clone(), hash);
                }
            }
            self.set_source_hashes(&record, hashes)?;
        }
        Ok(())
    }
}

/// Where an annotation goes whose text is gone: nowhere, but a revision mark
/// is kept at the end, as when its text is deleted
/// ([`crate::annotation::SceneAnnotations::apply_edit`]).
fn lost(note: &Annotation, text: &Composed) -> Option<Range<usize>> {
    note.is_revision().then(|| text.end()..text.end())
}

/// A finding's passages in a scene: their numbers and places.
fn passages_in(finding: &PlacedFinding, scene: &Slug) -> Vec<(usize, Option<Range<usize>>)> {
    let passages = finding.passages().enumerate().filter(|(_, (passage, _))| &passage.scene == scene);
    passages.map(|(ix, (_, range))| (ix, range.cloned())).collect()
}

/// The details of two scenes merged: the first's, with the second's where it
/// has none. Both synopses and all the threads are kept, the goals are
/// added, and the status is the earlier one, since some of the text is no
/// further than that.
fn merged_meta(first: &SceneMeta, second: &SceneMeta) -> SceneMeta {
    let mut meta = first.clone();
    let time = |meta: &SceneMeta, other: &Slug| meta.time.clone().filter(|time| !is_relative_to(time, other));
    meta.time =
        time(first, &second.id).or_else(|| time(second, &first.id)).filter(|time| !is_relative_to(time, &second.id));
    meta.pov = meta.pov.or_else(|| second.pov.clone());
    meta.status = first.status.min(second.status);
    let synopses = [first.synopsis.trim(), second.synopsis.trim()];
    if !synopses.iter().any(|s| s.is_empty()) {
        meta.synopsis = synopses.join(" ");
    } else if synopses.first().is_some_and(|s| s.is_empty()) {
        meta.synopsis.clone_from(&second.synopsis);
    }
    for thread in &second.threads {
        if !meta.threads.contains(thread) {
            meta.threads.push(thread.clone());
        }
    }
    meta.goal_words = match (first.goal_words, second.goal_words) {
        (Some(a), Some(b)) => Some(a.saturating_add(b)),
        (a, b) => a.or(b),
    };
    for (key, value) in &second.extra {
        meta.extra.entry(key.clone()).or_insert_with(|| value.clone());
    }
    meta
}

fn is_relative_to(time: &TimeSpec, scene: &Slug) -> bool {
    [&time.after, &time.before].into_iter().flatten().any(|relative| relative.scene.as_ref() == Some(scene))
}
