//! A writer's review of linked names. The caller keeps the old linker
//! through autosaves. A review freezes the passages the writer sees, then
//! validates the entire selection before handing edits to Replace all.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::{LinkOverride, Linker, capitalize_first};
use crate::draft::projection::Projection;
use crate::search::{self, Field, Replacement, Snippet};
use crate::{Error, Project, Result, Slug};

/// Name first, then unique aliases, in sheet order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names(Vec<String>);

impl Names {
    pub fn new(name: &str, aliases: &[String]) -> Self {
        let mut names = vec![name.trim().to_owned()];
        for alias in aliases {
            let alias = alias.trim();
            if !alias.is_empty() && !names.iter().any(|n| n == alias) {
                names.push(alias.to_owned());
            }
        }
        Self(names)
    }

    pub fn name(&self) -> &str {
        self.0.first().expect("the full name comes first")
    }

    pub fn spellings(&self) -> &[String] {
        &self.0
    }

    /// Adding or reordering aliases alone doesn't retire a spelling.
    pub fn changed_to(&self, new: &Self) -> bool {
        self.name() != new.name() || self.0.iter().any(|old| !new.0.contains(old))
    }

    fn spelling(&self, found: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|s| s == found)
            .or_else(|| self.0.iter().position(|s| capitalize_first(s).as_deref() == Some(found)))
            // A manual link can also identify a name written in capitals.
            .or_else(|| self.0.iter().position(|s| s.to_uppercase() == found))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Book {
    Single,
    Manuscript(Slug),
    Unplaced,
}

impl Book {
    fn of(project: &Project, id: &Slug) -> Self {
        if project.structure.section_of(id).is_none() {
            Self::Unplaced
        } else if let Some(book) = project.scene_manuscript(id) {
            Self::Manuscript(book.id.clone())
        } else if project.levels().manuscript().is_some() {
            Self::Unplaced
        } else {
            Self::Single
        }
    }
}

pub struct Scene {
    pub id: Slug,
    pub book: Book,
    /// Indices into the review's occurrences.
    pub hits: Range<usize>,
    prose: String,
    overrides: Vec<LinkOverride>,
}

pub struct Occurrence {
    /// Index in the old names. Only the full name has a default mapping.
    pub spelling: usize,
    pub context: Snippet,
    range: Range<usize>,
}

impl Occurrence {
    pub fn replacement(&self, to: &str) -> String {
        search::matching_case(&self.context.matched, to)
    }
}

pub struct Review {
    pub id: Slug,
    pub old: Names,
    pub new: Names,
    pub scenes: Vec<Scene>,
    pub hits: Vec<Occurrence>,
    entry: String,
    codex: BTreeMap<Slug, Names>,
}

fn names(project: &Project) -> BTreeMap<Slug, Names> {
    project
        .entities()
        .map(|(id, entity)| {
            let meta = entity.meta();
            (id.clone(), Names::new(&meta.name, &meta.aliases))
        })
        .collect()
}

impl Review {
    pub fn capture(project: &Project, id: &Slug, old: Names, before: &Linker) -> Option<Self> {
        let entry = project.entity(id)?.to_text();
        let codex = names(project);
        let new = codex.get(id)?.clone();
        // Another entry may have acquired the name since the first save.
        // Require the same link with today's other entries as well.
        let checked = Linker::new(codex.iter().map(|(key, names)| {
            let names = if key == id { &old } else { names };
            (key, names.name(), names.0.get(1..).unwrap_or_default())
        }));
        let mut scenes = Vec::new();
        let mut hits = Vec::new();
        let mut seen = BTreeSet::new();
        for scene in project.structure.scenes().chain(project.unplaced_scenes()) {
            let Some(file) = project.scene(scene) else { continue };
            if !seen.insert(scene) {
                continue;
            }
            let start = hits.len();
            let prose = file.prose();
            let overrides = project.annotations(scene).link_overrides();
            let original = before.find_with(prose, &overrides);
            if !original.iter().any(|m| &m.entity == id) {
                continue;
            }
            let valid = checked.find_with(prose, &overrides);
            let projection = Projection::new(prose);
            for mention in original.into_iter().filter(|m| &m.entity == id) {
                let range = mention.range;
                let ix = valid.partition_point(|m| m.range.start < range.start);
                if !valid.get(ix).is_some_and(|m| &m.entity == id && m.range == range) {
                    continue;
                }
                let visible = projection.visible(range.start)..projection.visible(range.end);
                let Some(found) = projection.text.get(visible.clone()) else { continue };
                let Some(spelling) = old.spelling(found) else { continue };
                let context = search::snippet(&projection.text, &visible);
                hits.push(Occurrence { spelling, context, range });
            }
            if hits.len() > start {
                scenes.push(Scene {
                    id: scene.clone(),
                    book: Book::of(project, scene),
                    hits: start..hits.len(),
                    prose: prose.to_owned(),
                    overrides,
                });
            }
        }
        Some(Self { id: id.clone(), old, new, scenes, hits, entry, codex })
    }

    /// Each selected occurrence maps to an index in the current names.
    /// Check the files too, even if the folder watcher hasn't run yet.
    pub fn plan(&self, project: &Project, choices: &BTreeMap<usize, usize>) -> Result<Vec<(Slug, Vec<Replacement>)>> {
        if !project.entity_path(&self.id).is_some_and(|p| p.is_file())
            || project.entity(&self.id).is_none_or(|e| e.to_text() != self.entry)
            || names(project) != self.codex
        {
            return Err(Error::Invalid("The Codex changed. Review the names again.".into()));
        }
        project.check_entity_on_disk(&self.id)?;
        let invalid = || Error::Invalid("The selection changed. Review the mentions again.".into());
        let mut batch = Vec::new();
        let mut count = 0;
        for scene in &self.scenes {
            let mut selected = choices.range(scene.hits.clone()).peekable();
            if selected.peek().is_none() {
                continue;
            }
            let id = &scene.id;
            if project.scene(id).is_none_or(|s| s.prose() != scene.prose)
                || Book::of(project, id) != scene.book
                || project.annotations(id).link_overrides() != scene.overrides
            {
                return Err(Error::Invalid(format!(
                    "The scene “{id}” or its links changed. Review its mentions again."
                )));
            }
            project.check_review_target(id)?;
            let markers = crate::draft::markers(&scene.prose);
            let mut edits = Vec::new();
            for (&i, &target) in selected {
                let hit = self.hits.get(i).ok_or_else(invalid)?;
                let to = self.new.0.get(target).filter(|s| !s.is_empty()).ok_or_else(invalid)?;
                let with = hit.replacement(to);
                if with == hit.context.matched {
                    return Err(invalid());
                }
                let range = hit.range.clone();
                let found = scene.prose.get(range.clone()).ok_or_else(invalid)?.to_owned();
                let with = keep_runs(&scene.prose, &range, &markers, with);
                edits.push(Replacement { field: Field::Prose, range, found, with });
            }
            count += edits.len();
            batch.push((scene.id.clone(), edits));
        }
        if count != choices.len() {
            return Err(invalid());
        }
        Ok(batch)
    }
}

/// Surrounding emphasis already falls outside the link. For a draft run
/// *inside* a name, carry its delimiters to the same word in the new name,
/// even when the first name or surname changes length.
fn keep_runs(prose: &str, range: &Range<usize>, markers: &[Range<usize>], mut with: String) -> String {
    let first = markers.partition_point(|m| m.start < range.start);
    let mut at = range.start;
    let mut visible = String::new();
    let mut inserts = Vec::new();
    for marker in markers.iter().skip(first).take_while(|m| m.end <= range.end) {
        visible.push_str(prose.get(at..marker.start).expect("markers in source order"));
        inserts.push((visible.len(), prose.get(marker.clone()).expect("valid draft marker")));
        at = marker.end;
    }
    if inserts.is_empty() {
        return with;
    }
    visible.push_str(prose.get(at..range.end).expect("remaining name"));
    // Map all positions before inserting any syntax. A run's own
    // attributes can contain spaces and several markers can touch.
    for (offset, _) in &mut inserts {
        *offset = word_position(&visible, *offset, &with);
    }
    for (offset, marker) in inserts.into_iter().rev() {
        with.insert_str(offset, marker);
    }
    with
}

fn word_position(old: &str, offset: usize, new: &str) -> usize {
    if offset == old.len() {
        return new.len();
    }
    let (before, after) = old.split_at(offset);
    let word = before.matches(char::is_whitespace).count();
    let start = std::iter::once(0)
        .chain(new.match_indices(char::is_whitespace).map(|(i, s)| i + s.len()))
        .nth(word)
        .unwrap_or(new.len());
    let tail = new.get(start..).expect("start of word");
    let len = tail.find(char::is_whitespace).unwrap_or(tail.len());
    if after.starts_with(char::is_whitespace) {
        return start + len;
    }
    let within = before.rsplit(char::is_whitespace).next().unwrap_or_default().chars().count();
    start + tail.char_indices().nth(within).map_or(len, |(i, _)| i.min(len))
}

#[cfg(test)]
mod tests;
