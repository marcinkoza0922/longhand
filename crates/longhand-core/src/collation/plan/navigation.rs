//! Resolve binder intent against the surviving headings and source blocks.

use std::collections::{HashMap, HashSet};

use crate::manuscript::{Book, Item};
use crate::structure::{Opening, Structure};
use crate::Slug;
use super::CollationPlan;

// Explicit visibility wins over both binder hints and temporary joins.
pub(super) fn resolve_breaks(project: &crate::Project, chapters: &mut [crate::collation::CollatedChapter]) {
    for scene in chapters.iter_mut().flat_map(|chapter| &mut chapter.scenes) {
        if project.document(&scene.id).is_some_and(|file| file.meta().visible_break) {
            scene.continue_prev = false;
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Navigation {
    hidden: HashSet<Slug>,
    headings: HashMap<Slug, (Slug, Opening)>,
    blocks: HashMap<Slug, HashMap<usize, (Slug, Opening)>>,
}

impl Navigation {
    pub fn visible(&self, id: &Slug) -> bool {
        !self.hidden.contains(id)
    }

    pub fn heading(&self, id: &Slug) -> Opening {
        self.headings.get(id).map_or_default(|(_, opening)| *opening)
    }

    pub fn heading_source(&self, id: &Slug) -> Option<&Slug> {
        self.headings.get(id).map(|(source, _)| source)
    }

    pub fn block(&self, id: &Slug, offset: usize) -> Opening {
        self.blocks.get(id).and_then(|blocks| blocks.get(&offset)).map_or_default(|(_, opening)| *opening)
    }

    pub fn block_source(&self, id: &Slug, offset: usize) -> Option<&Slug> {
        self.blocks.get(id)?.get(&offset).map(|(source, _)| source)
    }

    pub fn openings(&self) -> impl Iterator<Item = &(Slug, Opening)> {
        self.headings.values().chain(self.blocks.values().flat_map(HashMap::values))
    }
}

impl CollationPlan {
    pub(crate) fn navigation(
        &self,
        structure: &Structure,
        book: &Book,
        boundaries: Vec<(usize, Slug, Slug, usize)>,
    ) -> Navigation {
        let mut output = Navigation::default();
        // docs/spec/interchange.md#io-029 — skipped sections must not
        // consume an opening before the sample reaches its first text.
        let mut seen = HashSet::new();
        let parents = structure.parents();
        let sections = &structure.sections;
        let indices: HashMap<_, _> = sections.iter().enumerate().map(|(i, s)| (&s.id, i)).collect();
        let owners: HashMap<_, _> = sections.iter().enumerate()
            .flat_map(|(i, s)| s.scenes.iter().map(move |id| (id, i))).collect();
        // Consume each ancestor only at its first surviving output. Walking
        // inward to outward gives the closest explicit choice precedence.
        let mut resolve = |mut index: Option<usize>| {
            let mut choice = None;
            while let Some(i) = index {
                if !seen.insert(i) { break; }
                let Some(section) = sections.get(i) else { break };
                if choice.is_none() && !section.opening.is_default() {
                    choice = Some((section.id.clone(), section.opening));
                }
                index = parents.get(i).copied().flatten();
            }
            choice
        };
        let mut sources = boundaries.into_iter().peekable();
        let mut chapter = 0;
        for (_, item) in book.contents() {
            let id = match item {
                Item::Division(d) => &d.id,
                Item::Chapter(c) => &c.id,
            };
            if indices.get(id).and_then(|i| sections.get(*i)).is_some_and(|s| !s.show_in_contents) {
                output.hidden.insert(id.clone());
            }
            let has_heading = match item {
                Item::Division(_) => true,
                Item::Chapter(c) => !c.heading().is_empty(),
            };
            if has_heading && let Some(choice) = resolve(indices.get(id).copied()) {
                output.headings.insert(id.clone(), choice);
            }
            if matches!(item, Item::Chapter(_)) {
                while let Some((_, source, host, offset)) = sources.next_if(|(i, ..)| *i == chapter) {
                    if let Some(choice) = resolve(owners.get(&source).copied()) {
                        output.blocks.entry(host).or_default().insert(offset, choice);
                    }
                }
                chapter += 1;
            }
        }
        output
    }
}
