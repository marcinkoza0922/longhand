//! What the Manuscript document's views show, worked out from the project
//! without GPUI: the sections and scenes in reading order, and for each
//! scene what its card and its row in the outline say.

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

#[derive(Debug, Clone, PartialEq)]
pub struct SceneRow {
    pub meta: SceneMeta,
    /// The title or its opening words, never copied into editable metadata.
    pub label: String,
    pub words: usize,
    /// The section it is in; none if it is unplaced.
    pub section: Option<Slug>,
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

/// A part's or a chapter's title over what is in it, or "Unplaced".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// None over the scenes in no section.
    pub section: Option<Slug>,
    pub title: String,
    /// How many sections it is in.
    pub depth: usize,
    /// Words in it and in everything in it.
    pub words: usize,
    /// How many scenes are in it itself.
    pub scenes: usize,
    /// Whether scenes can be put in it.
    pub holds_scenes: bool,
    /// Key, label and displayed answer for each of this level's fields.
    pub details: Vec<(String, String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Heading(Heading),
    Gap(Gap),
    /// An index in [`Manuscript::scenes`].
    Scene(usize),
}

/// The manuscript in reading order, then the scenes in no section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manuscript {
    pub scope: Option<String>,
    pub lines: Vec<Line>,
    pub scenes: Vec<SceneRow>,
    /// The novel's calendars, to read a date as it's typed.
    pub calendars: Calendars,
    pub planning: Planning,
    pub fields: Vec<custom::Question>,
}

impl Manuscript {
    pub fn of(project: &Project, pending: &Pending) -> Self {
        Self::in_section(project, pending, None)
    }

    pub fn in_section(project: &Project, pending: &Pending, section: Option<&Slug>) -> Self {
        let structure = &project.structure;
        let range = section.map_or(0..structure.sections.len(), |id| structure.subtree(id).unwrap_or_default());
        let scope = match section {
            Some(id) => structure.section(id).map(|s| s.title.clone()),
            None if project.levels().manuscript().is_some() => Some("Project".to_owned()),
            None => None,
        };
        let mut this = Self { scope, calendars: project.calendars().clone(), ..Self::default() };
        let fields = &project.manifest.manuscript.fields;
        this.fields = fields.iter().map(|f| custom::Question::new(project, f)).collect();
        let reader = Reader::new(project, pending);
        let levels = project.levels();
        for (section, depth) in structure.sections.iter().zip(structure.depths()).skip(range.start).take(range.len()) {
            if levels.is_leaf(&section.level) {
                let parent = section.parent.as_ref().and_then(|pid| structure.section(pid));
                for id in &section.scenes {
                    this.push(reader.scene(id, parent));
                }
                continue;
            }
            let direct_scenes = structure
                .direct_children(Some(&section.id))
                .into_iter()
                .filter_map(|ix| structure.sections.get(ix))
                .filter(|s| levels.is_leaf(&s.level))
                .map(|s| s.scenes.len())
                .sum::<usize>()
                + section.scenes.len();
            this.lines.push(Line::Heading(Heading {
                section: Some(section.id.clone()),
                title: section.title.clone(),
                depth,
                words: project.section_word_count(&section.id),
                scenes: direct_scenes,
                holds_scenes: levels.has_leaf_child(&section.level),
                details: fields.iter().filter(|f| f.on_level(&section.level)).map(|f| {
                    let display = section.custom.get(&f.key).map_or_else(|| "—".into(), |v| f.display(project, v));
                    (f.key.clone(), f.name.clone(), display)
                }).collect(),
            }));
            for id in &section.scenes {
                this.push(reader.scene(id, Some(section)));
            }
        }
        if section.is_some() {
            return this;
        }
        let unplaced = project.unplaced_scenes();
        if !unplaced.is_empty() {
            this.lines.push(Line::Heading(Heading {
                section: None,
                title: "Unplaced".to_owned(),
                depth: 0,
                words: unplaced.iter().map(|id| project.scene_word_count(id)).sum(),
                scenes: unplaced.len(),
                holds_scenes: false,
                details: Vec::new(),
            }));
            for id in &unplaced {
                this.push(reader.scene(id, None));
            }
        }
        this
    }

    /// A scene that couldn't be read isn't listed: a warning says which.
    fn push(&mut self, scene: Option<SceneRow>) {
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

    fn scene(&self, id: &Slug, section: Option<&longhand_core::structure::Section>) -> Option<SceneRow> {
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
            chapter: section.map_or_else(|| "Unplaced".to_owned(), |s| s.title.clone()),
            pov,
            when: self.when(&meta, saved, events),
            threads: self.threads(&meta, events),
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

    /// Its own threads, then those its events put it in.
    fn threads(&self, meta: &SceneMeta, events: &[&Event]) -> Vec<ThreadMark> {
        let mut ids: Vec<&Slug> = Vec::new();
        for id in meta.threads.iter().chain(events.iter().flat_map(|event| &event.threads)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let threads = self.project.records::<Thread>();
        (ids.into_iter())
            .filter_map(|id| {
                let thread = threads.get(id)?;
                let index = threads.keys().position(|key| key == id)?;
                Some(ThreadMark { id: id.clone(), title: thread.title.clone(), color: thread.color.clone(), index })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    #[test]
    fn lists_sections_scenes_and_the_unplaced() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let chapter = project.structure.sections[0].id.clone();
        project.create_scene(&chapter, "Harbour").unwrap();
        project.create_scene(&chapter, "Storm").unwrap();
        project.save_scene_prose(&slug("harbour"), "Two words").unwrap();
        project.place_scene(&slug("storm"), None).unwrap();
        project.create_entity(&slug("character"), "Mara").unwrap();
        let mut meta = project.scene(&slug("harbour")).unwrap().meta().clone();
        meta.pov = Some(slug("mara"));
        meta.goal_words = Some(4);
        let pending = Pending::from([(slug("harbour"), meta)]);

        let manuscript = Manuscript::of(&project, &pending);
        let lines: Vec<String> = (manuscript.lines.iter())
            .map(|line| match line {
                Line::Heading(heading) => format!("# {} ({})", heading.title, heading.words),
                Line::Gap(_) => panic!("unfiltered"),
                Line::Scene(ix) => manuscript.scenes[*ix].meta.title.clone(),
            })
            .collect();
        assert_eq!(lines, ["# Chapter 1 (2)", "Untitled scene", "Harbour", "# Unplaced (0)", "Storm"]);
        let harbour = manuscript.scene(&slug("harbour")).unwrap();
        assert_eq!(
            (harbour.pov.as_deref(), harbour.progress()),
            (Some("Mara"), Some(0.5)),
            "with what isn't saved yet"
        );
        assert_eq!(manuscript.scene(&slug("storm")).unwrap().section, None);
    }

    #[test]
    fn a_scene_is_dated_by_its_events() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let thread = project.create_record::<Thread>("Smuggling").unwrap();
        let event = project.create_record::<Event>("The ship lands").unwrap();
        let mut record = project.record::<Event>(&event).unwrap().clone();
        record.time = Some(longhand_core::story::TimeSpec::at("1182-01-14"));
        record.depicted_in = vec![slug("untitled-scene")];
        record.threads = vec![thread];
        project.save_record(record).unwrap();
        let manuscript = Manuscript::of(&project, &Pending::new());
        let scene = manuscript.scene(&slug("untitled-scene")).unwrap();
        assert!(matches!(&scene.when, When::FromEvents(text, _) if text.contains("1182")), "{:?}", scene.when);
        assert_eq!(scene.threads.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Smuggling"]);
    }
}
