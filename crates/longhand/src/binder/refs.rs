//! What the binder's rows, and whatever can be open in the editor area, are
//! called: [`BinderRef`], [`ManuscriptView`], [`Editorial`], and [`StoryView`].

use gpui_kit::SharedString;
use longhand_core::Slug;
use longhand_core::editorial::Guide;
use longhand_core::note::NotePath;
use longhand_core::proposal::Target;
use longhand_core::story::RecordKind;

use super::{EVENTS, FACTS, MANUSCRIPT};

/// What a binder row refers to. Encoded in the tree item id as `kind:slug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinderRef {
    Group(&'static str),
    /// A section of the manuscript: a chapter, a part… (`longhand_core::levels`).
    Section(Slug),
    Scene(Slug),
    EntityType(Slug),
    Entity(Slug),
    /// A standalone view (Timeline, Knowledge, Findings, Progress).
    View(StoryView),
    /// The Project/Manuscript document at one of its views: Corkboard, Outline,
    /// Threads, or Read (`docs/design/ui/views/manuscript.md`).
    Manuscript(ManuscriptView),
    Editorial(Editorial),
    Calendar(Slug),
    Event(Slug),
    Fact(Slug),
    FactGroup(Slug),
    /// A mirrored Codex type or subtype folder inside Facts.
    FactType(Slug),
    /// A mirrored Codex entry folder inside Facts.
    FactEntity(Slug),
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
    /// Project-relative paths under research/.
    Research(String),
    ResearchFolder(String),
}

/// Editorial destinations have stable IDs even before the first save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editorial {
    Guide(Guide),
    Checks,
    Rules,
}

impl Editorial {
    pub const ALL: [Self; 5] = [
        Self::Guide(Guide::Style),
        Self::Guide(Guide::Standing),
        Self::Guide(Guide::Agents),
        Self::Checks,
        Self::Rules,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Guide(Guide::Style) => "style",
            Self::Guide(Guide::Standing) => "standing",
            Self::Guide(Guide::Agents) => "agents",
            Self::Checks => "checks",
            Self::Rules => "rules",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Guide(Guide::Style) => "Style sheet",
            Self::Guide(Guide::Standing) => "Standing instructions",
            Self::Guide(Guide::Agents) => "Agent instructions",
            Self::Checks => "Checks",
            Self::Rules => "Rules",
        }
    }
}

/// Standalone analysis/overview views: Timeline & Knowledge (under Codex),
/// Findings (under Editorial), and Progress (under View).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum StoryView {
    #[default]
    Timeline,
    Knowledge,
    /// Problems found in the story, by agents and the writer.
    Findings,
    /// Goals, words a day and sessions (`crate::progress`).
    Progress,
}

impl StoryView {
    pub const ALL: [StoryView; 4] = [Self::Timeline, Self::Knowledge, Self::Findings, Self::Progress];

    pub fn key(self) -> &'static str {
        match self {
            Self::Timeline => "timeline",
            Self::Knowledge => "knowledge",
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
            Self::Findings => "Findings",
            Self::Progress => "Progress",
        }
    }

    /// Where the view lives in pickers and recent items: "Codex › Timeline",
    /// "Editorial › Findings", "View › Progress".
    pub fn path(self) -> String {
        match self {
            Self::Timeline => "Codex › Timeline".to_owned(),
            Self::Knowledge => "Codex › Knowledge".to_owned(),
            Self::Findings => "Editorial › Findings".to_owned(),
            Self::Progress => "View › Progress".to_owned(),
        }
    }
}

/// A view of the Project / Manuscript document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ManuscriptView {
    #[default]
    Corkboard,
    Outline,
    Threads,
    Reading,
}

impl ManuscriptView {
    pub const ALL: [ManuscriptView; 4] = [Self::Corkboard, Self::Outline, Self::Threads, Self::Reading];

    /// Its name in the binder ids and the UI state.
    pub fn key(self) -> &'static str {
        match self {
            Self::Corkboard => "corkboard",
            Self::Outline => "outline",
            Self::Threads => "threads",
            Self::Reading => "reading",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Corkboard => "Corkboard",
            Self::Outline => "Outline",
            Self::Threads => "Threads",
            Self::Reading => "Read",
        }
    }

    /// "Project › Outline".
    pub fn path(self) -> String {
        format!("Project › {}", self.label())
    }

    pub fn icon(self) -> gpui_kit::assets::IconName {
        match self {
            Self::Corkboard => gpui_kit::assets::IconName::LayoutGrid,
            Self::Outline => gpui_kit::assets::IconName::ListTree,
            Self::Threads => gpui_kit::assets::IconName::Route,
            Self::Reading => gpui_kit::assets::IconName::BookOpen,
        }
    }
}

impl BinderRef {
    pub fn id(&self) -> SharedString {
        match self {
            Self::Group(name) => format!("group:{name}").into(),
            Self::Section(id) => format!("section:{id}").into(),
            Self::Scene(id) => format!("scene:{id}").into(),
            Self::EntityType(id) => format!("type:{id}").into(),
            Self::Entity(id) => format!("entity:{id}").into(),
            Self::View(view) => format!("view:{}", view.key()).into(),
            Self::Manuscript(view) => format!("manuscript:{}", view.key()).into(),
            Self::Editorial(view) => format!("editorial:{}", view.key()).into(),
            Self::Calendar(id) => format!("calendar:{id}").into(),
            Self::Event(id) => format!("event:{id}").into(),
            Self::Fact(id) => format!("fact:{id}").into(),
            Self::FactGroup(id) => format!("fact-group:{id}").into(),
            Self::FactType(id) => format!("fact-type:{id}").into(),
            Self::FactEntity(id) => format!("fact-entity:{id}").into(),
            Self::Thread(id) => format!("thread:{id}").into(),
            Self::Finding(id) => format!("finding:{id}").into(),
            Self::Manual => "manual:".into(),
            Self::Settings => "settings:".into(),
            Self::Import => "import:".into(),
            Self::Research(path) => format!("research:{}", path.strip_prefix("research/").unwrap_or(path)).into(),
            Self::ResearchFolder(path) => {
                format!("research-folder:{}", path.strip_prefix("research/").unwrap_or(path)).into()
            }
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
            "entity" => Self::Entity(slug()?),
            "view" => Self::View(StoryView::from_key(rest)?),
            "manuscript" => Self::Manuscript(ManuscriptView::from_key(rest)?),
            "editorial" => Self::Editorial(Editorial::ALL.into_iter().find(|v| v.key() == rest)?),
            "calendar" => Self::Calendar(slug()?),
            "event" => Self::Event(slug()?),
            "fact" => Self::Fact(slug()?),
            "fact-group" => Self::FactGroup(slug()?),
            "fact-type" => Self::FactType(slug()?),
            "fact-entity" => Self::FactEntity(slug()?),
            "thread" => Self::Thread(slug()?),
            "finding" => Self::Finding(slug()?),
            "manual" => Self::Manual,
            "settings" => Self::Settings,
            "import" => Self::Import,
            "research" | "research-folder" => {
                let path = format!("research/{rest}");
                if !longhand_core::research::valid_path(&path) {
                    return None;
                }
                if kind == "research" { Self::Research(path) } else { Self::ResearchFolder(path) }
            }
            "note" => Self::Note(NotePath::new(rest)?),
            "note-folder" => Self::NoteFolder(NotePath::new(rest)?),
            _ => return None,
        })
    }

    /// What a row of the tree refers to: as [`Self::parse`], plus the group
    /// rows whose name opens a view (`Project`, `Events`, `Facts`).
    pub fn of_row(id: &str) -> Option<Self> {
        let groups = [MANUSCRIPT, EVENTS, FACTS];
        groups.into_iter().find(|group| group.id() == id).or_else(|| Self::parse(id))
    }

    /// The view opened by clicking a Codex world-record group (`Events` →
    /// Timeline, `Facts` → Knowledge) or `FactGroup` (Knowledge).
    pub fn codex_view(&self) -> Option<StoryView> {
        if *self == EVENTS {
            Some(StoryView::Timeline)
        } else if *self == FACTS || matches!(self, Self::FactGroup(_)) {
            Some(StoryView::Knowledge)
        } else {
            None
        }
    }

    /// Whether it opens in the editor area, rather than being a row that only
    /// holds others, or (the import) something only its own command opens.
    pub fn opens(&self) -> bool {
        match self {
            Self::Scene(_)
            | Self::Section(_)
            | Self::Entity(_)
            | Self::View(_)
            | Self::Manuscript(_)
            | Self::Editorial(_)
            | Self::Calendar(_)
            | Self::Event(_)
            | Self::Fact(_)
            | Self::FactGroup(_)
            | Self::Thread(_)
            | Self::Finding(_)
            | Self::Manual
            | Self::Settings
            | Self::Research(_)
            | Self::Note(_) => true,
            Self::Group(_)
            | Self::EntityType(_)
            | Self::FactType(_)
            | Self::FactEntity(_)
            | Self::Import
            | Self::NoteFolder(_)
            | Self::ResearchFolder(_) => false,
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
    pub fn of_proposal(target: &Target) -> Option<Self> {
        Some(match target {
            Target::Field { .. } | Target::View(_) => return None,
            Target::FieldValue { target, item, .. } => {
                if target == "scene" {
                    Self::Scene(item.clone())
                } else {
                    Self::Section(item.clone())
                }
            }
            Target::Entity(id) => Self::Entity(id.clone()),
            Target::EntityType(id) => Self::EntityType(id.clone()),
            Target::Event(id) => Self::Event(id.clone()),
            Target::Fact(id) => Self::Fact(id.clone()),
            Target::Thread(id) => Self::Thread(id.clone()),
        })
    }
}
