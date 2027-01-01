//! Split and merge documents, carrying along their anchors and references
//! (`docs/design/editor/split-and-merge.md`).
//!
//! The new text is written before the old is cut or deleted, so if a write
//! fails in between, text is in two places rather than in none. Callers
//! commit a snapshot first.

use std::ops::Range;

use super::{StoryTarget, no_document};
use super::drafting::Split;
use crate::structure::{CollationHint as Hint, Opening};
use crate::issue::PlacedIssue;
use crate::scene::DocumentMeta;
use crate::scene::compose;
use crate::story::records::RecordRef;
use crate::story::time::TimeSpec;
use crate::related::{Kind as RelatedKind, Relations};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Split a document at `at`, returning the second file's document ID.
    /// Place it after the first or leave both unplaced. Annotations and
    /// issue passages follow their text. Those spanning the split stay
    /// with the first half, trimmed, as do whole-document references
    /// (docs/spec/project.md#project-015). Records current with the
    /// original prose can track both halves without becoming stale.
    ///
    /// Fails if there would be no text in one of them, or if a file it
    /// changes was changed by someone else.
    pub fn split_document(&mut self, id: &Slug, at: usize, title: &str) -> Result<Slug> {
        self.split_with(id, at, title, None)
    }

    /// An explicit drafting action can split beside a file or inside it.
    /// At the end, create the second child without rewriting the original.
    pub fn split_draft(&mut self, id: &Slug, at: Option<usize>, title: &str, mode: Split) -> Result<Slug> {
        if let Some(at) = at {
            if matches!(mode, Split::Peer)
                && !self.structure.section_of(id).is_some_and(|s| s.is_file(self.levels()) && s.scenes.len() == 1)
            {
                return self.split_document(id, at, title);
            }
            return self.split_with(id, at, title, Some(mode));
        }
        self.check_document_files(id)?;
        let old = self.document(id).ok_or_else(|| no_document(id))?.meta().clone();
        self.place_split(id, title, "", mode, |meta| {
            meta.status = old.status;
            meta.pov = old.pov;
            meta.location = old.location;
            meta.author = old.author;
            meta.template = old.template;
        })
    }

    /// A peer keeps the document's own hint, including special sections.
    pub fn split_hint(&self, id: &Slug) -> Option<Hint> {
        self.structure.section_of(id)?.effective_hint(self.levels()).or_else(|| self.drafting_hint(id))
    }

    fn place_split(
        &mut self,
        id: &Slug,
        title: &str,
        prose: &str,
        mode: Split,
        fill: impl FnOnce(&mut DocumentMeta),
    ) -> Result<Slug> {
        let item = self.structure.section_of(id).filter(|s| s.is_file(self.levels()) && s.scenes.len() == 1)
            .ok_or_else(|| Error::Invalid("Choose a single binder document.".into()))?;
        if item.is_manuscript(self.levels()) && matches!(mode, Split::Peer) {
            return Err(Error::Invalid("Split this manuscript into documents first.".into()));
        }
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root().join(crate::structure::STRUCTURE_FILE)));
        }
        let hint = self.split_hint(id);
        let child = match mode {
            Split::Peer => None,
            Split::Children(hint) => Some(hint),
            Split::Reveal => Some(Some(Hint::Section)),
        };
        let mut next = self.structure.clone();
        let (parent, index, next_hint) = if let Some(child) = child
            && !(child == Some(Hint::Section) && hint == child)
        {
            next.subdivide(item, id, hint, child, item.is_manuscript(self.levels()));
            (Some(&item.id), 1, child)
        } else {
            let parent = item.parent.as_ref();
            let index = next.direct_children(parent).iter()
                .position(|ix| next.sections.get(*ix).is_some_and(|s| s.id == item.id))
                .ok_or_else(|| no_document(id))?;
            (parent, index + 1, hint)
        };
        let parent = parent.cloned();
        let excluded = item.excluded && parent.as_ref() != Some(&item.id);
        let new = self.create_unplaced_document(title, prose, fill)?;
        next.insert_plain_document(title, parent.as_ref(), Some(index), next_hint, new.clone());
        let section = next.section_of(&new).expect("just inserted").id.clone();
        let inserted = next.section_mut(&section).expect("just inserted");
        inserted.excluded = excluded;
        if matches!(mode, Split::Reveal) {
            inserted.opening = Opening::RevealAfterPageTurn;
        }
        self.apply_move(&self.structure.clone(), next)?;
        Ok(new)
    }

    fn split_with(&mut self, id: &Slug, at: usize, title: &str, mode: Option<Split>) -> Result<Slug> {
        let scene = self.document(id).ok_or_else(|| no_document(id))?;
        let (first, second) = compose::split(scene.prose(), at)
            .ok_or_else(|| Error::Invalid("a scene is split between two pieces of text".into()))?;
        let (status, pov, location, author) = (
            scene.meta().status,
            scene.meta().pov.clone(),
            scene.meta().location.clone(),
            scene.meta().author.clone(),
        );
        let template = scene.meta().template.clone();
        self.check_document_files(id)?;
        let based = self.up_to_date_with(&[id]);

        let (first_notes, second_notes) =
            self.annotations(id).split(|range| match (first.place(0, range), second.place(0, range)) {
                (Some(range), _) => (false, Some(range)),
                (None, Some(range)) => (true, Some(range)),
                (None, None) => (false, None),
            });
        let findings = self.placed_in(&[id]);

        let fill = |meta: &mut DocumentMeta| {
            meta.visible_break = first.visible_break || second.visible_break;
            meta.status = status;
            meta.pov = pov;
            meta.location = location;
            meta.author = author;
            meta.template = template;
        };
        let new = if let Some(mode) = mode {
            self.place_split(id, title, second.text(), mode, fill)?
        } else {
            self.legacy_split(id, title, second.text(), fill)?
        };
        self.set_annotations(&new, second_notes)?;
        self.overwrite_document_prose(id, first.text())?;
        self.set_annotations(id, first_notes)?;

        for mut finding in findings {
            for (ix, range) in passages_in(&finding, id) {
                let here = range.as_ref().and_then(|range| first.place(0, range));
                match (here, range.and_then(|range| second.place(0, &range))) {
                    (None, Some(range)) => finding.move_to_document(ix, &new, second.text(), Some(range)),
                    (here, _) => finding.move_to_document(ix, id, first.text(), here),
                }
            }
            self.write_issue(finding)?;
        }
        self.stamp(based, &[id, &new])?;
        Ok(new)
    }

    fn legacy_split(&mut self, id: &Slug, title: &str, prose: &str, fill: impl FnOnce(&mut DocumentMeta)) -> Result<Slug> {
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
        if let Some((_, Some(role), parent, pos)) = leaf_place {
            self.create_document(role, title, parent.as_ref(), Some(pos), prose, fill)
        } else if let Some((level, None, parent, pos)) = leaf_place {
            if level.as_str() == "document" || self.levels().get(&level).is_none() {
                self.new_document(title, parent.as_ref(), Some(pos), None, prose, fill)
            } else {
                self.create_leaf_item(&level, title, parent.as_ref(), Some(pos), prose, fill)
            }
        } else {
            let place = self.structure.section_of(id).map(|s| s.id.clone()).zip(self.structure.position(id));
            match place {
                Some((section, (_, ix))) => self.insert_document_with(&section, ix + 1, title, prose, fill),
                None => self.create_unplaced_document(title, prose, fill),
            }
        }
    }

    /// Append the second document to the first with an optional scene
    /// break. Merge details (`merged_meta`), transfer anchors and references,
    /// and delete the second file. Return where its text now starts.
    ///
    /// Fails if a file it changes was changed by someone else.
    pub fn merge_documents(&mut self, first: &Slug, second: &Slug, scene_break: bool) -> Result<usize> {
        self.merge_into(first, second, scene_break, false, None)
    }

    /// Keep the destination's ID and metadata even when its prose comes last.
    pub fn merge_into(&mut self, first: &Slug, second: &Slug, scene_break: bool, prepend: bool, status: Option<crate::scene::DocumentStatus>) -> Result<usize> {
        if first == second {
            return Err(Error::Invalid("a scene can't be merged with itself".into()));
        }
        let mut scene = self.document(first).ok_or_else(|| no_document(first))?.clone();
        let other = self.document(second).ok_or_else(|| no_document(second))?;
        let (left, right) = if prepend { (other.prose(), scene.prose()) } else { (scene.prose(), other.prose()) };
        let incoming = if prepend { scene.meta() } else { other.meta() };
        let joined = if incoming.visible_break {
            compose::join_with_marker(left, right, Some(crate::markdown::VISIBLE_BREAK))
        } else {
            compose::join(left, right, scene_break)
        };
        let target = usize::from(prepend);
        let source = 1 - target;
        let mut meta = self.combined_meta(&[first.clone(), second.clone()])?;
        if let Some(status) = status {
            meta.status = status;
        }
        if prepend {
            meta.visible_break = other.meta().visible_break;
            meta.synopsis = merged_meta(other.meta(), scene.meta()).synopsis;
        }
        scene.set_meta(meta)?;
        scene.set_prose(joined.text());
        self.check_document_files(first)?;
        self.check_document_files(second)?;
        let related = Relations::read(self.root())?;

        let mut plan = self.plan_retarget(&StoryTarget::Scene(second.clone()), first);
        // Their own times are in the merged details; the passages are below.
        plan.documents.retain(|meta| &meta.id != first && &meta.id != second);
        plan.issues.clear();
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
            move |range: &Range<usize>| joined.place(source, range)
        };
        let notes = self.annotations(first).moved(place(target)).join(self.annotations(second).moved(place(source)));
        let findings = self.placed_in(&[first, second]);

        self.write_document(first, scene)?;
        if prepend
            && let Some(source) = self.structure.section_of(second)
            && let Some(target) = self.structure.section_of(first)
            && source.id != target.id
        {
            self.set_navigation(&target.id.clone(), source.opening, target.show_in_contents)?;
        }
        self.set_annotations(first, notes)?;
        for mut finding in findings {
            let here = [(target, first), (source, second)].map(|(source, scene)| (source, passages_in(&finding, scene)));
            for (source, passages) in here {
                for (ix, range) in passages {
                    let range = range.and_then(|range| joined.place(source, &range));
                    finding.move_to_document(ix, first, joined.text(), range);
                }
            }
            self.write_issue(finding)?;
        }
        self.apply_retarget(plan)?;
        self.stamp(based, &[first])?;
        related.retarget(self.root(), RelatedKind::Scene, second, first)?;
        self.delete_document(second)?;
        Ok(joined.start_of(1))
    }

    /// Fail with [`Error::ChangedOnDisk`] if someone else changed the
    /// document, its annotations or an issue with a passage in it.
    pub(super) fn check_document_files(&self, id: &Slug) -> Result<()> {
        self.check_unchanged_on_disk(id)?;
        self.check_annotations_unchanged_on_disk(id)?;
        self.issues_in(id).iter().try_for_each(|finding| self.check_issue_on_disk(finding))
    }

    /// Issues with passages in any of the supplied documents.
    fn placed_in(&self, scenes: &[&Slug]) -> Vec<PlacedIssue> {
        let mut ids: Vec<Slug> = scenes.iter().flat_map(|scene| self.issues_in(scene)).collect();
        ids.sort();
        ids.dedup();
        ids.iter().filter_map(|id| self.issue(id).cloned()).collect()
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
                    .all(|scene| hashes.get(scene).is_none_or(|hash| Some(hash) == self.document_hash(scene).as_ref()))
            })
        });
        records
    }

    /// Base `records` on `scenes` as they are now: their text only moved.
    fn stamp(&mut self, records: Vec<RecordRef>, scenes: &[&Slug]) -> Result<()> {
        for record in records {
            let Some(mut hashes) = self.source_hashes_of(&record).cloned() else { continue };
            for scene in scenes {
                if let Some(hash) = self.document_hash(scene) {
                    hashes.insert((*scene).clone(), hash);
                }
            }
            self.set_source_hashes(&record, hashes)?;
        }
        Ok(())
    }
}

/// Passage indices and current ranges for one issue in a document.
fn passages_in(finding: &PlacedIssue, scene: &Slug) -> Vec<(usize, Option<Range<usize>>)> {
    let passages = finding.passages().enumerate().filter(|(_, (passage, _))| &passage.scene == scene);
    passages.map(|(ix, (_, range))| (ix, range.cloned())).collect()
}

/// Merge two documents' details, taking the second's where the first
/// has none. Both synopses and all the threads are kept, the goals are
/// added, and the status is the earlier one, since some of the text is no
/// further than that.
pub(super) fn merged_meta(first: &DocumentMeta, second: &DocumentMeta) -> DocumentMeta {
    let mut meta = first.clone();
    meta.time = first.time.clone().or_else(|| second.time.clone());
    meta.pov = meta.pov.or_else(|| second.pov.clone());
    meta.location = meta.location.or_else(|| second.location.clone());
    meta.author = meta.author.or_else(|| second.author.clone());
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

pub(super) fn is_relative_to(time: &TimeSpec, scene: &Slug) -> bool {
    [&time.after, &time.before].into_iter().flatten().any(|relative| relative.scene.as_ref() == Some(scene))
}
