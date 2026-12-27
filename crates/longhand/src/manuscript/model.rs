//! What the Manuscript document's views show, worked out from the project
//! without GPUI: the sections and scenes in reading order, breadcrumbs for
//! navigating up/down levels, and what each card or outline row shows.

use std::collections::{BTreeMap, HashMap};

use longhand_core::scene::SceneMeta;
use longhand_core::story::{Calendars, Span};
use longhand_core::{Project, Slug};

mod filtering;
mod signals;
pub use filtering::{Filters, Gap, Planning};
use signals::Reader;
pub use signals::SceneSignals;

/// Scene metadata typed but not written yet, by scene.
pub type Pending = BTreeMap<Slug, SceneMeta>;

/// A thread a scene belongs to, itself or through an event shown in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadMark {
    pub id: Slug,
    pub title: String,
    /// The thread's `color` key, and its index among the threads, which says
    /// its color when it has none.
    pub color: Option<String>,
    pub index: usize,
}

/// When a scene happens, as the views say it.
#[derive(Debug, Clone, PartialEq)]
pub enum When {
    Undated,
    /// Its own time, in the novel's calendar.
    Own(String, Span),
    /// It has none, and the events shown in it do.
    FromEvents(String, Span),
    /// Why its time doesn't resolve.
    Wrong(String),
}

impl When {
    pub fn span(&self) -> Option<&Span> {
        match self {
            Self::Own(_, span) | Self::FromEvents(_, span) => Some(span),
            Self::Undated | Self::Wrong(_) => None,
        }
    }
}

/// One step in the scope breadcrumb path (`None` = Project root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    pub section: Option<Slug>,
    pub title: String,
}

/// A direct child level that can be added inside a container: `(id, name, is_leaf)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildLevel {
    pub id: Slug,
    pub name: String,
    pub is_leaf: bool,
}

/// One card-level choice on the corkboard (`Some(level)` for a container level
/// like Parts or Chapters; `None` for the leaf Scene level).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardLevel {
    pub level: Option<Slug>,
    pub plural: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneRow {
    pub meta: SceneMeta,
    /// Binder identity, distinct from the scene and its display section.
    pub document: Option<Slug>,
    pub parent: Option<Slug>,
    pub excluded: bool,
    /// The title or its opening words, never copied into editable metadata.
    pub label: String,
    /// Short plain-text excerpt of the opening prose, for cards without a synopsis.
    pub opening: String,
    pub words: usize,
    /// 1-based position within its enclosing section (or among unplaced scenes).
    pub index_in_section: usize,
    /// The enclosing container section it is in; its own item for a root document, none if unplaced.
    pub section: Option<Slug>,
    /// Depth relative to the current scope (0 = direct child of scope).
    pub depth: usize,
    /// That section's title, or "Unplaced".
    pub chapter: String,
    pub pov: Option<String>,
    /// Stable palette slot for the POV character across the board.
    pub pov_index: Option<usize>,
    /// Resolved Codex location name, if set.
    pub location: Option<String>,
    /// Effective author (own override, else inherited).
    pub author: String,
    pub when: When,
    pub threads: Vec<ThreadMark>,
    pub signals: SceneSignals,
}

impl SceneRow {
    pub fn id(&self) -> &Slug {
        &self.meta.id
    }

    /// The words against the goal, from 0 to 1, if it has one.
    pub fn progress(&self) -> Option<f32> {
        use longhand_core::num::LossyFrom as _;
        let goal = usize::try_from(self.meta.goal_words?).ok().filter(|goal| *goal > 0)?;
        Some((f32::lossy_from(self.words) / f32::lossy_from(goal)).min(1.))
    }
}

/// A container section (Act, Part, Chapter, Book…) shown as a first-class row
/// or card in Outline and Corkboard.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionRow {
    pub number: usize,
    pub id: Slug,
    pub level: Slug,
    pub level_name: String,
    pub parent: Option<Slug>,
    pub title: String,
    pub synopsis: String,
    pub excluded: bool,
    pub draft_words: usize,
    /// Depth relative to the current scope (0 = direct child of scope).
    pub depth: usize,
    /// Words in it and in everything inside it.
    pub words: usize,
    /// How many direct scenes it holds (via leaf child sections or legacy direct list).
    pub scenes: usize,
    /// Total direct children (child container sections + direct scenes).
    pub child_count: usize,
    /// Human summary of direct children, e.g. "3 chapters", "2 scenes", "Empty".
    pub child_summary: String,
    /// Whether scenes can be placed directly in it.
    pub holds_scenes: bool,
    /// Direct child levels allowed inside this section.
    pub child_levels: Vec<ChildLevel>,
    /// Threads tagged directly on this section (inherited by child scenes).
    pub threads: Vec<ThreadMark>,
}

/// A synthetic heading, used for "Unplaced".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub title: String,
    pub words: usize,
    pub scenes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// An index in [`Manuscript::sections`].
    Section(usize),
    /// The "Unplaced" divider at Project root.
    Unplaced(Heading),
    Gap(Gap),
    /// An index in [`Manuscript::scenes`].
    Scene(usize),
}

/// The manuscript (or one container section of it) in reading order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manuscript {
    /// Reading order and word offsets for links across scope boundaries.
    pub(super) word_positions: HashMap<Slug, (usize, usize, usize)>,
    pub scope_id: Option<Slug>,
    pub summary: String,
    pub breadcrumbs: Vec<Crumb>,
    pub scope_child_levels: Vec<ChildLevel>,
    /// Available corkboard card levels in this scope, from highest container down to scenes.
    pub board_levels: Vec<BoardLevel>,
    pub lines: Vec<Line>,
    /// Direct binder children in mixed order, before the unplaced divider.
    pub contents: Vec<Line>,
    pub sections: Vec<SectionRow>,
    pub scenes: Vec<SceneRow>,
    /// The novel's calendars, to read a date as it's typed.
    pub calendars: Calendars,
    pub planning: Planning,
    /// Project-wide POV choices (characters / entities) for inline pickers & menus.
    pub pov_choices: Vec<(Slug, String)>,
    /// All threads in the project, for inline pickers, context menus & grouping.
    pub all_threads: Vec<ThreadMark>,
    /// All sections in the project that can hold scenes, for "Move to…" menus.
    pub chapter_targets: Vec<(Slug, String)>,
}

impl Manuscript {
    #[cfg(test)]
    pub fn of(project: &Project, pending: &Pending) -> Self {
        Self::in_section(project, pending, None)
    }

    pub fn in_section(project: &Project, pending: &Pending, section: Option<&Slug>) -> Self {
        let structure = &project.structure;
        let levels = project.levels();
        let range = section.map_or(0..structure.sections.len(), |id| structure.subtree(id).unwrap_or_default());
        let scope_sec = section.and_then(|id| structure.section(id));
        let mut breadcrumbs = vec![Crumb { section: None, title: "Project".to_owned() }];
        if let Some(id) = section {
            for ancestor in structure.ancestors(id) {
                breadcrumbs.push(Crumb { section: Some(ancestor.id.clone()), title: ancestor.title.clone() });
            }
            if let Some(sec) = scope_sec {
                breadcrumbs.push(Crumb { section: Some(sec.id.clone()), title: sec.title.clone() });
            }
        }
        use longhand_core::structure::SectionRole;
        let child_levels_of = |outer: SectionRole| -> Vec<ChildLevel> {
            outer.additions().map(|(role, is_leaf, name)| ChildLevel {
                id: role.field_id(is_leaf), name: name.to_owned(), is_leaf,
            }).collect()
        };
        let root = project.root_role();
        let scope_child_levels = child_levels_of(project.parent_role(section));
        let pov_choices = signals::pov_choices(project);
        let all_threads = signals::all_threads(project);
        let chapter_targets = signals::chapter_targets(project);
        let mut this = Self {
            scope_id: section.cloned(),
            breadcrumbs,
            scope_child_levels,
            calendars: project.calendars().clone(),
            pov_choices: pov_choices.clone(),
            all_threads,
            chapter_targets,
            ..Self::default()
        };
        let mut end = 0;
        for (ix, id) in structure.scenes().enumerate() {
            let start = end;
            end += project.scene_word_count(id);
            this.word_positions.insert(id.clone(), (ix, start, end));
        }
        let mut numbers = HashMap::new();
        let reader = Reader::new(project, pending, &pov_choices);
        let mut section_scene_counts: HashMap<Option<Slug>, usize> = HashMap::new();
        let parents = structure.parents();
        let n_secs = structure.sections.len();
        let mut depths: Vec<usize> = Vec::with_capacity(parents.len());
        let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); n_secs];
        let mut boundaries = Vec::with_capacity(n_secs);
        let mut section_threads: Vec<Vec<Slug>> = Vec::with_capacity(n_secs);
        for (ix, (&parent, sec)) in parents.iter().zip(&structure.sections).enumerate() {
            let depth = parent.and_then(|p| depths.get(p)).map_or(0, |d| d + 1);
            depths.push(depth);
            let role = sec.role(levels);
            boundaries.push(if role == SectionRole::Plain {
                parent.and_then(|p| boundaries.get(p).copied()).unwrap_or(root)
            } else { role });
            if let Some(p) = parent
                && let Some(list) = children_of.get_mut(p)
            {
                list.push(ix);
            }
            let mut inherited = parent.and_then(|p| section_threads.get(p)).cloned().unwrap_or_default();
            for id in &sec.threads {
                if !inherited.contains(id) {
                    inherited.push(id.clone());
                }
            }
            section_threads.push(inherited);
        }
        let excluded = structure.excluded_mask();
        let mut draft_words = vec![0usize; n_secs];
        let mut section_words = vec![0usize; n_secs];
        for (ix, (sec, &parent)) in structure.sections.iter().zip(&parents).enumerate().rev() {
            let own: usize = sec.scenes.iter().map(|id| project.scene_word_count(id)).sum();
            let total = section_words.get(ix).copied().unwrap_or(0) + own;
            if !excluded.get(ix).copied().unwrap_or_default()
                && let Some(slot) = draft_words.get_mut(ix)
            {
                *slot += own;
                let draft = *slot;
                if let Some(p) = parent && let Some(outer) = draft_words.get_mut(p) {
                    *outer += draft;
                }
            }
            if let Some(slot) = section_words.get_mut(ix) {
                *slot = total;
            }
            if let Some(p) = parent
                && let Some(slot) = section_words.get_mut(p)
            {
                *slot += total;
            }
        }
        let base_depth = section
            .and_then(|id| structure.section_index(id))
            .and_then(|ix| depths.get(ix).copied())
            .map(|d| d + 1)
            .unwrap_or(0);
        for (abs_ix, (sec, abs_depth)) in
            structure.sections.iter().zip(depths.iter().copied()).enumerate().skip(range.start).take(range.len())
        {
            let is_excluded = excluded.get(abs_ix).copied().unwrap_or_default();
            let placed = |mut row: SceneRow| {
                row.document = Some(sec.id.clone());
                row.parent = parents.get(abs_ix).copied().flatten()
                    .and_then(|ix| structure.sections.get(ix)).map(|parent| parent.id.clone());
                row.excluded = is_excluded;
                row
            };
            // The scoped container itself is the header/breadcrumb, not a row inside itself.
            if section == Some(&sec.id) {
                let sec_threads = section_threads.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
                for id in &sec.scenes {
                    let count = section_scene_counts.entry(Some(sec.id.clone())).or_default();
                    *count += 1;
                    this.push_scene(reader.scene(id, Some(sec), sec_threads, 0, *count).map(placed));
                }
                continue;
            }
            let rel_depth = abs_depth.saturating_sub(base_depth);
            if sec.is_file(levels) {
                let parent_ix = parents.get(abs_ix).copied().flatten();
                let parent = parent_ix.and_then(|p| structure.sections.get(p));
                let sec_threads = section_threads.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
                for id in &sec.scenes {
                    let count = section_scene_counts.entry(parent.map(|p| p.id.clone())).or_default();
                    *count += 1;
                    this.push_scene(reader.scene(id, parent.or(Some(sec)), sec_threads, rel_depth, *count).map(placed));
                }
                continue;
            }
            let direct = children_of.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
            let direct_containers = direct
                .iter()
                .filter_map(|ix| structure.sections.get(*ix))
                .filter(|s| !s.is_file(levels))
                .count();
            let direct_scenes = direct
                .iter()
                .filter_map(|ix| structure.sections.get(*ix))
                .filter(|s| s.is_file(levels))
                .map(|s| s.scenes.len())
                .sum::<usize>()
                + sec.scenes.len();
            let child_count = direct_containers + direct_scenes;
            let child_levels = child_levels_of(boundaries.get(abs_ix).copied().unwrap_or(SectionRole::Plain));
            let child_summary = signals::summarize_children(project, direct, direct_containers, direct_scenes);
            let sec_ix = this.sections.len();
            let number = numbers.entry(&sec.level).or_insert(0);
            *number += 1;
            this.sections.push(SectionRow {
                number: *number,
                id: sec.id.clone(),
                level: sec.level.clone(),
                level_name: project.level_name(sec),
                parent: sec.parent.clone(),
                title: sec.title.clone(),
                synopsis: sec.synopsis.clone(),
                excluded: is_excluded,
                draft_words: draft_words.get(abs_ix).copied().unwrap_or_default(),
                depth: rel_depth,
                words: section_words.get(abs_ix).copied().unwrap_or(0),
                scenes: direct_scenes,
                child_count,
                child_summary,
                holds_scenes: direct_scenes > 0 || direct_containers == 0,
                child_levels,
                threads: reader.thread_marks(&sec.threads),
            });
            this.lines.push(Line::Section(sec_ix));
            let sec_threads = section_threads.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
            for id in &sec.scenes {
                let count = section_scene_counts.entry(Some(sec.id.clone())).or_default();
                *count += 1;
                this.push_scene(reader.scene(id, Some(sec), sec_threads, rel_depth + 1, *count).map(placed));
            }
        }
        if section.is_none() {
            let unplaced = project.unplaced_scenes();
            if !unplaced.is_empty() {
                this.lines.push(Line::Unplaced(Heading {
                    title: "Unplaced".to_owned(),
                    words: unplaced.iter().map(|id| project.scene_word_count(id)).sum(),
                    scenes: unplaced.len(),
                }));
                for (ix, id) in unplaced.iter().enumerate() {
                    this.push_scene(reader.scene(id, None, &[], 0, ix + 1));
                }
            }
        }
        let mut board_levels: Vec<BoardLevel> = levels
            .field_types()
            .filter(|l| this.sections.iter().any(|s| s.level == l.id))
            .map(|l| BoardLevel { level: Some(l.id.clone()), plural: longhand_core::levels::plural(&l.name) })
            .collect();
        // Show the outer folders first, including roles absent from legacy presets.
        board_levels.sort_by_key(|choice| {
            this.sections.iter().filter(|s| Some(&s.level) == choice.level.as_ref()).map(|s| s.depth).min()
        });
        board_levels.push(BoardLevel { level: None, plural: longhand_core::levels::plural(&levels.lowest().name) });
        let mut counts = levels
            .field_types()
            .filter_map(|l| {
                let count = this.sections.iter().filter(|s| s.level == l.id).count();
                (count > 0).then(|| l.count(count))
            })
            .collect::<Vec<_>>();
        counts.push(levels.lowest().count(this.scenes.len()));
        this.summary = counts.join(" · ");
        this.board_levels = board_levels;
        this.contents = this.direct_lines().cloned().collect();
        this
    }

    fn push_scene(&mut self, scene: Option<SceneRow>) {
        if let Some(scene) = scene {
            self.lines.push(Line::Scene(self.scenes.len()));
            self.scenes.push(scene);
        }
    }

    fn direct_lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().take_while(|line| !matches!(line, Line::Unplaced(_))).filter(|line| match line {
            Line::Section(ix) => self.sections.get(*ix).is_some_and(|row| row.depth == 0),
            Line::Scene(ix) => self.scenes.get(*ix).is_some_and(|row| row.depth == 0),
            Line::Gap(_) | Line::Unplaced(_) => false,
        })
    }

    pub fn scene(&self, id: &Slug) -> Option<&SceneRow> {
        self.scenes.iter().find(|scene| scene.id() == id)
    }

    pub fn position(&self, id: &Slug) -> Option<usize> {
        self.scenes.iter().position(|scene| scene.id() == id)
    }

    pub fn section(&self, id: &Slug) -> Option<&SectionRow> {
        self.sections.iter().find(|sec| &sec.id == id)
    }

    pub fn section_position(&self, id: &Slug) -> Option<usize> {
        self.sections.iter().position(|sec| &sec.id == id)
    }

    /// The immediate parent breadcrumb when scoped inside a section.
    pub fn parent_crumb(&self) -> Option<&Crumb> {
        (self.breadcrumbs.len() >= 2).then(|| self.breadcrumbs.get(self.breadcrumbs.len() - 2)).flatten()
    }

    /// Ancestor section IDs within the current scope for `item` (used to expand
    /// collapsed sections when revealing a newly created item).
    pub fn ancestors_of(&self, item: &super::ItemRef) -> Vec<Slug> {
        let mut parent = match item {
            super::ItemRef::Scene(id) => self.scene(id).and_then(|s| s.section.clone()),
            super::ItemRef::Section(id) => self.section(id).and_then(|s| s.parent.clone()),
        };
        let mut out = Vec::new();
        while let Some(id) = parent {
            let Some(sec) = self.section(&id) else { break };
            out.push(sec.id.clone());
            parent = sec.parent.clone();
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests;
