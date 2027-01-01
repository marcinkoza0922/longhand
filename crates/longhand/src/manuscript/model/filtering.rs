//! Shared criteria and projections for the planning views and thread graph.

use std::collections::{BTreeMap, BTreeSet};

use longhand_core::structure::CollationHint;
use longhand_core::Slug;

use super::super::ItemRef;
use longhand_core::scene::DocumentStatus;

use super::{Line, Manuscript, DocumentRow, SectionRow, ThreadMark};

/// Shared for as long as this project is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Planning {
    pub filters: Filters,
    pub highlighted: BTreeSet<Slug>,
    /// Keep the item until the writer leaves the inspector's synopsis field.
    pub editing_synopsis: Option<ItemRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HintFilter {
    Unassigned,
    Assigned(CollationHint),
}

impl HintFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unassigned => "No hint",
            Self::Assigned(hint) => hint.name(),
        }
    }

    pub fn from_hint(hint: Option<CollationHint>) -> Self {
        hint.map_or(Self::Unassigned, Self::Assigned)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    pub hints: BTreeSet<HintFilter>,
    pub pov: Option<Slug>,
    pub thread: Option<Slug>,
    pub status: Option<DocumentStatus>,
    pub missing_synopsis: bool,
}

// Combine hints by union, then intersect with the other filters. Folder
// context in Outline is separate from matching (`docs/spec/planning.md#plan-007`).
impl Filters {
    fn matches_hint(&self, hint: Option<CollationHint>) -> bool {
        self.hints.is_empty() || self.hints.contains(&HintFilter::from_hint(hint))
    }

    pub fn toggled_hint(&self, hint: HintFilter) -> Self {
        let mut next = self.clone();
        if !next.hints.remove(&hint) {
            next.hints.insert(hint);
        }
        next
    }

    pub fn active(&self) -> bool {
        self != &Self::default()
    }

    pub fn matches(&self, document: &DocumentRow) -> bool {
        self.matches_hint(document.hint)
            && self.pov.as_ref().is_none_or(|id| Some(id) == document.meta.pov.as_ref())
            && self.thread.as_ref().is_none_or(|id| document.threads.iter().any(|t| t.id == *id))
            && self.status.is_none_or(|status| document.meta.status == status)
            && (!self.missing_synopsis || document.meta.synopsis.trim().is_empty())
    }

    pub(in crate::manuscript) fn matches_folder(&self, folder: &SectionRow) -> bool {
        self.pov.is_none() && self.thread.is_none() && self.status.is_none()
            && self.matches_hint(folder.hint)
            && (!self.missing_synopsis || folder.synopsis.trim().is_empty())
    }

    pub fn toggle_thread(&mut self, id: &Slug) {
        self.thread = (self.thread.as_ref() != Some(id)).then(|| id.clone());
    }
}

/// A run of skipped documents between two matches in the book.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub scenes: usize,
    pub words: usize,
}

impl Manuscript {
    pub fn threads(&self) -> BTreeMap<&Slug, &ThreadMark> {
        self.scenes.iter().flat_map(|s| &s.threads).map(|thread| (&thread.id, thread)).collect()
    }

    /// An edit can remove a match. Don't pull the field out from under the
    /// writer while typing, even across autosaves.
    pub fn visible(&self, document: &DocumentRow, editing: Option<&Slug>) -> bool {
        Some(document.id()) == editing
            || matches!(&self.planning.editing_synopsis, Some(ItemRef::Document(id)) if id == document.id())
            || self.planning.filters.matches(document)
    }

    pub fn has_unplaced(&self) -> bool {
        self.lines.iter().any(|line| matches!(line, Line::Unplaced(_)))
    }

    pub fn is_unplaced(&self, item: &ItemRef) -> bool {
        matches!(item, ItemRef::Document(id) if self.document(id).is_some_and(|row| row.document.is_none()))
    }

    pub fn unplaced_lines(&self, editing: Option<&ItemRef>) -> Vec<Line> {
        let editing_document = match editing {
            Some(ItemRef::Document(id)) => Some(id),
            Some(ItemRef::Section(_)) | None => None,
        };
        self.scenes.iter().enumerate()
            .filter(|(_, row)| row.document.is_none() && self.visible(row, editing_document))
            .map(|(ix, _)| Line::Document(ix))
            .collect()
    }

    pub fn match_count(&self, filters: &Filters) -> usize {
        self.sections.iter().filter(|folder| filters.matches_folder(folder)).count()
            + self.scenes.iter().filter(|row| row.document.is_some() && filters.matches(row)).count()
    }

    pub fn filtered_outline(&self, editing: Option<&ItemRef>) -> Vec<Line> {
        self.filtered_lines(editing, true)
    }

    pub fn filtered_cards(&self, editing: Option<&ItemRef>) -> Vec<Line> {
        self.filtered_lines(editing, false)
    }

    /// Defer ancestor rows until a match needs them. Emit a matching folder
    /// once, even when its children also match. Gaps count prose only.
    fn filtered_lines(&self, editing: Option<&ItemRef>, context: bool) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut pending = Vec::new();
        let mut gap = Gap::default();
        let mut seen_document = false;
        for line in &self.lines {
            match line {
                Line::Section(ix) => {
                    let Some(folder) = self.sections.get(*ix) else { continue };
                    while pending.last().is_some_and(|(depth, _)| *depth >= folder.depth) {
                        pending.pop();
                    }
                    let editing_folder = matches!(editing, Some(ItemRef::Section(id)) if *id == folder.id);
                    let inspecting = matches!(&self.planning.editing_synopsis, Some(ItemRef::Section(id)) if *id == folder.id);
                    if editing_folder || inspecting || self.planning.filters.matches_folder(folder) {
                        lines.extend(pending.drain(..).map(|(_, line)| line));
                        lines.push(line.clone());
                    } else if context {
                        pending.push((folder.depth, line.clone()));
                    }
                }
                Line::Document(ix) => {
                    let Some(row) = self.scenes.get(*ix) else { continue };
                    let editing_document = match editing {
                        Some(ItemRef::Document(id)) => Some(id),
                        Some(ItemRef::Section(_)) | None => None,
                    };
                    if !self.visible(row, editing_document) {
                        if seen_document {
                            gap.scenes += 1;
                            gap.words += row.words;
                        }
                        continue;
                    }
                    if gap.scenes > 0 {
                        lines.push(Line::Gap(gap));
                    }
                    gap = Gap::default();
                    seen_document = true;
                    lines.extend(pending.drain(..).map(|(_, line)| line));
                    lines.push(line.clone());
                }
                Line::Unplaced(_) => break,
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
    fn hints_and_missing_synopses_match_only_each_items_own_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = crate::manuscript::model::tests::mixed_tree(&dir.path().join("novel"));
        project.set_section_synopsis(&slug("b"), "A turn").unwrap();
        let mut book = Manuscript::of(&project, &Pending::new());
        let filters = &mut book.planning.filters;
        filters.hints.insert(HintFilter::Assigned(CollationHint::Scene));
        filters.missing_synopsis = true;
        let editing = ItemRef::Section(slug("b"));
        let items = |lines: Vec<Line>| lines.iter().filter_map(|line| book.line_item(line)).collect::<Vec<_>>();
        let q = ItemRef::Document(slug("q"));
        assert_eq!(items(book.filtered_cards(None)), std::slice::from_ref(&q));
        assert_eq!(items(book.filtered_cards(Some(&editing))), [editing.clone(), q.clone()]);
        assert_eq!(items(book.filtered_outline(Some(&editing))), [ItemRef::Section(slug("a")), editing, q]);
        book.planning.filters.missing_synopsis = false;
        book.planning.filters.status = Some(DocumentStatus::Draft);
        assert_eq!(book.match_count(&book.planning.filters), 1);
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
                    let id = project.append_document(&section, &format!("Scene {n}")).unwrap();
                    project.save_document_prose(&id, "One *two* three.").unwrap();
                    if matches!(n, 2 | 5 | 116 | 117 | 119) {
                        let mut meta = project.document(&id).unwrap().meta().clone();
                        meta.status = DocumentStatus::Revised;
                        pending.insert(id.clone(), meta);
                    }
                    if n == 119 {
                        project.place_document(&id, None).unwrap();
                    }
                }
            }
        }
        let mut book = Manuscript::of(&project, &pending);

        book.planning.filters.status = Some(DocumentStatus::Revised);
        let listed = book
            .filtered_outline(None)
            .into_iter()
            .map(|line| match line {
                Line::Section(ix) => book.sections[ix].title.clone(),
                Line::Unplaced(h) => h.title,
                Line::Document(ix) => book.scenes[ix].label.clone(),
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

            ]
        );
        assert_eq!(book.unplaced_lines(None).len(), 1);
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


        let listed: Vec<String> = book
            .outline_lines(&Default::default())
            .into_iter()
            .map(|line| match line {
                Line::Section(ix) => book.sections[ix].title.clone(),
                Line::Document(ix) => book.scenes[ix].label.clone(),
                Line::Unplaced(h) => h.title,
                Line::Gap(_) => String::new(),
            })
            .collect();
        assert_eq!(listed, ["Act 1", "Act 2"]);
        let _ = act2;
    }
}
