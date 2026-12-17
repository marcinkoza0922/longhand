//! The corkboard and outline look through the same filter. Keep indices in
//! the full manuscript so that moving a card still accounts for hidden ones.

use std::collections::BTreeMap;

use longhand_core::Slug;
use longhand_core::scene::SceneStatus;

use super::{Heading, Line, Manuscript, SceneRow, ThreadMark};

/// Shared for as long as this project is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Planning {
    pub filters: Filters,
    pub highlighted: std::collections::BTreeSet<Slug>,
    /// Keep the scene until the writer leaves the inspector's synopsis field.
    pub editing_synopsis: Option<Slug>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    pub pov: Option<Slug>,
    pub thread: Option<Slug>,
    pub status: Option<SceneStatus>,
    pub missing_synopsis: bool,
    pub custom: BTreeMap<String, super::custom::Condition>,
}

impl Filters {
    pub fn active(&self) -> bool {
        self != &Self::default()
    }

    pub fn matches(&self, scene: &SceneRow) -> bool {
        self.pov.as_ref().is_none_or(|id| Some(id) == scene.meta.pov.as_ref())
            && self.thread.as_ref().is_none_or(|id| scene.threads.iter().any(|t| t.id == *id))
            && self.status.is_none_or(|status| scene.meta.status == status)
            && (!self.missing_synopsis || scene.meta.synopsis.trim().is_empty())
            && self.custom.iter().all(|(id, condition)| {
                scene.answers.get(id).is_some_and(|answer| condition.matches(answer.as_ref()))
            })
    }

    pub fn toggle_thread(&mut self, id: &Slug) {
        self.thread = (self.thread.as_ref() != Some(id)).then(|| id.clone());
    }
}

/// A run of skipped scenes between two matches in the book.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub scenes: usize,
    pub words: usize,
}

impl Manuscript {
    pub fn povs(&self) -> BTreeMap<&Slug, &str> {
        self.scenes.iter().filter_map(|s| Some((s.meta.pov.as_ref()?, s.pov.as_deref()?))).collect()
    }

    pub fn threads(&self) -> BTreeMap<&Slug, &ThreadMark> {
        self.scenes.iter().flat_map(|s| &s.threads).map(|thread| (&thread.id, thread)).collect()
    }

    /// An edit can remove a match. Don't pull the field out from under the
    /// writer while typing, even across autosaves.
    pub fn visible(&self, scene: &SceneRow, editing: Option<&Slug>) -> bool {
        Some(scene.id()) == editing
            || Some(scene.id()) == self.planning.editing_synopsis.as_ref()
            || self.planning.filters.matches(scene)
    }

    /// In manuscript order, with just the headings leading to a match.
    /// A gap spans chapter boundaries. Unplaced scenes have no distance
    /// from one another or from the end of the book.
    pub fn visible_lines(&self, editing: Option<&Slug>) -> Vec<Line> {
        if !self.planning.filters.active() {
            return self.lines.clone();
        }
        let mut lines = Vec::new();
        let mut headings: Vec<&Heading> = Vec::new();
        let mut gap = Gap::default();
        for line in &self.lines {
            match line {
                Line::Heading(heading) => {
                    while headings.last().is_some_and(|h| h.depth >= heading.depth) {
                        headings.pop();
                    }
                    headings.push(heading);
                }
                Line::Scene(ix) => {
                    let Some(scene) = self.scenes.get(*ix) else { continue };
                    if !self.visible(scene, editing) {
                        if !lines.is_empty() && scene.section.is_some() {
                            gap.scenes += 1;
                            gap.words += scene.words;
                        }
                        continue;
                    }
                    if gap.scenes > 0 && scene.section.is_some() {
                        lines.push(Line::Gap(gap));
                    }
                    gap = Gap::default();
                    lines.extend(headings.drain(..).cloned().map(Line::Heading));
                    lines.push(Line::Scene(*ix));
                }
                Line::Gap(_) => {} // Only the result has gaps.
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::model::Pending;
    use longhand_core::Project;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    #[test]
    fn gaps_count_only_the_intervening_prose_across_a_long_book() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("book"), "Book").unwrap();
        let mut pending = Pending::new();
        for part in 0..3 {
            project.create_section(&slug("part"), &format!("Part {part}"), None).unwrap();
            for chapter in part * 4..part * 4 + 4 {
                let section = project.create_chapter(&format!("Section {chapter}")).unwrap();
                for n in chapter * 10..chapter * 10 + 10 {
                    let id = project.create_scene(&section, &format!("Scene {n}")).unwrap();
                    project.save_scene_prose(&id, "One *two* three.").unwrap();
                    if matches!(n, 2 | 5 | 116 | 117 | 119) {
                        let mut meta = project.scene(&id).unwrap().meta().clone();
                        meta.status = SceneStatus::Revised;
                        pending.insert(id.clone(), meta);
                    }
                    if n == 119 {
                        project.place_scene(&id, None).unwrap();
                    }
                }
            }
        }
        let mut book = Manuscript::of(&project, &pending);
        let full = book.lines.clone();
        book.planning.filters.status = Some(SceneStatus::Revised);
        let listed = book
            .visible_lines(None)
            .into_iter()
            .map(|line| match line {
                Line::Heading(h) => h.title,
                Line::Scene(ix) => book.scenes[ix].label.clone(),
                Line::Gap(g) => format!("{} skipped, {} words", g.scenes, g.words),
            })
            .collect::<Vec<_>>();
        assert_eq!(
            listed,
            [
                "Part 0",
                "Section 0",
                "Scene 2",
                "2 skipped, 6 words",
                "Scene 5",
                "110 skipped, 330 words",
                "Part 2",
                "Section 11",
                "Scene 116",
                "Scene 117",
                "Unplaced",
                "Scene 119",
            ]
        );
        book.planning.filters = Filters::default();
        assert_eq!(book.visible_lines(None), full);
    }
}
