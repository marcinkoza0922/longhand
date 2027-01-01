//! Compare a returned Word document with a recorded submission and the
//! writer's live documents. Building the preview never writes to the project.

mod align;
mod compare;
mod matching;
mod reader;
mod source;
#[cfg(test)]
mod tests;
mod write;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::PathBuf;

use crate::annotation::{Anchor, Annotation};
use crate::manuscript::sample::{Paragraph, body_paragraphs};
use crate::vcs::snapshot::{Snapshot, submission};
use crate::{Error, Project, Result, Slug};

/// A copy for the background worker. An open pane can supply newer text.
pub struct Current {
    root: PathBuf,
    draft: Snapshot,
    scenes: BTreeMap<Slug, Scene>,
    known: BTreeSet<String>,
}

struct Scene {
    label: String,
    prose: String,
    paragraphs: Vec<Paragraph>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Edit,
    Comment,
    Ambiguous,
    Conflict,
    Unmatched,
    AlreadyApplied,
    Imported,
}

pub struct Comparison {
    pub items: Vec<Item>,
    pub warnings: BTreeSet<&'static str>,
    pub draft: Snapshot,
    record: submission::Record,
    scenes: BTreeMap<Slug, Scene>,
    fingerprint: String,
}

pub struct Item {
    pub group: Group,
    pub author: String,
    pub date: String,
    pub sent: String,
    pub returned: String,
    pub current: String,
    pub detail: String,
    pub comment: Option<String>,
    pub places: Vec<Place>,
    key: String,
}

/// Only a place verified against the preview can be selected. An edit
/// carries the exact replacement in the editor's source representation.
#[derive(Clone)]
pub struct Place {
    pub label: String,
    pub context: String,
    scene: Slug,
    range: Range<usize>,
    replacement: Option<String>,
}

impl Place {
    /// Current paragraph to show alongside the candidate's marked context.
    pub fn current<'a>(&self, comparison: &'a Comparison) -> Option<&'a str> {
        let scene = comparison.scenes.get(&self.scene)?;
        let p =
            scene.paragraphs.iter().find(|p| p.source.start <= self.range.start && p.source.end >= self.range.end)?;
        Some(&p.text)
    }
}

fn identity(note: &Annotation) -> Option<&str> {
    note.extra.get("returned")?.get("item")?.as_str()
}

fn imported(project: &Project) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for (id, _) in project.documents() {
        for (note, _) in project.annotations(id).iter() {
            if let Some(key) = identity(note) {
                keys.insert(key.to_owned());
            }
        }
    }
    keys
}

impl Current {
    pub fn capture(project: &Project, draft: Snapshot) -> Result<Self> {
        let summary = draft
            .submission
            .as_ref()
            .filter(|s| s.format == "docx")
            .ok_or_else(|| Error::Invalid("Choose a recorded DOCX export.".into()))?;
        project.book_section(summary.manuscript.as_ref())?;
        let mut scenes = BTreeMap::new();
        for section in &project.structure.sections {
            if project.manuscript_of(&section.id).map(|s| &s.id) != summary.manuscript.as_ref() {
                continue;
            }
            for id in &section.scenes {
                let Some(document) = project.document(id) else { continue };
                let label = format!("{} · {} ({id})", section.title, document.meta().title);
                scenes.insert(id.clone(), Scene { label, prose: document.prose().to_owned(), paragraphs: Vec::new() });
            }
        }
        Ok(Self { root: project.root().to_owned(), draft, scenes, known: imported(project) })
    }

    pub fn live(&mut self, document: &Slug, text: String) {
        if let Some(s) = self.scenes.get_mut(document) {
            s.prose = text;
        }
    }

    pub fn compare(mut self, bytes: &[u8]) -> Result<Comparison> {
        let record = submission::baseline(&self.root, &self.draft)?;
        let mut document = reader::read(bytes)?;
        for scene in self.scenes.values_mut() {
            scene.paragraphs = body_paragraphs(&scene.prose);
        }
        let mut items = compare::items(&record, &self.scenes, &mut document);
        for item in &mut items {
            if self.known.contains(&item.key) {
                item.group = Group::Imported;
                item.places.clear();
            }
        }
        items.sort_by_key(|item| item.group);
        Ok(Comparison {
            items,
            warnings: document.warnings,
            draft: self.draft,
            record,
            scenes: self.scenes,
            fingerprint: submission::fingerprint(bytes),
        })
    }
}

impl Comparison {
    pub fn fingerprint(&self) -> &str { &self.fingerprint }

    /// The selection or any current paragraph can receive a comment,
    /// including one with no anchor in the DOCX.
    pub fn selection(&self, id: &Slug, range: Range<usize>) -> Option<Place> {
        let scene = self.scenes.get(id)?;
        let quote = scene.prose.get(range.clone())?;
        if quote.trim().is_empty() {
            return None;
        }
        Some(Place {
            label: format!("Selection · {}", scene.label),
            context: quote.into(),
            scene: id.clone(),
            range,
            replacement: None,
        })
    }

    pub fn paragraphs(&self) -> Vec<Place> {
        self.scenes
            .iter()
            .flat_map(|(id, scene)| {
                scene.paragraphs.iter().enumerate().filter(|(_, p)| !p.text.trim().is_empty()).map(|(i, p)| Place {
                    label: format!("{} · ¶{}", scene.label, i + 1),
                    context: p.text.clone(),
                    scene: id.clone(),
                    range: p.source.clone(),
                    replacement: None,
                })
            })
            .collect()
    }

    pub fn place_comment(&mut self, index: usize, place: Place) -> bool {
        let Some(item) = self.items.get_mut(index) else { return false };
        if item.comment.is_none() || item.group == Group::Imported || place.replacement.is_some() {
            return false;
        }
        item.current.clone_from(&place.context);
        item.places = vec![place];
        // Keep the original grouping and indices while other choices exist.
        item.detail = "Comment placed manually".into();
        true
    }
}
