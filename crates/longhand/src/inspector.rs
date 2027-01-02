//! The inspector: the right panel, showing context for the open item
//! (`docs/design/ui/README.md#layout`).
//!
//! A document's **Details** tab edits its metadata. **Story** shows
//! continuity, Codex mentions, ambiguous names, depicted events and
//! records derived from the document. **Review** groups feedback for
//! the current document or Codex entry (docs/spec/review.md#review-001).
//! Entries show mentions, references and staleness. Events, facts and
//! threads show a summary, staleness and references. An issue shows its
//! passages and available actions (`finding`). Completing a document
//! field reports the full updated metadata to the workspace.
//!
//! Keyboard: every control, section header and row that leads somewhere is a
//! tab stop (Tab and Shift-Tab come from GPUI Kit's root); Enter or Space
//! activates a row or toggles a section; Ctrl+PageUp/PageDown switch document tabs.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{SelectItem, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::{DocumentMeta, DocumentStatus};
use longhand_core::story::Calendars;

use crate::binder::BinderRef;
use crate::choice_select::ChoiceDelegate;
use crate::codex::Cards;
use crate::create::Create;

mod annotations;
pub(crate) mod continuity;
mod editing;
mod finding;
mod form;
mod render;
mod groups;
pub(crate) mod item;
mod review;
mod section_threads;
mod story;
mod subjects;
use crate::disclosure;
pub(crate) mod related;
mod tabs;
mod threads;
mod time;
pub use annotations::{AnnotationList, AnnotationRequest, AnnotationRow};
pub(crate) use editing::parse_goal;
pub use finding::{IssueAction, IssueInfo, PassagePlace, PassageRow, DocumentPassageRow};
pub(crate) use render::thousands;
use render::{empty_note, field, field_with_tooltip};
pub use section_threads::SectionInfo;
pub use story::{Link, RecordInfo, StaleDocument, TimeShown};
pub use tabs::InspectorTab;
use tabs::Section;

pub const CONTEXT: &str = "Inspector";

actions!(inspector, [CancelValue, NextTab, PreviousTab]);

/// What the inspector shows. Built by the workspace from the project.
#[expect(clippy::large_enum_variant, reason = "held one at a time, not in bulk; boxing would only add indirection")]
#[derive(Clone)]
pub enum Subject {
    None,
    Section(SectionInfo),
    Document(DocumentInfo),
    Entity(EntityInfo),
    /// An event, fact or thread.
    Record(RecordInfo),
    Issue(IssueInfo),
}

#[derive(Clone)]
pub struct DocumentInfo {
    pub meta: DocumentMeta,
    pub item: Option<Box<longhand_core::project::ItemSettings>>,
    /// Entries mentioned in the document's prose (as saved), most mentioned first.
    pub mentions: Vec<(Slug, usize)>,
    /// Names in the prose that more than one entry uses: the name, the
    /// entries, and how often it occurs.
    pub ambiguous: Vec<(String, Vec<Slug>, usize)>,
    /// Its story time, resolved.
    pub time: TimeShown,
    /// Inherited author from enclosing folder, manuscript byline, or project author.
    pub inherited_author: String,
    /// All Codex `location` (and subtype) entries, `(id, name)`.
    pub locations: Vec<(Slug, String)>,
    /// Every thread in the project, `(id, title)`, for the threads field.
    pub threads: Vec<(Slug, String)>,
    /// Threads inherited from enclosing folders, besides the document's own.
    pub inherited_threads: Vec<Slug>,
    /// Threads it's in through the events it shows, besides its own.
    pub event_threads: Vec<Slug>,
    /// The events it shows (`depicted_in`), in story order: id, title.
    pub depicted: Vec<(Slug, String)>,
    /// Records derived from it (`source_hashes`): target, title, kind
    /// ("Event", "Character"), and whether it's stale.
    pub based_on: Vec<(BinderRef, String, String, bool)>,
    pub continuity: Rc<continuity::DocumentContinuity>,
    /// The open issues with a passage in it, and those of deleted documents
    /// that could be placed here.
    pub findings: Vec<DocumentPassageRow>,
    /// Every document id, to read a relative time's bare id as a document's.
    pub scenes: Rc<HashSet<Slug>>,
    /// The novel's calendars, to read a date as it's typed.
    pub calendars: Rc<Calendars>,
}

#[derive(Clone)]
pub struct EntityInfo {
    pub id: Slug,
    pub provenance: longhand_core::entity::Provenance,
    /// Documents that mention the entry, in reading order: id, title, count.
    pub mentioned_in: Vec<(Slug, String, usize)>,
    /// What refers to the entry: where to go, a label such as "POV of
    /// Dockside" or "owner of The Brass Key", and how, for story records
    /// ("event · participants").
    pub referenced_by: Vec<(BinderRef, String, String)>,
    /// The documents that changed since it was written, if it's stale.
    pub stale: Vec<StaleDocument>,
}

#[expect(clippy::large_enum_variant, reason = "held one at a time, not in bulk; boxing would only add indirection")]
#[derive(Debug, Clone, PartialEq)]
pub enum InspectorEvent {
    OpenRelated(longhand_core::related::Relation),
    RemoveRelated(longhand_core::related::Relation),
    ReviewPreview(Option<(longhand_core::review::ReviewKey, ReviewTarget)>),
    ReviewSelection(Option<ReviewTarget>),
    RevealAnnotation(String),
    RevealPassage(Slug, usize),
    Jump(Rc<crate::story::issues_view::Row>,usize),
    PlaceEntry(longhand_core::review::ReviewKey),
    MarkCurrent(Rc<crate::story::issues_view::Row>),
    Decide(Rc<crate::story::issues_view::Row>,bool),
    Proofread(Rc<crate::story::issues_view::Row>,crate::story::issues_view::Proofread),
    Reply(longhand_core::review::ReviewKey),
    ShowInIssues(longhand_core::review::ReviewKey),
    /// The writer edited the document's metadata in the inspector.
    DocumentMetaChanged(DocumentMeta),
    PlanningDocumentMetaChanged(EntityId, Box<DocumentMeta>),
    ItemChanged { before: Box<longhand_core::project::ItemSettings>, after: Box<longhand_core::project::ItemSettings> },
    /// The writer edited a folder's synopsis in the inspector.
    SectionSynopsisChanged { section: Slug, synopsis: String },
    /// The writer edited a folder's author override in the inspector.
    SectionAuthorChanged { section: Slug, author: Option<String> },
    /// The writer edited a folder's threads in the inspector.
    SectionThreadsChanged { section: Slug, threads: Vec<Slug> },
    /// The writer switched the inspector's active document tab.
    TabChanged(InspectorTab),
    /// The writer collapsed or expanded an inspector section.
    SectionsChanged,
    /// Choose the document's time in a panel.
    ChooseTime,
    /// The writer picked something to open.
    Open(BinderRef),
    /// The writer typed the name of something new in a picker.
    Create(Create),
    /// The writer acted on an annotation of the open document.
    Annotation(AnnotationRequest),
    /// The writer acted on an issue or one of its passages.
    Issue(IssueAction),
    /// The writer checked a stale record (an entry, event, fact or
    /// thread) against its changed documents.
    MarkUpToDate(BinderRef),
    ReviewFact(Slug),
    TrackFact { fact: Slug, scene: Slug, track: bool },
}

pub(crate) const STATUSES: [DocumentStatus; 5] =
    [DocumentStatus::Idea, DocumentStatus::Outline, DocumentStatus::Draft, DocumentStatus::Revised, DocumentStatus::Final];

/// A row in the status select.
#[derive(Clone)]
pub(crate) struct StatusItem(pub(crate) DocumentStatus);

impl SelectItem for StatusItem {
    type Value = DocumentStatus;

    fn title(&self) -> SharedString {
        self.0.label().into()
    }

    fn value(&self) -> &DocumentStatus {
        &self.0
    }
}

    /// Theme colors used while rendering, copied out so `cx` stays free.
#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    hover: Hsla,
    ring: Hsla,
    link: Hsla,
    danger: Hsla,
    warning: Hsla,
    bar_track: Hsla,
    border: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            hover: theme.list_hover,
            ring: theme.ring,
            link: theme.link,
            danger: theme.danger,
            warning: theme.warning,
            bar_track: theme.border,
            border: theme.border,
        }
    }
}

pub struct Inspector {
    metadata_cue: crate::metadata_feedback::Cue,
    all_facts: bool,
    /// Continuity facts whose extra sources/tracking details are expanded.
    expanded_facts: HashSet<Slug>,
    /// Long lists currently expanded past their default cap, by list key.
    expanded_lists: HashSet<String>,
    /// Active document tab.
    tab: InspectorTab,
    /// Explicit section collapse overrides (true = collapsed, false = expanded).
    section_overrides: HashMap<Section, bool>,
    subject: Subject,
    disclosure: std::collections::BTreeMap<Section, disclosure::Disclosure>,
    #[cfg(test)]
    pub(crate) shot_headers: HashMap<String, (FocusHandle, bool)>,
    related: Vec<related::Material>,
    cards: Cards,
    focus: FocusHandle,
    title: Entity<InputState>,
    item: item::Fields,
    status: Entity<SelectState<Vec<StatusItem>>>,
    pov: Entity<SelectState<ChoiceDelegate<Slug>>>,
    pov_delegate: ChoiceDelegate<Slug>,
    location: Entity<SelectState<ChoiceDelegate<Slug>>>,
    location_delegate: ChoiceDelegate<Slug>,
    author: Entity<InputState>,
    synopsis: Entity<TextareaState>,
    /// The document's story time as text (`crate::story::time_text`).
    time: Entity<InputState>,
    /// Inline filter for large entry/record mention and reference lists.
    list_filter: Entity<InputState>,
    /// Why the time field's text isn't applied.
    time_error: Option<SharedString>,
    /// A valid edit that hasn't been accepted or cancelled yet.
    draft: Option<editing::Draft>,
    /// The open document's annotations, when a document is shown.
    annotations: Option<AnnotationList>,
    review_field:Option<String>,
    review:review::Review,
    document_review: Option<longhand_core::stats::revision::ReviewState>,
    comparisons:HashMap<String,longhand_core::diff::Diff>,
    feedback: Vec<Rc<crate::story::issues_view::Row>>,
    /// Focus handles for section headers and rows, in the order they're
    /// drawn; the first is always there, for [`Inspector::focus`].
    stops: Vec<FocusHandle>,
    next_stop: usize,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<InspectorEvent> for Inspector {}

impl Inspector {
    pub fn new(
        cards: Cards,
        tab: InspectorTab,
        collapsed: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
        let item = item::Fields::inspector(window, cx);
        let status = cx.new(|cx| SelectState::new(STATUSES.map(StatusItem).to_vec(), None, window, cx));
        let pov_delegate = editing::pov_delegate(&cards, None);
        let pov = cx.new(|cx| SelectState::new(pov_delegate.clone(), None, window, cx).searchable(true));
        let location_delegate = editing::location_delegate(&cards, &[], None);
        let location = cx.new(|cx| SelectState::new(location_delegate.clone(), None, window, cx).searchable(true));
        let author = cx.new(|cx| InputState::new(window, cx).placeholder("Author"));
        let synopsis = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 5));
        let time = cx.new(|cx| InputState::new(window, cx).placeholder("Date, range, or relative to a scene"));
        let list_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter mentions and references…"));
        let subscriptions = vec![
            cx.observe_keystrokes(Self::review_keystroke),
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.end_preview(cx);
                }
            }),
            cx.subscribe_in(&title, window, Self::on_title_event),
            cx.subscribe_in(&status, window, Self::on_status_event),
            cx.subscribe_in(&pov, window, Self::on_pov_event),
            cx.subscribe_in(&location, window, Self::on_location_event),
            cx.subscribe_in(&author, window, Self::on_author_event),
            cx.subscribe_in(&synopsis, window, Self::on_synopsis_event),
            cx.subscribe_in(&time, window, Self::on_time_event),
            cx.subscribe_in(&list_filter, window, |_, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            subject: Subject::None,
            disclosure: Default::default(),
            #[cfg(test)]
            shot_headers: HashMap::new(),
            related: Vec::new(),
            all_facts: false,
            expanded_facts: HashSet::new(),
            expanded_lists: HashSet::new(),
            tab,
            section_overrides: tabs::initial_overrides(collapsed),
            cards,
            focus: cx.focus_handle(),
            title,
            item,
            status,
            pov,
            pov_delegate,
            metadata_cue: Default::default(),
            location,
            location_delegate,
            author,
            synopsis,
            time,
            list_filter,
            time_error: None,
            draft: None,
            annotations: None,
            review_field:None,
            review:review::Review::default(),
            document_review: None,
            comparisons:Default::default(),
            feedback: Vec::new(),
            stops: vec![cx.focus_handle().tab_stop(true)],
            next_stop: 0,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_subject(&mut self, subject: Subject, cards: Cards, window: &mut Window, cx: &mut Context<Self>) {
        let same = self.subject.same_identity(&subject);
        self.sync_item(&subject, same, window, cx);
        self.cards = cards;
        if let Subject::Document(info) = &subject {
            self.load_document(&info.meta, &info.locations, &info.inherited_author, !same, window, cx);
            self.load_time(info, !same, window, cx);
        } else if let Subject::Section(info) = &subject {
            let (focused, text) = textarea_state(&self.synopsis, window, cx);
            if !(same && (focused || text.trim() == info.synopsis)) {
                self.synopsis.update(cx, |input, cx| input.set_value(info.synopsis.clone(), window, cx));
            }
            self.sync_author(info.author.as_deref(), &info.inherited_author, !same, window, cx);
        }
        if !same {
            self.metadata_cue.clear();
            self.disclosure = Default::default();
            self.review_field=None;
            self.end_preview(cx);
            self.review.reset();
            self.annotations=None;
            self.draft = None;
            self.all_facts = false;
            self.expanded_facts.clear();
            self.expanded_lists.clear();
            if !self.list_filter.read(cx).value().is_empty() {
                self.list_filter.update(cx, |input, cx| input.set_value(String::new(), window, cx));
            }
        }
        self.subject = subject;
        cx.notify();
    }

    /// Whether the keyboard is in the inspector.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    pub fn editing_synopsis(&self, window: &Window, cx: &App) -> bool {
        self.synopsis.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Focus the first control: the document's first visible field on Details,
    /// or the first interactive row/section header on other tabs and subjects.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.subject {
            Subject::Section(_) => self.title.update(cx, |input, cx| input.focus(window, cx)),
            Subject::Document(_) if self.tab == InspectorTab::Details => {
                self.title.update(cx, |input, cx| input.focus(window, cx));
            }
            Subject::Document(_) | Subject::Entity(_) if self.tab==InspectorTab::Review=>{
                self.review.first_handle().unwrap_or(&self.focus).focus(window,cx);
            }
            Subject::Document(_) | Subject::Entity(_) | Subject::Record(_) | Subject::Issue(_) => {
                if self.next_stop > 0
                    && let Some(first) = self.stops.first()
                {
                    first.focus(window, cx);
                } else {
                    self.focus.focus(window, cx);
                }
            }
            Subject::None => self.focus.focus(window, cx),
        }
    }

    pub fn subject(&self) -> &Subject {
        &self.subject
    }

    #[cfg(test)]
    pub fn pov_open(&self, cx: &App) -> bool {
        self.pov.read(cx).is_open()
    }

    /// The document's metadata as last applied, if a document is shown.
    pub fn document_meta(&self) -> Option<&DocumentMeta> {
        match &self.subject {
            Subject::Document(info) => Some(&info.meta),
            Subject::Section(_) | Subject::None | Subject::Entity(_) | Subject::Record(_) | Subject::Issue(_) => None,
        }
    }

    // ---- Loading -------------------------------------------------------

    /// Put `meta` in the form. With `reset` (another document) every field
    /// takes the new value; otherwise a field keeps its text while it has
    /// focus, or when the text already means the same.
    fn load_document(
        &mut self,
        meta: &DocumentMeta,
        locations: &[(Slug, String)],
        inherited_author: &str,
        reset: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keeps = |focused: bool, same: bool| !reset && (focused || same);

        let (focused, text) = input_state(&self.title, window, cx);
        let title = crate::scene_title::field_text(&meta.title);
        if !keeps(focused, text.trim() == title) {
            self.title.update(cx, |input, cx| input.set_value(title.to_owned(), window, cx));
        }

        if self.status.read(cx).selected_value() != Some(&meta.status) {
            let status = meta.status;
            self.status.update(cx, |select, cx| select.set_selected_value(&status, window, cx));
        }

        self.sync_pov(meta.pov.as_ref(), reset, window, cx);
        self.sync_location(meta.location.as_ref(), locations, reset, window, cx);
        self.sync_author(meta.author.as_deref(), inherited_author, reset, window, cx);

        let (focused, text) = textarea_state(&self.synopsis, window, cx);
        if !keeps(focused, text.trim() == meta.synopsis) {
            self.synopsis.update(cx, |input, cx| input.set_value(meta.synopsis.clone(), window, cx));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReviewTarget {
    Annotation(String),
    Passage(Slug, usize),
    Prose(std::ops::Range<usize>),
}

/// Whether an input has focus, and its text.
fn input_state(input: &Entity<InputState>, window: &Window, cx: &App) -> (bool, SharedString) {
    let input = input.read(cx);
    (input.focus_handle(cx).is_focused(window), input.value())
}

fn textarea_state(input: &Entity<TextareaState>, window: &Window, cx: &App) -> (bool, SharedString) {
    let input = input.read(cx);
    (input.focus_handle(cx).is_focused(window), input.value())
}

#[cfg(test)]
mod tests;

/// Shared header for a page or file whose only inspector content is Related.
pub(crate) fn item_header(cx: &App) -> Div {
    let colors = Colors::new(cx);
    render::header(colors, cx).text_xs().text_color(colors.muted).child("Inspector")
}
