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
    /// The timeline, knowledge matrix or thread graph.
    View(StoryView),
    Calendar(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
    /// The manual, open in the editor area (not in the binder).
    Manual,
    /// Settings, open in the editor area (not in the binder).
    Settings,
    /// A manuscript being imported, in the split view (not in the binder).
    Import,
}

/// The views that open in the editor area, from the binder's Timeline,
/// Knowledge, Threads and Progress rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoryView {
    Timeline,
    Knowledge,
    Threads,
    /// Goals, words a day and sessions (`crate::progress`).
    Progress,
}

impl StoryView {
    pub const ALL: [StoryView; 4] = [Self::Timeline, Self::Knowledge, Self::Threads, Self::Progress];

    pub fn key(self) -> &'static str {
        match self {
            Self::Timeline => "timeline",
            Self::Knowledge => "knowledge",
            Self::Threads => "threads",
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
            Self::Progress => "Progress",
        }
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
            Self::View(view) => format!("view:{}", view.key()).into(),
            Self::Calendar(id) => format!("calendar:{id}").into(),
            Self::Event(id) => format!("event:{id}").into(),
            Self::Fact(id) => format!("fact:{id}").into(),
            Self::Thread(id) => format!("thread:{id}").into(),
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
            "view" => Self::View(StoryView::from_key(rest)?),
            "calendar" => Self::Calendar(slug()?),
            "event" => Self::Event(slug()?),
            "fact" => Self::Fact(slug()?),
            "thread" => Self::Thread(slug()?),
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
    roots.extend(story_items(project, filtering, &hit));
    if !filtering || hit(StoryView::Progress.label()) {
        roots.push(TreeItem::new(BinderRef::View(StoryView::Progress).id(), StoryView::Progress.label()));
    }
    roots
}

/// The story views and their records (`docs/design/ui/views/README.md`):
/// Timeline (calendars, then events in story order), Knowledge (facts) and
/// Threads. A view's row opens the view.
fn story_items(project: &Project, filtering: bool, hit: &dyn Fn(&str) -> bool) -> Vec<TreeItem> {
    let record_item = |item: BinderRef, title: &str| TreeItem::new(item.id(), title.to_owned());
    let mut roots = Vec::new();

    // Events in story order: dated ones by time, then the undated.
    let event_ids: Vec<Slug> = (project.timeline().story.into_iter())
        .filter_map(|item| match item.item {
            TimeRef::Event(id) => Some(id),
            TimeRef::Scene(_) => None,
        })
        .collect();
    let all = !filtering || hit(StoryView::Timeline.label());
    // The project's calendars, and the built-in Gregorian when it's the
    // default (the default first).
    let calendars: Vec<_> = project
        .calendars()
        .iter()
        .filter(|(id, _)| project.calendar_text(id).is_some() || *id == project.calendars().default_id())
        .filter(|(_, c)| all || hit(&c.name))
        .map(|(id, c)| record_item(BinderRef::Calendar(id.clone()), &c.name))
        .collect();
    let mut children = Vec::new();
    if !calendars.is_empty() {
        children.push(TreeItem::new(CALENDARS.id(), "Calendars").expanded(filtering).children(calendars));
    }
    children.extend(
        event_ids
            .iter()
            .filter_map(|id| project.record::<Event>(id))
            .filter(|e| all || hit(&e.title))
            .map(|e| record_item(BinderRef::Event(e.id.clone()), &e.title)),
    );
    if all || !children.is_empty() {
        roots.push(TreeItem::new(BinderRef::View(StoryView::Timeline).id(), "Timeline").expanded(filtering).children(children));
    }

    let all = !filtering || hit(StoryView::Knowledge.label());
    let facts: Vec<_> = project
        .records::<Fact>()
        .values()
        .filter(|f| all || hit(&f.statement))
        .map(|f| record_item(BinderRef::Fact(f.id.clone()), &f.statement))
        .collect();
    if all || !facts.is_empty() {
        roots.push(TreeItem::new(BinderRef::View(StoryView::Knowledge).id(), "Knowledge").expanded(filtering).children(facts));
    }

    let all = !filtering || hit(StoryView::Threads.label());
    let threads: Vec<_> = project
        .records::<Thread>()
        .values()
        .filter(|t| all || hit(&t.title))
        .map(|t| record_item(BinderRef::Thread(t.id.clone()), &t.title))
        .collect();
    if all || !threads.is_empty() {
        roots.push(TreeItem::new(BinderRef::View(StoryView::Threads).id(), "Threads").expanded(filtering).children(threads));
    }
    roots
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
