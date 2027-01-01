//! The story views and records in the app (`docs/design/ui/views/README.md`):
//! the timeline, the knowledge matrix, the thread graph and the issues,
//! the sheets for events, facts and threads, and
//! the calendar editor. Each opens in the
//! editor area like a document or an entity sheet.
//!
//! Views and sheets don't hold the project: the workspace gives them what
//! they show (`new`, `project_changed`) and acts on their [`StoryEvent`]s.

#![expect(dead_code, reason = "milestone 6: the views and sheets are being built against this module")]

pub mod calendar_editor;
pub mod colors;
pub mod issues_view;
pub mod knowledge_view;
pub mod record_sheet;
pub mod thread_graph;
pub mod time_text;
pub mod timeline_view;
pub mod toolbar;

use crate::page::measure_width;

use longhand_core::Slug;
use longhand_core::scene::DocumentMeta;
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
    /// Open the document of an issue's first passage, with the passage selected.
    OpenPassage(Slug),
    /// Open a document with the cursor at this place in it.
    OpenDocument { scene: Slug, at: usize },
    /// The selection changed; the inspector shows the selected item.
    Selected(Option<BinderRef>),
    /// A sheet's or the calendar editor's contents changed: save after a
    /// pause.
    Changed,
    /// A view changed a fact (the knowledge matrix sets a cell's state):
    /// save it now.
    SaveFact(Box<Fact>),
    /// Mark a stale record up to date (a record sheet's header button):
    /// restamp the documents that changed.
    MarkUpToDate(RecordRef),
    ReviewFact(Slug),
    /// The writer typed the name of something new in a sheet's picker.
    Create(Create),
    /// A document's details were edited on its card or in its row: shown there
    /// already, and to write after a pause.
    DocumentMeta(Box<DocumentMeta>),
    /// Multiple documents' details were edited together (e.g. multi-select batch update).
    BatchDocumentMeta(Vec<DocumentMeta>),
    /// A card was dropped at this place in a section, once it is out of
    /// where it was.
    PlaceDocument { scene: Slug, section: Slug, at: usize },
    /// Multiple selected cards were dropped together into a section at `at`.
    PlaceDocuments { scenes: Vec<Slug>, section: Slug, at: usize },
    /// A structural drop, resolved again against the current binder.
    ReorderCards(crate::manuscript::corkboard::reorder::CardMove),
    /// Insert a new document directly in `section` at `at` (e.g. ghost card or context menu).
    InsertDocument { section: Slug, at: usize },
    /// Duplicate a document (prose and metadata) right after it in its section.
    DuplicateDocument(Slug),
    /// Choose the open event's time in a panel.
    ChooseTime,
    /// Choose the selected document's POV or threads from a list.
    PickForDocument(DocumentPicker),
    /// Show the same subset of documents in both planning views.
    FilterDocuments(crate::manuscript::model::Filters),
    /// Follow a thread into the outline within the current section.
    OutlineThread(Slug),
    /// Mount an inline prose editor for `scene` inside the active ReadingView,
    /// optionally focusing at byte offset `at`.
    MountEditor { scene: Slug, at: Option<usize> },
    /// Create a new direct child item inside an empty parent section in Read.
    NewChildSection { level: Slug },
    /// Navigate Outline or Corkboard up to a parent container (`None` = Project)
    /// or drill down into a specific container section (`Some(id)`).
    ScopeSection(Option<Slug>),
    ShowInFolder(crate::manuscript::ItemRef),
    /// A section's synopsis was edited in Outline or Corkboard.
    SectionSynopsis { section: Slug, synopsis: String },
    /// A section's title was edited inline in Outline.
    RenameSection { section: Slug, title: String },
    /// Add a new child section or document inside `parent` from Outline or Corkboard.
    AddItem { parent: Option<Slug>, level: Slug },
    /// Delete a document or section directly from Outline or Corkboard.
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
    SetStage(Option<Slug>, Option<longhand_core::levels::Stage>),
    ProgressFeedback(Option<Slug>, Option<longhand_core::review::Kind>, Option<longhand_core::review::Outcome>, bool),
    ProgressSnapshot,
    SelectRevisionScope(Option<Slug>),
    /// The view changed a mode worth remembering (order, lanes, scrubber
    /// position): persist the UI state.
    StateChanged,
}

/// What [`StoryEvent::PickForDocument`] chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentPicker {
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
