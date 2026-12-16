//! The binder: the project tree in the left panel.

use std::collections::HashMap;

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::entity::{DEFAULT_TYPES, EntityFile};
use longhand_core::note::NotePath;
use longhand_core::proposal::Target;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Event, Fact, RecordKind, Thread};
use longhand_core::{Project, Slug};

/// What a binder row refers to. Encoded in the tree item id as `kind:slug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinderRef {
    Group(&'static str),
    /// A section of the manuscript: a chapter, a part… (`longhand_core::levels`).
    Section(Slug),
    Scene(Slug),
    EntityType(Slug),
    /// A group of an entity type's entities (`docs/design/sections/codex.md`).
    EntityGroup { kind: Slug, group: Slug },
    Entity(Slug),
    /// The Story row: the Story document, at the view shown last
    /// (`docs/design/ui/views/story-switcher.md`).
    Story,
    /// The Story document at one of its views (not rows of the binder).
    View(StoryView),
    Calendar(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
    /// A problem found in the story (`longhand_core::finding`).
    Finding(Slug),
    /// The manual, open in the editor area (not in the binder).
    Manual,
    /// Settings, open in the editor area (not in the binder).
    Settings,
    /// A manuscript being imported, in the split view (not in the binder).
    Import,
    /// A note, and a folder of notes, by where they are in `notes/`.
    Note(NotePath),
    NoteFolder(NotePath),
}

/// The views of the Story document, in the order its dropdown lists them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum StoryView {
    #[default]
    Timeline,
    Knowledge,
    Threads,
    /// Problems found in the story, by agents and the writer.
    Findings,
    /// Goals, words a day and sessions (`crate::progress`).
    Progress,
}

impl StoryView {
    pub const ALL: [StoryView; 5] =
        [Self::Timeline, Self::Knowledge, Self::Threads, Self::Findings, Self::Progress];

    pub fn key(self) -> &'static str {
        match self {
            Self::Timeline => "timeline",
            Self::Knowledge => "knowledge",
            Self::Threads => "threads",
            Self::Findings => "findings",
            Self::Progress => "progress",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Timeline => "Timeline",
            Self::Knowledge => "Knowledge",
            Self::Threads => "Threads",
            Self::Findings => "Findings",
            Self::Progress => "Progress",
        }
    }

    /// The view by its full name, where it stands among other things (the
    /// pickers): "Story › Timeline".
    pub fn path(self) -> String {
        format!("Story › {}", self.label())
    }
}

impl BinderRef {
    pub fn id(&self) -> SharedString {
        match self {
            Self::Group(name) => format!("group:{name}").into(),
            Self::Section(id) => format!("section:{id}").into(),
            Self::Scene(id) => format!("scene:{id}").into(),
            Self::EntityType(id) => format!("type:{id}").into(),
            Self::EntityGroup { kind, group } => format!("entity-group:{kind}/{group}").into(),
            Self::Entity(id) => format!("entity:{id}").into(),
            Self::Story => "story:".into(),
            Self::View(view) => format!("view:{}", view.key()).into(),
            Self::Calendar(id) => format!("calendar:{id}").into(),
            Self::Event(id) => format!("event:{id}").into(),
            Self::Fact(id) => format!("fact:{id}").into(),
            Self::Thread(id) => format!("thread:{id}").into(),
            Self::Finding(id) => format!("finding:{id}").into(),
            Self::Manual => "manual:".into(),
            Self::Settings => "settings:".into(),
            Self::Import => "import:".into(),
            Self::Note(path) => format!("note:{path}").into(),
            Self::NoteFolder(path) => format!("note-folder:{path}").into(),
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        let (kind, rest) = id.split_once(':')?;
        let slug = || Slug::new(rest).ok();
        Some(match kind {
            "section" => Self::Section(slug()?),
            "scene" => Self::Scene(slug()?),
            "type" => Self::EntityType(slug()?),
            "entity-group" => {
                let (kind, group) = rest.split_once('/')?;
                Self::EntityGroup { kind: Slug::new(kind).ok()?, group: Slug::new(group).ok()? }
            }
            "entity" => Self::Entity(slug()?),
            "story" => Self::Story,
            "view" => Self::View(StoryView::from_key(rest)?),
            "calendar" => Self::Calendar(slug()?),
            "event" => Self::Event(slug()?),
            "fact" => Self::Fact(slug()?),
            "thread" => Self::Thread(slug()?),
            "finding" => Self::Finding(slug()?),
            "manual" => Self::Manual,
            "settings" => Self::Settings,
            "import" => Self::Import,
            "note" => Self::Note(NotePath::new(rest)?),
            "note-folder" => Self::NoteFolder(NotePath::new(rest)?),
            _ => return None,
        })
    }

    /// What a row of the tree refers to: as [`Self::parse`], and the Story
    /// row's groups too.
    pub fn of_row(id: &str) -> Option<Self> {
        [EVENTS, FACTS, THREADS, FINDINGS].into_iter().find(|group| group.id() == id).or_else(|| Self::parse(id))
    }

    /// Whether this is the Story row or one under it.
    pub fn in_story(&self) -> bool {
        *self == Self::Story || self.story_view().is_some()
    }

    /// The view of the Story document that shows this row of the Story
    /// section: a group, or a record in it.
    pub fn story_view(&self) -> Option<StoryView> {
        if *self == EVENTS || matches!(self, Self::Event(_)) {
            Some(StoryView::Timeline)
        } else if *self == FACTS || matches!(self, Self::Fact(_)) {
            Some(StoryView::Knowledge)
        } else if *self == THREADS || matches!(self, Self::Thread(_)) {
            Some(StoryView::Threads)
        } else if *self == FINDINGS || matches!(self, Self::Finding(_)) {
            Some(StoryView::Findings)
        } else {
            None
        }
    }

    /// An event, fact or thread.
    pub fn story(kind: RecordKind, id: Slug) -> Self {
        match kind {
            RecordKind::Event => Self::Event(id),
            RecordKind::Fact => Self::Fact(id),
            RecordKind::Thread => Self::Thread(id),
        }
    }

    /// The record a proposal changes.
    pub fn of_proposal(target: &Target) -> Self {
        match target {
            Target::Entity(id) => Self::Entity(id.clone()),
            Target::EntityType(id) => Self::EntityType(id.clone()),
            Target::Event(id) => Self::Event(id.clone()),
            Target::Fact(id) => Self::Fact(id.clone()),
            Target::Thread(id) => Self::Thread(id.clone()),
        }
    }
}

pub const MANUSCRIPT: BinderRef = BinderRef::Group("manuscript");
pub const UNPLACED: BinderRef = BinderRef::Group("unplaced");
pub const CODEX: BinderRef = BinderRef::Group("codex");
/// The Codex's last row.
pub const CALENDARS: BinderRef = BinderRef::Group("calendars");
/// The Story row's groups.
pub const EVENTS: BinderRef = BinderRef::Group("events");
pub const FACTS: BinderRef = BinderRef::Group("facts");
pub const THREADS: BinderRef = BinderRef::Group("threads");
pub const FINDINGS: BinderRef = BinderRef::Group("findings");
/// The last section: what fits nowhere else, as the writer likes it.
pub const NOTES: BinderRef = BinderRef::Group("notes");

/// The row of the line that sets Notes apart from the sections above it.
pub const NOTES_DIVIDER: &str = "divider:notes";

/// The sections whose rows have a color of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Manuscript,
    Codex,
}

impl Section {
    /// The section that the row with this id is part of the structure of,
    /// which colors it. Scenes and entries keep the ordinary color, so lists
    /// stay easy to read (`docs/design/sections/README.md`, "The binder").
    pub fn of_row(id: &SharedString) -> Option<Self> {
        if [MANUSCRIPT, UNPLACED].iter().any(|row| row.id() == *id) {
            return Some(Self::Manuscript);
        }
        if [CODEX, CALENDARS].iter().any(|row| row.id() == *id) {
            return Some(Self::Codex);
        }
        match id.split_once(':')?.0 {
            "section" => Some(Self::Manuscript),
            "type" | "entity-group" => Some(Self::Codex),
            _ => None,
        }
    }
}

/// Build the binder tree for `project`. With a `filter`, only items whose
/// title (or an entity's alias) fuzzy-matches it are shown, with the groups
/// they're in, all expanded; a matching section or entity type shows all of
/// its items. `expanded`: which rows of Notes the writer expanded or
/// collapsed, by id. `empty_types`: list what a new novel's Codex leaves out
/// ([`listed_when_empty`]).
pub fn items(
    project: &Project,
    filter: &str,
    expanded: &HashMap<SharedString, bool>,
    empty_types: bool,
) -> Vec<TreeItem> {
    let filter = filter.trim();
    let filtering = !filter.is_empty();
    let hit = |text: &str| filtering && crate::fuzzy::matches(filter, text);
    let sections = section_items(project, filtering, &hit);
    let mut roots = Vec::new();
    if !filtering || !sections.is_empty() {
        roots.push(TreeItem::new(MANUSCRIPT.id(), "Manuscript").expanded(true).children(sections));
    }

    let unplaced: Vec<_> =
        project.unplaced_scenes().into_iter().filter(|id| !filtering || hit(&scene_title(project, id)))
        .map(|id| scene_item(project, id))
        .collect();
    if !unplaced.is_empty() {
        roots.push(TreeItem::new(UNPLACED.id(), "Unplaced scenes").expanded(true).children(unplaced));
    }

    roots.extend(codex_item(project, filtering, &hit, empty_types));
    roots.extend(story_item(project, filtering, &hit));
    if let Some(notes) = notes_item(project, filtering, &hit, expanded) {
        if !roots.is_empty() {
            // Nothing to select, open or right-click.
            roots.push(TreeItem::new(NOTES_DIVIDER, "").disabled(true));
        }
        roots.push(notes);
    }
    roots
}

fn scene_title(project: &Project, id: &Slug) -> String {
    project.scene(id).map(|s| s.meta().title.clone()).unwrap_or_else(|| format!("{id} (missing)"))
}

fn scene_item(project: &Project, id: &Slug) -> TreeItem {
    TreeItem::new(BinderRef::Scene(id.clone()).id(), scene_title(project, id))
}

/// The manuscript's sections, each with the scenes and the sections in it.
fn section_items(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Vec<TreeItem> {
    let sections = &project.structure.sections;
    let parents = project.structure.parents();
    // From the last to the first, so what is in a section is made before it:
    // `None` holds those in no other.
    let mut made: HashMap<Option<usize>, Vec<TreeItem>> = HashMap::new();
    // A section that matches the filter shows everything in it.
    let mut shown = vec![false; sections.len()];
    for (ix, section) in sections.iter().enumerate() {
        let above = parents.get(ix).copied().flatten().and_then(|p| shown.get(p).copied()).unwrap_or(!filtering);
        if let Some(shown) = shown.get_mut(ix) {
            *shown = above || hit(&section.title);
        }
    }
    for (ix, (section, (parent, all))) in sections.iter().zip(parents.into_iter().zip(shown)).enumerate().rev() {
        let scenes = section.scenes.iter().filter(|id| all || hit(&scene_title(project, id)));
        let mut children: Vec<TreeItem> = scenes.map(|id| scene_item(project, id)).collect();
        children.extend(made.remove(&Some(ix)).unwrap_or_default().into_iter().rev());
        if all || !children.is_empty() {
            let row = TreeItem::new(BinderRef::Section(section.id.clone()).id(), section.title.clone());
            made.entry(parent).or_default().push(row.expanded(true).children(children));
        }
    }
    made.remove(&None).unwrap_or_default().into_iter().rev().collect()
}

/// Whether a type is listed while it has no entries: Characters and
/// Locations, which a novel starts with, and the types its writer made. The
/// other types of a new novel wait for an entry
/// (`docs/design/sections/codex.md`, "In the binder").
fn listed_when_empty(kind: &Slug) -> bool {
    matches!(kind.as_str(), "character" | "location") || DEFAULT_TYPES.iter().all(|(id, _)| *id != kind.as_str())
}

/// "Characters (3)", or "Characters" when there are none.
fn counted(name: &str, n: usize) -> String {
    if n == 0 { name.to_owned() } else { format!("{name} ({n})") }
}

/// The Codex: the entity types with their entities, in the types' groups
/// (those without one after them), then the calendars. `None` when the
/// filter leaves nothing of it. A filter also finds the types left out while
/// they are empty.
fn codex_item(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool, empty_types: bool) -> Option<TreeItem> {
    let entity_item = |e: &EntityFile| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone());
    let everything = filtering || empty_types;
    let mut rows: Vec<TreeItem> = project
        .entity_types()
        .filter_map(|(kind, ty)| {
            let entities = project.entities_of(kind);
            if entities.is_empty() && !everything && !listed_when_empty(kind) {
                return None;
            }
            let label = counted(&capitalize(ty.plural.as_str()), entities.len());
            let all = !filtering || hit(&ty.name) || hit(ty.plural.as_str());
            let shown = |e: &EntityFile| hit(&e.meta().name) || e.meta().aliases.iter().any(|a| hit(a));
            let mut children = Vec::new();
            for group in &ty.groups {
                let members: Vec<_> =
                    entities.iter().filter(|e| ty.group_of(e.meta()).is_some_and(|g| g.id == group.id)).collect();
                let label = counted(&group.name, members.len());
                let all = all || hit(&group.name);
                let members: Vec<_> = members.into_iter().filter(|e| all || shown(e)).map(|e| entity_item(e)).collect();
                // Without a filter an empty group is a plain row, whose menu
                // makes the first entity in it.
                if all || !members.is_empty() {
                    let row = BinderRef::EntityGroup { kind: kind.clone(), group: group.id.clone() };
                    children.push(TreeItem::new(row.id(), label).expanded(true).children(members));
                }
            }
            let ungrouped = entities.iter().filter(|e| ty.group_of(e.meta()).is_none());
            children.extend(ungrouped.filter(|e| all || shown(e)).map(|e| entity_item(e)));
            (all || !children.is_empty())
                .then(|| TreeItem::new(BinderRef::EntityType(kind.clone()).id(), label).expanded(filtering).children(children))
        })
        .collect();

    // The project's calendars, and the built-in Gregorian when it's the
    // default (the default first). With none of its own, there is nothing
    // to see there.
    let own = project.calendars().iter().any(|(id, _)| project.calendar_text(id).is_some());
    let all = !filtering || hit("Calendars");
    let calendars: Vec<TreeItem> = project
        .calendars()
        .iter()
        .filter(|(id, _)| project.calendar_text(id).is_some() || *id == project.calendars().default_id())
        .filter(|(_, c)| all || hit(&c.name))
        .map(|(id, c)| TreeItem::new(BinderRef::Calendar(id.clone()).id(), c.name.clone()))
        .collect();
    if (own || everything) && (all || !calendars.is_empty()) {
        rows.push(TreeItem::new(CALENDARS.id(), "Calendars").expanded(filtering).children(calendars));
    }
    (!filtering || !rows.is_empty()).then(|| TreeItem::new(CODEX.id(), "Codex").expanded(true).children(rows))
}

/// The Story row and the records under it, in groups: events in story
/// order, facts, threads and findings (open first). `None` when the filter
/// leaves nothing of it.
fn story_item(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Option<TreeItem> {
    let whole = !filtering || hit("Story");
    // A group with the items the filter leaves: every item if it matches
    // the group's own name. Without a filter an empty group is a plain row,
    // whose menu makes the first record.
    let group = |row: BinderRef, label: &'static str, items: Vec<(BinderRef, String)>| {
        let all = whole || hit(label);
        let children: Vec<TreeItem> = (items.into_iter())
            .filter(|(_, title)| all || hit(title))
            .map(|(item, title)| TreeItem::new(item.id(), title))
            .collect();
        (!filtering || !children.is_empty()).then(|| TreeItem::new(row.id(), label).expanded(filtering).children(children))
    };

    // Dated events by time, then the undated.
    let events = (project.timeline().story.into_iter())
        .filter_map(|item| match item.item {
            TimeRef::Event(id) => project.record::<Event>(&id),
            TimeRef::Scene(_) => None,
        })
        .map(|e| (BinderRef::Event(e.id.clone()), e.title.clone()))
        .collect();
    let facts = project.records::<Fact>().values().map(|f| (BinderRef::Fact(f.id.clone()), f.statement.clone())).collect();
    let threads = project.records::<Thread>().values().map(|t| (BinderRef::Thread(t.id.clone()), t.title.clone())).collect();
    let findings = (project.findings().into_iter())
        .map(|f| (BinderRef::Finding(f.finding().id.clone()), f.finding().summary.clone()))
        .collect();
    let groups: Vec<TreeItem> = [
        group(EVENTS, "Events", events),
        group(FACTS, "Facts", facts),
        group(THREADS, "Threads", threads),
        group(FINDINGS, "Findings", findings),
    ]
    .into_iter()
    .flatten()
    .collect();
    (whole || !groups.is_empty()).then(|| TreeItem::new(BinderRef::Story.id(), "Story").expanded(filtering).children(groups))
}

/// Notes, with its folders and what is in them. `None` when the filter
/// leaves nothing of it; without one the row is there even when empty.
fn notes_item(
    project: &Project,
    filtering: bool,
    hit: &dyn Fn(&str) -> bool,
    expanded: &HashMap<SharedString, bool>,
) -> Option<TreeItem> {
    let whole = !filtering || hit("Notes");
    let row = |id: SharedString, label: String, open: bool| {
        let open = filtering || expanded.get(&id).copied().unwrap_or(open);
        TreeItem::new(id, label).expanded(open)
    };
    /// What is in a folder: its folders, then its notes.
    fn inside(
        project: &Project,
        folder: Option<&NotePath>,
        whole: bool,
        hit: &dyn Fn(&str) -> bool,
        row: &dyn Fn(SharedString, String, bool) -> TreeItem,
    ) -> Vec<TreeItem> {
        let (folders, notes) = project.notes_in(folder);
        let folders = folders.into_iter().filter_map(|folder| {
            let whole = whole || hit(folder.file_name());
            let children = inside(project, Some(folder), whole, hit, row);
            let item = row(BinderRef::NoteFolder(folder.clone()).id(), folder.file_name().to_owned(), false);
            (whole || !children.is_empty()).then(|| item.children(children))
        });
        let notes = notes.into_iter().filter(|note| whole || hit(note.name()));
        folders.chain(notes.map(|note| TreeItem::new(BinderRef::Note(note.clone()).id(), note.name().to_owned()))).collect()
    }
    let children = inside(project, None, whole, hit, &row);
    (whole || !children.is_empty()).then(|| row(NOTES.id(), "Notes".to_owned(), true).children(children))
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structure_of_a_section_has_its_color() {
        let slug = |s: &str| Slug::new(s).unwrap();
        let section = |row: BinderRef| Section::of_row(&row.id());
        for row in [MANUSCRIPT, UNPLACED, BinderRef::Section(slug("one"))] {
            assert_eq!(section(row.clone()), Some(Section::Manuscript), "{row:?}");
        }
        let group = BinderRef::EntityGroup { kind: slug("character"), group: slug("main") };
        for row in [CODEX, CALENDARS, BinderRef::EntityType(slug("character")), group] {
            assert_eq!(section(row.clone()), Some(Section::Codex), "{row:?}");
        }
        for row in [BinderRef::Story, EVENTS, NOTES, BinderRef::Note(NotePath::new("type:a.md").unwrap()), BinderRef::Scene(slug("one")), BinderRef::Entity(slug("mara"))] {
            assert_eq!(section(row.clone()), None, "{row:?}");
        }
    }
}
