//! The corkboard and outline look through the same filter and respect collapsed
//! sections. Keep indices in the full manuscript so moving a card still
//! accounts for hidden ones.

use std::collections::{BTreeMap, HashSet};

use longhand_core::Slug;
use longhand_core::scene::SceneStatus;

use super::{Line, Manuscript, SceneRow, ThreadMark};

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

    /// In manuscript order, hiding descendants of `collapsed` sections when
    /// unfiltered, or showing just the sections leading to matching scenes
    /// when a filter is active.
    pub fn visible_lines(&self, editing: Option<&Slug>, collapsed: &HashSet<Slug>) -> Vec<Line> {
        if !self.planning.filters.active() {
            if collapsed.is_empty() {
                return self.lines.clone();
            }
            let mut out = Vec::with_capacity(self.lines.len());
            let mut hidden_below: Option<usize> = None;
            for line in &self.lines {
                match line {
                    Line::Section(ix) => {
                        let Some(sec) = self.sections.get(*ix) else { continue };
                        if hidden_below.is_some_and(|d| sec.depth > d) {
                            continue;
                        }
                        hidden_below = collapsed.contains(&sec.id).then_some(sec.depth);
                        out.push(Line::Section(*ix));
                    }
                    Line::Scene(ix) => {
                        let Some(scene) = self.scenes.get(*ix) else { continue };
                        if hidden_below.is_some_and(|d| scene.depth > d) {
                            continue;
                        }
                        out.push(Line::Scene(*ix));
                    }
                    Line::Unplaced(heading) => {
                        hidden_below = None;
                        out.push(Line::Unplaced(heading.clone()));
                    }
                    Line::Gap(_) => {}
                }
            }
            return out;
        }
        let mut lines = Vec::new();
        let mut pending_headings: Vec<(usize, Line)> = Vec::new();
        let mut gap = Gap::default();
        for line in &self.lines {
            match line {
                Line::Section(ix) => {
                    let Some(sec) = self.sections.get(*ix) else { continue };
                    while pending_headings.last().is_some_and(|(depth, _)| *depth >= sec.depth) {
                        pending_headings.pop();
                    }
                    pending_headings.push((sec.depth, Line::Section(*ix)));
                }
                Line::Unplaced(heading) => {
                    pending_headings.clear();
                    pending_headings.push((0, Line::Unplaced(heading.clone())));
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
                    lines.extend(pending_headings.drain(..).map(|(_, l)| l));
                    lines.push(Line::Scene(*ix));
                }
                Line::Gap(_) => {}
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
            .visible_lines(None, &HashSet::new())
            .into_iter()
            .map(|line| match line {
                Line::Section(ix) => book.sections[ix].title.clone(),
                Line::Unplaced(h) => h.title,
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
        assert_eq!(book.visible_lines(None, &HashSet::new()), full);
    }

    #[test]
    fn collapsing_hides_descendant_sections_and_scenes() {
        let dir = tempfile::tempdir().unwrap();
        let levels = longhand_core::levels::ProjectPreset::ActChapter.levels();
        let mut project = Project::create_with_levels(dir.path().join("book"), "Book", levels).unwrap();
        let ch = project.structure.sections[0].id.clone();
        let act1 = project.create_section(&slug("act"), "Act 1", None).unwrap();
        project.move_section(&ch, Some(&act1)).unwrap();
        let act2 = project.create_section(&slug("act"), "Act 2", None).unwrap();
        let book = Manuscript::of(&project, &Pending::new());

        let collapsed = HashSet::from([act1]);
        let listed: Vec<String> = book
            .visible_lines(None, &collapsed)
            .into_iter()
            .map(|line| match line {
                Line::Section(ix) => book.sections[ix].title.clone(),
                Line::Scene(ix) => book.scenes[ix].label.clone(),
                Line::Unplaced(h) => h.title,
                Line::Gap(_) => String::new(),
            })
            .collect();
        assert_eq!(listed, ["Act 1", "Act 2"]);
        let _ = act2;
    }
}
