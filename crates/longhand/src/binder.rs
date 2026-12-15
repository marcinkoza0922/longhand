//! The binder: the project tree in the left panel.

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use longhand_core::proposal::Target;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Event, Fact, RecordKind, Thread};
use longhand_core::{Project, Slug};

/// What a binder row refers to. Encoded in the tree item id as `kind:slug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinderRef {
    Group(&'static str),
    Chapter(Slug),
    Scene(Slug),
    EntityType(Slug),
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
            Self::Chapter(id) => format!("chapter:{id}").into(),
            Self::Scene(id) => format!("scene:{id}").into(),
            Self::EntityType(id) => format!("type:{id}").into(),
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
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        let (kind, rest) = id.split_once(':')?;
        let slug = || Slug::new(rest).ok();
        Some(match kind {
            "chapter" => Self::Chapter(slug()?),
            "scene" => Self::Scene(slug()?),
            "type" => Self::EntityType(slug()?),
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
            _ => return None,
        })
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
pub const BIBLE: BinderRef = BinderRef::Group("bible");
/// The Story row's groups.
pub const EVENTS: BinderRef = BinderRef::Group("events");
pub const FACTS: BinderRef = BinderRef::Group("facts");
pub const THREADS: BinderRef = BinderRef::Group("threads");
pub const FINDINGS: BinderRef = BinderRef::Group("findings");
pub const CALENDARS: BinderRef = BinderRef::Group("calendars");

/// Build the binder tree for `project`. With a `filter`, only items whose
/// title (or an entity's alias) fuzzy-matches it are shown, with the groups
/// they're in, all expanded; a matching chapter or entity type shows all of
/// its items.
pub fn items(project: &Project, filter: &str) -> Vec<TreeItem> {
    let filter = filter.trim();
    let filtering = !filter.is_empty();
    let hit = |text: &str| filtering && crate::fuzzy::matches(filter, text);
    let scene_title = |id: &Slug| -> String {
        project.scene(id).map(|s| s.meta().title.clone()).unwrap_or_else(|| format!("{id} (missing)"))
    };
    let scene_item = |id: &Slug| TreeItem::new(BinderRef::Scene(id.clone()).id(), scene_title(id));

    let chapters: Vec<TreeItem> = project
        .structure
        .chapters
        .iter()
        .filter_map(|chapter| {
            let all = !filtering || hit(&chapter.title);
            let scenes: Vec<_> = chapter.scenes.iter().filter(|id| all || hit(&scene_title(id))).map(scene_item).collect();
            if filtering && !all && scenes.is_empty() {
                return None;
            }
            Some(TreeItem::new(BinderRef::Chapter(chapter.id.clone()).id(), chapter.title.clone()).expanded(true).children(scenes))
        })
        .collect();
    let mut roots = Vec::new();
    if !filtering || !chapters.is_empty() {
        roots.push(TreeItem::new(MANUSCRIPT.id(), "Manuscript").expanded(true).children(chapters));
    }

    let unplaced: Vec<_> =
        project.unplaced_scenes().into_iter().filter(|id| !filtering || hit(&scene_title(id))).map(scene_item).collect();
    if !unplaced.is_empty() {
        roots.push(TreeItem::new(UNPLACED.id(), "Unplaced scenes").expanded(true).children(unplaced));
    }

    let types: Vec<TreeItem> = project
        .entity_types()
        .filter_map(|(type_id, ty)| {
            let all_entities = project.entities_of(type_id);
            let label = format!("{} ({})", capitalize(ty.plural.as_str()), all_entities.len());
            let all = !filtering || hit(&ty.name) || hit(ty.plural.as_str());
            let entities: Vec<_> = all_entities
                .into_iter()
                .filter(|e| all || hit(&e.meta().name) || e.meta().aliases.iter().any(|a| hit(a)))
                .map(|e| TreeItem::new(BinderRef::Entity(e.meta().id.clone()).id(), e.meta().name.clone()))
                .collect();
            if filtering && !all && entities.is_empty() {
                return None;
            }
            Some(TreeItem::new(BinderRef::EntityType(type_id.clone()).id(), label).expanded(filtering).children(entities))
        })
        .collect();
    if !filtering || !types.is_empty() {
        roots.push(TreeItem::new(BIBLE.id(), "Story bible").expanded(true).children(types));
    }
    roots.extend(story_item(project, filtering, &hit));
    roots
}

/// The Story row and the records under it, in groups: events in story
/// order, facts, threads, findings (open first) and calendars. `None` when
/// the filter leaves nothing of it.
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
    // The project's calendars, and the built-in Gregorian when it's the
    // default (the default first).
    let calendars = project
        .calendars()
        .iter()
        .filter(|(id, _)| project.calendar_text(id).is_some() || *id == project.calendars().default_id())
        .map(|(id, c)| (BinderRef::Calendar(id.clone()), c.name.clone()))
        .collect();

    let groups: Vec<TreeItem> = [
        group(EVENTS, "Events", events),
        group(FACTS, "Facts", facts),
        group(THREADS, "Threads", threads),
        group(FINDINGS, "Findings", findings),
        group(CALENDARS, "Calendars", calendars),
    ]
    .into_iter()
    .flatten()
    .collect();
    (whole || !groups.is_empty()).then(|| TreeItem::new(BinderRef::Story.id(), "Story").expanded(filtering).children(groups))
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
