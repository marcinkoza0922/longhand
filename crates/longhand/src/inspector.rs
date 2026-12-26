//! The inspector: the right panel, showing context for the open item
//! (`docs/design/ui/README.md#layout`).
//!
//! For a scene, three tabs separate its tasks: **Details** (its metadata form),
//! **Story** (continuity, Codex mentions, ambiguous names,
//! events shown and records derived from it), and **Review** (orphaned notes,
//! findings, open comments and suggestions, revision marks and closed notes).
//! For an entity: whether it's stale, the scenes that mention it and what
//! refers to it. For an event, fact or thread: a summary, whether it's stale
//! and what refers to it. For a finding: its passages and what to do about it
//! (`finding`). Every completed edit in the form is reported to the workspace
//! as the scene's whole new metadata.
//!
//! Keyboard: every control, section header and row that leads somewhere is a
//! tab stop (Tab and Shift-Tab come from GPUI Kit's root); Enter or Space
//! activates a row or toggles a section; Ctrl+PageUp/PageDown switch scene tabs.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{SelectItem, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::{SceneMeta, SceneStatus};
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
mod section_threads;
mod story;
mod subjects;
mod tabs;
mod threads;
mod time;
pub use annotations::{AnnotationList, AnnotationRequest, AnnotationRow};
pub(crate) use editing::parse_goal;
pub use finding::{FindingAction, FindingInfo, PassagePlace, PassageRow, ScenePassageRow};
pub(crate) use render::thousands;
use render::{empty_note, field, field_with_tooltip};
pub use section_threads::SectionInfo;
pub use story::{Link, RecordInfo, StaleScene, TimeShown};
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
    Scene(SceneInfo),
    Entity(EntityInfo),
    /// An event, fact or thread.
    Record(RecordInfo),
    Finding(FindingInfo),
}

impl Subject {
    fn same_identity(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Section(a), Self::Section(b)) => a.id == b.id,
            (Self::Scene(a), Self::Scene(b)) => a.meta.id == b.meta.id,
            (Self::Entity(a), Self::Entity(b)) => a.id == b.id,
            (Self::Record(a), Self::Record(b)) => a.target == b.target,
            (Self::Finding(a), Self::Finding(b)) => a.id == b.id,
            (Self::None | Self::Section(_) | Self::Scene(_) | Self::Entity(_) | Self::Record(_) | Self::Finding(_), _) => {
                false
            }
        }
    }
}

#[derive(Clone)]
pub struct SceneInfo {
    pub meta: SceneMeta,
    /// Show an editable Title field in the inspector (omitted when the scene
    /// editor itself is open, since its title is already editable on the page).
    pub show_title: bool,
    /// Entities mentioned in the scene's prose (as saved), most mentioned first.
    pub mentions: Vec<(Slug, usize)>,
    /// Names in the prose that more than one entity uses: the name, the
    /// entities, and how often it occurs.
    pub ambiguous: Vec<(String, Vec<Slug>, usize)>,
    /// Its story time, resolved.
    pub time: TimeShown,
    /// Inherited author from enclosing folder, manuscript byline, or project author.
    pub inherited_author: String,
    /// All Codex `location` (and subtype) entries, `(id, name)`.
    pub locations: Vec<(Slug, String)>,
    /// Every thread in the project, `(id, title)`, for the threads field.
    pub threads: Vec<(Slug, String)>,
    /// Threads inherited from enclosing sections, besides the scene's own.
    pub inherited_threads: Vec<Slug>,
    /// Threads it's in through the events it shows, besides its own.
    pub event_threads: Vec<Slug>,
    /// The events it shows (`depicted_in`), in story order: id, title.
    pub depicted: Vec<(Slug, String)>,
    /// Records derived from it (`source_hashes`): target, title, kind
    /// ("Event", "Character"), and whether it's stale.
    pub based_on: Vec<(BinderRef, String, String, bool)>,
    pub continuity: Rc<continuity::SceneContinuity>,
    /// The open findings with a passage in it, and those of deleted scenes
    /// that could be placed here.
    pub findings: Vec<ScenePassageRow>,
    /// Every scene id, to read a relative time's bare id as a scene's.
    pub scenes: Rc<HashSet<Slug>>,
    /// The novel's calendars, to read a date as it's typed.
    pub calendars: Rc<Calendars>,
}

#[derive(Clone)]
pub struct EntityInfo {
    pub id: Slug,
    pub provenance: longhand_core::entity::Provenance,
    /// Scenes that mention the entity, in reading order: id, title, count.
    pub mentioned_in: Vec<(Slug, String, usize)>,
    /// What refers to the entity: where to go, a label such as "POV of
    /// Dockside" or "owner of The Brass Key", and how, for story records
    /// ("event · participants").
    pub referenced_by: Vec<(BinderRef, String, String)>,
    /// The scenes that changed since it was written, if it's stale.
    pub stale: Vec<StaleScene>,
}

#[expect(clippy::large_enum_variant, reason = "held one at a time, not in bulk; boxing would only add indirection")]
#[derive(Debug, Clone, PartialEq)]
pub enum InspectorEvent {
    Feedback(crate::sheet::FeedbackAction,Option<String>),
    Decide(Rc<crate::story::issues_view::Row>,bool),
    Proofread(Rc<crate::story::issues_view::Row>,crate::story::issues_view::Proofread),
    Reply(longhand_core::review::ReviewKey),
    ShowInIssues(longhand_core::review::ReviewKey),
    /// The writer edited the scene's metadata in the inspector.
    SceneMetaChanged(SceneMeta),
    /// The writer edited a section's synopsis in the inspector.
    SectionSynopsisChanged { section: Slug, synopsis: String },
    /// The writer edited a section's author override in the inspector.
    SectionAuthorChanged { section: Slug, author: Option<String> },
    /// The writer edited a section's threads in the inspector.
    SectionThreadsChanged { section: Slug, threads: Vec<Slug> },
    /// The writer opened or closed More in the scene's form.
    MoreToggled,
    /// The writer switched the inspector's active scene tab.
    TabChanged(InspectorTab),
    /// The writer collapsed or expanded an inspector section.
    SectionsChanged,
    /// Choose the scene's time in a panel.
    ChooseTime,
    /// The writer picked something to open.
    Open(BinderRef),
    /// The writer typed the name of something new in a picker.
    Create(Create),
    /// The writer acted on an annotation of the open scene.
    Annotation(AnnotationRequest),
    /// The writer acted on a finding or one of its passages.
    Finding(FindingAction),
    /// The writer checked a stale record (an entity, event, fact or
    /// thread) against its changed scenes.
    MarkUpToDate(BinderRef),
    ReviewFact(Slug),
    TrackFact { fact: Slug, scene: Slug, track: bool },
}

pub(crate) const STATUSES: [SceneStatus; 5] =
    [SceneStatus::Idea, SceneStatus::Outline, SceneStatus::Draft, SceneStatus::Revised, SceneStatus::Final];

/// A row in the status select.
#[derive(Clone)]
pub(crate) struct StatusItem(pub(crate) SceneStatus);

impl SelectItem for StatusItem {
    type Value = SceneStatus;

    fn title(&self) -> SharedString {
        self.0.label().into()
    }

    fn value(&self) -> &SceneStatus {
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
    all_facts: bool,
    /// Continuity facts whose extra sources/tracking details are expanded.
    expanded_facts: HashSet<Slug>,
    /// Long lists currently expanded past their default cap, by list key.
    expanded_lists: HashSet<String>,
    /// Active scene tab.
    tab: InspectorTab,
    /// Explicit section collapse overrides (true = collapsed, false = expanded).
    section_overrides: HashMap<Section, bool>,
    subject: Subject,
    cards: Cards,
    focus: FocusHandle,
    title: Entity<InputState>,
    status: Entity<SelectState<Vec<StatusItem>>>,
    pov: Entity<SelectState<ChoiceDelegate<Slug>>>,
    pov_delegate: ChoiceDelegate<Slug>,
    location: Entity<SelectState<ChoiceDelegate<Slug>>>,
    location_delegate: ChoiceDelegate<Slug>,
    author: Entity<InputState>,
    /// Its own, not one of `stops`: those move along when fields appear.
    more_focus: FocusHandle,
    synopsis: Entity<TextareaState>,
    /// The scene's story time as text (`crate::story::time_text`).
    time: Entity<InputState>,
    /// Inline filter for large entity/record mention and reference lists.
    list_filter: Entity<InputState>,
    /// Why the time field's text isn't applied.
    time_error: Option<SharedString>,
    /// A valid edit that hasn't been accepted or cancelled yet.
    draft: Option<editing::Draft>,
    /// More is open: the form shows story time and threads.
    more: bool,
    /// The open scene's annotations, when a scene is shown.
    annotations: Option<AnnotationList>,
    review_field:Option<String>,
    scene_review: Option<longhand_core::stats::revision::ReviewState>,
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
    /// With `more`, the scene's form starts with every field shown.
    pub fn new(
        cards: Cards,
        more: bool,
        tab: InspectorTab,
        collapsed: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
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
            all_facts: false,
            expanded_facts: HashSet::new(),
            expanded_lists: HashSet::new(),
            tab,
            section_overrides: tabs::initial_overrides(collapsed),
            cards,
            focus: cx.focus_handle(),
            title,
            status,
            pov,
            pov_delegate,
            location,
            location_delegate,
            author,
            more_focus: cx.focus_handle().tab_stop(true),
            synopsis,
            time,
            list_filter,
            time_error: None,
            draft: None,
            more,
            annotations: None,
            review_field:None,
            scene_review: None,
            comparisons:Default::default(),
            feedback: Vec::new(),
            stops: vec![cx.focus_handle().tab_stop(true)],
            next_stop: 0,
            _subscriptions: subscriptions,
        }
    }

    /// Show a subject. Called whenever the open item or the project changes;
    /// for the same scene, inputs the writer is editing keep their text.
    pub(crate) fn set_scene_review(&mut self, state: Option<longhand_core::stats::revision::ReviewState>) {
        self.scene_review = state;
    }

    pub(crate) fn set_review_field(&mut self,field:Option<String>,cx:&mut Context<Self>){
        self.review_field=field;
        cx.notify();
    }
    pub(crate) fn set_comparisons(&mut self, comparisons:HashMap<String,longhand_core::diff::Diff>){
        self.comparisons=comparisons;
    }

    #[cfg(test)]
    pub(crate) fn saved_feedback_rows(&self) -> &[Rc<crate::story::issues_view::Row>] {
        &self.feedback
    }

    pub fn set_feedback(&mut self, rows: Vec<Rc<crate::story::issues_view::Row>>, cx:&mut Context<Self>){
        self.feedback=rows;
        cx.notify();
    }

    pub fn set_subject(&mut self, subject: Subject, cards: Cards, window: &mut Window, cx: &mut Context<Self>) {
        let same = self.subject.same_identity(&subject);
        self.cards = cards;
        if let Subject::Scene(info) = &subject {
            self.load_scene(&info.meta, &info.locations, &info.inherited_author, !same, window, cx);
            self.load_time(info, !same, window, cx);
        } else if let Subject::Section(info) = &subject {
            let (focused, text) = textarea_state(&self.synopsis, window, cx);
            if !(same && (focused || text.trim() == info.synopsis)) {
                self.synopsis.update(cx, |input, cx| input.set_value(info.synopsis.clone(), window, cx));
            }
            self.sync_author(info.author.as_deref(), &info.inherited_author, !same, window, cx);
        }
        if !same {
            self.review_field=None;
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

    /// Focus the first control: the scene's first visible field on Details,
    /// or the first interactive row/section header on other tabs and subjects.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.subject {
            Subject::Scene(info) if self.tab == InspectorTab::Details => {
                if info.show_title {
                    self.title.update(cx, |input, cx| input.focus(window, cx));
                } else {
                    self.status.focus_handle(cx).focus(window, cx);
                }
            }
            Subject::Scene(_) | Subject::Section(_) | Subject::Entity(_) | Subject::Record(_) | Subject::Finding(_) => {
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

    #[cfg(test)]
    pub fn subject(&self) -> &Subject {
        &self.subject
    }

    #[cfg(test)]
    pub fn pov_open(&self, cx: &App) -> bool {
        self.pov.read(cx).is_open()
    }

    /// The scene's metadata as last applied, if a scene is shown.
    pub fn scene_meta(&self) -> Option<&SceneMeta> {
        match &self.subject {
            Subject::Scene(info) => Some(&info.meta),
            Subject::Section(_) | Subject::None | Subject::Entity(_) | Subject::Record(_) | Subject::Finding(_) => None,
        }
    }

    // ---- Loading -------------------------------------------------------

    /// Put `meta` in the form. With `reset` (another scene) every field
    /// takes the new value; otherwise a field keeps its text while it has
    /// focus, or when the text already means the same.
    fn load_scene(
        &mut self,
        meta: &SceneMeta,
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
