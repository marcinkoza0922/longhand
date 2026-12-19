//! What the Manuscript document's views show, worked out from the project
//! without GPUI: the sections and scenes in reading order, breadcrumbs for
//! navigating up/down levels, and what each card or outline row shows.

use std::collections::{BTreeMap, HashMap};

use longhand_core::scene::SceneMeta;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::Timeline;
use longhand_core::story::{Calendars, Event, Span, Thread};
use longhand_core::{Project, Slug};

pub mod custom;
mod filtering;
pub use filtering::{Filters, Gap, Planning};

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

#[derive(Debug, Clone, PartialEq)]
pub struct SceneRow {
    pub meta: SceneMeta,
    /// The title or its opening words, never copied into editable metadata.
    pub label: String,
    pub words: usize,
    /// The enclosing container section it is in; none if unplaced or top-level.
    pub section: Option<Slug>,
    /// Depth relative to the current scope (0 = direct child of scope).
    pub depth: usize,
    /// That section's title, or "Unplaced".
    pub chapter: String,
    pub pov: Option<String>,
    pub when: When,
    pub threads: Vec<ThreadMark>,
    pub answers: custom::Answers,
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
    pub id: Slug,
    pub level: Slug,
    pub level_name: String,
    pub parent: Option<Slug>,
    pub title: String,
    pub synopsis: String,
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
    /// Key, label and displayed answer for each of this level's custom fields.
    pub details: Vec<(String, String, String)>,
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
    pub scope_id: Option<Slug>,
    pub scope: Option<String>,
    pub breadcrumbs: Vec<Crumb>,
    pub scope_child_levels: Vec<ChildLevel>,
    pub lines: Vec<Line>,
    pub sections: Vec<SectionRow>,
    pub scenes: Vec<SceneRow>,
    /// The novel's calendars, to read a date as it's typed.
    pub calendars: Calendars,
    pub planning: Planning,
    pub fields: Vec<custom::Question>,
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
        let scope = match scope_sec {
            Some(sec) => Some(sec.title.clone()),
            None if levels.manuscript().is_some() => Some("Project".to_owned()),
            None => None,
        };
        let mut breadcrumbs = vec![Crumb { section: None, title: "Project".to_owned() }];
        if let Some(id) = section {
            for ancestor in structure.ancestors(id) {
                breadcrumbs.push(Crumb { section: Some(ancestor.id.clone()), title: ancestor.title.clone() });
            }
            if let Some(sec) = scope_sec {
                breadcrumbs.push(Crumb { section: Some(sec.id.clone()), title: sec.title.clone() });
            }
        }
        let child_levels_of = |parent_level: Option<&Slug>| -> Vec<ChildLevel> {
            levels
                .children(parent_level)
                .into_iter()
                .map(|l| ChildLevel { id: l.id.clone(), name: l.name.clone(), is_leaf: levels.is_leaf(&l.id) })
                .collect()
        };
        let scope_child_levels = child_levels_of(scope_sec.map(|s| &s.level));
        let mut this = Self {
            scope_id: section.cloned(),
            scope,
            breadcrumbs,
            scope_child_levels,
            calendars: project.calendars().clone(),
            ..Self::default()
        };
        let fields = &project.manifest.manuscript.fields;
        this.fields = fields.iter().map(|f| custom::Question::new(project, f)).collect();
        let reader = Reader::new(project, pending);
        let parents = structure.parents();
        let n_secs = structure.sections.len();
        let mut depths: Vec<usize> = Vec::with_capacity(parents.len());
        let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); n_secs];
        let mut section_threads: Vec<Vec<Slug>> = Vec::with_capacity(n_secs);
        for (ix, (&parent, sec)) in parents.iter().zip(&structure.sections).enumerate() {
            let depth = parent.and_then(|p| depths.get(p)).map_or(0, |d| d + 1);
            depths.push(depth);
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
        let mut section_words = vec![0usize; n_secs];
        for (ix, (sec, &parent)) in structure.sections.iter().zip(&parents).enumerate().rev() {
            let own: usize = sec.scenes.iter().map(|id| project.scene_word_count(id)).sum();
            let total = section_words.get(ix).copied().unwrap_or(0) + own;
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
            // The scoped container itself is the header/breadcrumb, not a row inside itself.
            if section == Some(&sec.id) {
                let sec_threads = section_threads.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
                for id in &sec.scenes {
                    this.push_scene(reader.scene(id, Some(sec), sec_threads, 0));
                }
                continue;
            }
            let rel_depth = abs_depth.saturating_sub(base_depth);
            if levels.is_leaf(&sec.level) {
                let parent_ix = parents.get(abs_ix).copied().flatten();
                let parent = parent_ix.and_then(|p| structure.sections.get(p));
                let sec_threads = parent_ix.and_then(|p| section_threads.get(p)).map(Vec::as_slice).unwrap_or_default();
                for id in &sec.scenes {
                    this.push_scene(reader.scene(id, parent, sec_threads, rel_depth));
                }
                continue;
            }
            let direct = children_of.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
            let direct_containers = direct
                .iter()
                .filter_map(|ix| structure.sections.get(*ix))
                .filter(|s| !levels.is_leaf(&s.level))
                .count();
            let direct_scenes = direct
                .iter()
                .filter_map(|ix| structure.sections.get(*ix))
                .filter(|s| levels.is_leaf(&s.level))
                .map(|s| s.scenes.len())
                .sum::<usize>()
                + sec.scenes.len();
            let child_count = direct_containers + direct_scenes;
            let child_levels = child_levels_of(Some(&sec.level));
            let child_summary = summarize_children(direct_containers, direct_scenes, &child_levels);
            let sec_ix = this.sections.len();
            this.sections.push(SectionRow {
                id: sec.id.clone(),
                level: sec.level.clone(),
                level_name: project.level_name(sec),
                parent: sec.parent.clone(),
                title: sec.title.clone(),
                synopsis: sec.synopsis.clone(),
                depth: rel_depth,
                words: section_words.get(abs_ix).copied().unwrap_or(0),
                scenes: direct_scenes,
                child_count,
                child_summary,
                holds_scenes: levels.has_leaf_child(&sec.level),
                child_levels,
                threads: reader.thread_marks(&sec.threads),
                details: fields
                    .iter()
                    .filter(|f| f.on_level(&sec.level))
                    .map(|f| {
                        let display = sec.custom.get(&f.key).map_or_else(|| "—".into(), |v| f.display(project, v));
                        (f.key.clone(), f.name.clone(), display)
                    })
                    .collect(),
            });
            this.lines.push(Line::Section(sec_ix));
            let sec_threads = section_threads.get(abs_ix).map(Vec::as_slice).unwrap_or_default();
            for id in &sec.scenes {
                this.push_scene(reader.scene(id, Some(sec), sec_threads, rel_depth + 1));
            }
        }
        if section.is_some() {
            return this;
        }
        let unplaced = project.unplaced_scenes();
        if !unplaced.is_empty() {
            this.lines.push(Line::Unplaced(Heading {
                title: "Unplaced".to_owned(),
                words: unplaced.iter().map(|id| project.scene_word_count(id)).sum(),
                scenes: unplaced.len(),
            }));
            for id in &unplaced {
                this.push_scene(reader.scene(id, None, &[], 0));
            }
        }
        this
    }

    fn push_scene(&mut self, scene: Option<SceneRow>) {
        if let Some(scene) = scene {
            self.lines.push(Line::Scene(self.scenes.len()));
            self.scenes.push(scene);
        }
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

fn summarize_children(containers: usize, scenes: usize, child_levels: &[ChildLevel]) -> String {
    let total = containers + scenes;
    if total == 0 {
        return "Empty".to_owned();
    }
    let container_name = child_levels.iter().find(|c| !c.is_leaf).map(|c| c.name.to_lowercase());
    let leaf_name = child_levels.iter().find(|c| c.is_leaf).map(|c| c.name.to_lowercase());
    let mut parts = Vec::new();
    if containers > 0 {
        let word = container_name.as_deref().unwrap_or("section");
        let label = if containers == 1 { word.to_owned() } else { longhand_core::levels::plural(word) };
        parts.push(format!("{containers} {label}"));
    }
    if scenes > 0 {
        let word = leaf_name.as_deref().unwrap_or("scene");
        let label = if scenes == 1 { word.to_owned() } else { longhand_core::levels::plural(word) };
        parts.push(format!("{scenes} {label}"));
    }
    parts.join(", ")
}

/// What is looked up for every scene, worked out once.
struct Reader<'a> {
    project: &'a Project,
    pending: &'a Pending,
    timeline: Timeline,
    /// The events shown in each scene.
    shown: HashMap<&'a Slug, Vec<&'a Event>>,
}

impl<'a> Reader<'a> {
    fn new(project: &'a Project, pending: &'a Pending) -> Self {
        let mut shown: HashMap<&Slug, Vec<&Event>> = HashMap::new();
        for event in project.records::<Event>().values() {
            for scene in &event.depicted_in {
                shown.entry(scene).or_default().push(event);
            }
        }
        Self { project, pending, timeline: project.timeline(), shown }
    }

    fn scene(
        &self,
        id: &Slug,
        section: Option<&longhand_core::structure::Section>,
        section_threads: &[Slug],
        depth: usize,
    ) -> Option<SceneRow> {
        let scene = self.project.scene(id)?;
        let saved = scene.meta();
        let meta = self.pending.get(id).unwrap_or(saved).clone();
        let events = self.shown.get(id).map(Vec::as_slice).unwrap_or_default();
        let pov = meta
            .pov
            .as_ref()
            .map(|id| self.project.entity(id).map_or_else(|| id.to_string(), |entity| entity.meta().name.clone()));
        Some(SceneRow {
            label: crate::scene_title::display(&meta.title, scene.prose()),
            words: self.project.scene_word_count(id),
            section: section.map(|s| s.id.clone()),
            depth,
            chapter: section.map_or_else(|| "Unplaced".to_owned(), |s| s.title.clone()),
            pov,
            when: self.when(&meta, saved, events),
            threads: self.threads(&meta, section_threads, events),
            answers: custom::answers(self.project, &meta.custom, section),
            meta,
        })
    }

    fn when(&self, meta: &SceneMeta, saved: &SceneMeta, events: &[&Event]) -> When {
        let shown = |span: &Span| self.project.calendars().format(span, None);
        let Some(spec) = &meta.time else {
            let spans = events.iter().filter_map(|event| self.timeline.span(&TimeRef::Event(event.id.clone())));
            return match spans.reduce(|a, b| a.hull(&b)) {
                Some(span) => When::FromEvents(shown(&span), span),
                None => When::Undated,
            };
        };
        let item = TimeRef::Scene(meta.id.clone());
        let span = if saved.time.as_ref() == Some(spec) {
            let why = self.timeline.unresolved.iter().find(|(unresolved, _)| *unresolved == item);
            self.timeline.span(&item).ok_or_else(|| why.map_or_else(String::new, |(_, why)| why.clone()))
        } else {
            self.project.resolve_time(spec)
        };
        match span {
            Ok(span) => When::Own(shown(&span), span),
            Err(why) => When::Wrong(why),
        }
    }

    /// Its own threads, those inherited from enclosing sections, and those its events put it in.
    fn threads(&self, meta: &SceneMeta, section_threads: &[Slug], events: &[&Event]) -> Vec<ThreadMark> {
        let mut ids: Vec<Slug> = Vec::new();
        for id in meta.threads.iter().chain(section_threads).chain(events.iter().flat_map(|event| &event.threads)) {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        self.thread_marks(&ids)
    }

    fn thread_marks(&self, ids: &[Slug]) -> Vec<ThreadMark> {
        let threads = self.project.records::<Thread>();
        ids.iter()
            .filter_map(|id| {
                let thread = threads.get(id)?;
                let index = threads.keys().position(|key| key == id)?;
                Some(ThreadMark { id: id.clone(), title: thread.title.clone(), color: thread.color.clone(), index })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
