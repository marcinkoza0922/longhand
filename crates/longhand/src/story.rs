//! The story views and records in the app (`docs/design/ui/views/README.md`):
//! the timeline, the knowledge matrix, the thread graph and the findings,
//! the sheets for events, facts and threads, and
//! the calendar editor. Each opens in the
//! editor area like a scene or an entity sheet.
//!
//! Views and sheets don't hold the project: the workspace gives them what
//! they show (`new`, `project_changed`) and acts on their [`StoryEvent`]s.

#![expect(dead_code, reason = "milestone 6: the views and sheets are being built against this module")]

pub mod calendar_editor;
pub mod colors;
pub mod findings_view;
pub mod knowledge_view;
pub mod record_sheet;
pub mod thread_graph;
pub mod time_text;
pub mod timeline_view;
pub mod toolbar;

/// Measure the actual pane, including when the view shares a split. Only
/// schedule a new frame when the layout needs a different width.
fn measure_width<T: 'static, F: FnOnce(&mut T, gpui_kit::Pixels) + 'static>(
    previous: gpui_kit::Pixels,
    cx: &gpui_kit::Context<T>,
    resize: F,
) -> impl gpui_kit::IntoElement + use<T, F> {
    use gpui_kit::{Styled as _, canvas};

    let view = cx.entity().downgrade();
    canvas(move |bounds, _, cx| {
        let width = bounds.size.width;
        if width != previous {
            cx.defer(move |cx| {
                // The pane may have closed since layout.
                view.update(cx, |this, cx| {
                    resize(this, width);
                    cx.notify();
                }).ok();
            });
        }
    }, |_, (), _, _| ()).absolute().size_full()
}

use longhand_core::Slug;
use longhand_core::scene::SceneMeta;
use longhand_core::story::{Event, Fact, RecordKind, RecordRef, Thread};

use crate::binder::BinderRef;
use crate::create::Create;

/// What a story view or sheet asks of the workspace.
#[derive(Debug, Clone)]
pub enum StoryEvent {
    /// Open an item (Enter on a row, node or cell's fact; a reference in a
    /// sheet).
    Open(BinderRef),
    /// Open an item in the companion split pane.
    OpenToSide(BinderRef),
    /// Open the scene of a finding's first passage, with the passage selected.
    OpenPassage(Slug),
    /// Open a scene with the cursor at this place in it.
    OpenScene { scene: Slug, at: usize },
    /// The selection changed; the inspector shows the selected item.
    Selected(Option<BinderRef>),
    /// A sheet's or the calendar editor's contents changed: save after a
    /// pause.
    Changed,
    /// A view changed a fact (the knowledge matrix sets a cell's state):
    /// save it now.
    SaveFact(Box<Fact>),
    /// Mark a stale record up to date (a record sheet's header button):
    /// restamp the scenes that changed.
    MarkUpToDate(RecordRef),
    ReviewFact(Slug),
    /// The writer typed the name of something new in a sheet's picker.
    Create(Create),
    /// A scene's details were edited on its card or in its row: shown there
    /// already, and to write after a pause.
    SceneMeta(Box<SceneMeta>),
    /// Multiple scenes' details were edited together (e.g. multi-select batch update).
    BatchSceneMeta(Vec<SceneMeta>),
    /// A card was dropped at this place in a section, once it is out of
    /// where it was.
    PlaceScene { scene: Slug, section: Slug, at: usize },
    /// Multiple selected cards were dropped together into a section at `at`.
    PlaceScenes { scenes: Vec<Slug>, section: Slug, at: usize },
    /// A collapsed section card was dragged before or after another section.
    MoveSectionBeside { section: Slug, beside: Slug, after: bool },
    /// A collapsed section card was dragged into a parent container section.
    MoveSectionInto { section: Slug, parent: Slug },
    /// Insert a new scene directly in `section` at `at` (e.g. ghost card or context menu).
    InsertScene { section: Slug, at: usize },
    /// Duplicate a scene (prose and metadata) right after it in its section.
    DuplicateScene(Slug),
    /// Choose the open event's time in a panel.
    ChooseTime,
    /// Choose the selected scene's POV or threads from a list.
    PickForScene(ScenePicker),
    /// Show the same subset of scenes in both planning views.
    FilterScenes(crate::manuscript::model::Filters),
    /// Follow a thread into the outline within the current section.
    OutlineThread(Slug),
    FilterField(String),
    EditField { target: BinderRef, key: String },
    /// Mount an inline prose editor for `scene` inside the active ReadingView,
    /// optionally focusing at byte offset `at`.
    MountEditor { scene: Slug, at: Option<usize> },
    /// Create a new direct child item inside an empty parent section in Read.
    NewChildSection { level: Slug },
    /// Navigate Outline or Corkboard up to a parent container (`None` = Project)
    /// or drill down into a specific container section (`Some(id)`).
    ScopeSection(Option<Slug>),
    /// A section's synopsis was edited in Outline or Corkboard.
    SectionSynopsis { section: Slug, synopsis: String },
    /// A section's title was edited inline in Outline.
    RenameSection { section: Slug, title: String },
    /// Add a new child section or scene inside `parent` from Outline or Corkboard.
    AddItem { parent: Option<Slug>, level: Slug },
    /// Delete a scene or section directly from Outline or Corkboard.
    DeleteItem(BinderRef),
    /// Make this calendar the project's default calendar.
    SetDefaultCalendar(Slug),
    /// Create an editable project copy of a read-only built-in calendar.
    CustomizeBuiltinCalendar(Slug),
    /// Lazily promote any canonical Codex field into a tracked fact from the Knowledge Matrix.
    PromoteFieldFact,
    /// Add a character (or the Reader) to track knowledge of `fact` in the Knowledge Matrix.
    AddCharacterKnowledge {
        fact: Slug,
        anchor: Option<longhand_core::story::records::Anchor>,
    },
    /// Select an existing revision pass or create a new one from Progress.
    SelectRevisionPass(String),
    CreateRevisionPass(String),
    /// Choose the revision scope (`None` = whole project) from Progress.
    SelectRevisionScope(Option<Slug>),
    /// The view changed a mode worth remembering (order, lanes, scrubber
    /// position): persist the UI state.
    StateChanged,
}

/// What [`StoryEvent::PickForScene`] chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScenePicker {
    Pov,
    Threads,
}

/// An event, fact or thread, as a record sheet edits it.
#[derive(Debug, Clone, PartialEq)]
pub enum AnyRecord {
    Event(Event),
    Fact(Fact),
    Thread(Thread),
}

impl AnyRecord {
    pub fn kind(&self) -> RecordKind {
        match self {
            Self::Event(_) => RecordKind::Event,
            Self::Fact(_) => RecordKind::Fact,
            Self::Thread(_) => RecordKind::Thread,
        }
    }

    pub fn id(&self) -> &Slug {
        match self {
            Self::Event(r) => &r.id,
            Self::Fact(r) => &r.id,
            Self::Thread(r) => &r.id,
        }
    }

    pub fn binder_ref(&self) -> BinderRef {
        BinderRef::story(self.kind(), self.id().clone())
    }
}
