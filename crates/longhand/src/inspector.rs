//! The inspector: the right panel, showing context for the open item
//! (`docs/design/ui/README.md#layout`).
//!
//! For a scene: its metadata as a form (`form`), the Codex entries its prose
//! mentions and the names it can't link, its annotations (`annotations`),
//! and its story: its time and threads in the form, the events it shows and
//! the records based on it (`story`). For an entity: whether it's stale, the scenes that mention it
//! and what refers to it. For an event, fact or thread: a summary, whether
//! it's stale and what refers to it. For a finding: its passages and what
//! to do about it (`finding`). Every completed edit in the form is
//! reported to the workspace as the scene's whole new metadata.
//!
//! Keyboard: every control, section header and row that leads somewhere is a
//! tab stop (Tab and Shift-Tab come from GPUI Kit's root); Enter or Space
//! activates a row or toggles a section.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::select::{SelectItem, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::{SceneMeta, SceneStatus};
use longhand_core::story::Calendars;

use crate::codex::Cards;
use crate::create::Create;
use crate::binder::BinderRef;

mod annotations;
pub(crate) mod continuity;
mod editing;
mod fields;
pub(crate) use fields::FieldRow;
mod finding;
mod form;
mod render;
mod section_threads;
mod story;
mod subjects;
mod time;
pub use section_threads::SectionInfo;
pub use annotations::{AnnotationList, AnnotationRequest, AnnotationRow};
pub(crate) use editing::parse_goal;
pub use finding::{FindingAction, FindingInfo, PassagePlace, PassageRow, ScenePassageRow};
pub use form::MoreFields;
use render::{empty_note, field};
pub(crate) use render::thousands;
pub use story::{Link, RecordInfo, StaleScene, TimeShown};

pub const CONTEXT: &str = "Inspector";

actions!(inspector, [CancelValue]);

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

#[derive(Clone)]
pub struct SceneInfo {
    pub meta: SceneMeta,
    pub words: usize,
    /// The fields behind More that some scene of the novel uses.
    pub used: MoreFields,
    /// Entities mentioned in the scene's prose (as saved), most mentioned first.
    pub mentions: Vec<(Slug, usize)>,
    /// Names in the prose that more than one entity uses: the name, the
    /// entities, and how often it occurs.
    pub ambiguous: Vec<(String, Vec<Slug>, usize)>,
    /// Its story time, resolved.
    pub time: TimeShown,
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
    EditField { key: String, clear: bool },
    /// Toggle a custom boolean field directly from its checkbox.
    SetBoolField { key: String, value: bool },
    /// The writer edited the scene's metadata in the inspector.
    SceneMetaChanged(SceneMeta),
    /// The writer edited a section's synopsis in the inspector.
    SectionSynopsisChanged { section: Slug, synopsis: String },
    /// The writer edited a section's threads in the inspector.
    SectionThreadsChanged { section: Slug, threads: Vec<Slug> },
    /// The writer opened or closed More in the scene's form.
    MoreToggled,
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

/// The panel's collapsible sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Section {
    Scene,
    Continuity,
    Mentions,
    Ambiguous,
    MentionedIn,
    ReferencedBy,
    Annotations,
    Orphaned,
    Closed,
    Depicts,
    BasedOn,
    Details,
    Stale,
    /// Revision marks, by pass.
    Revisions,
    /// The open scene's findings.
    Findings,
    /// A finding's passages and records.
    Passages,
    Records,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Scene => "Scene",
            Self::Continuity => "Continuity",
            Self::Mentions => "Mentioned in this scene",
            Self::Ambiguous => "Ambiguous names",
            Self::MentionedIn => "Mentioned in",
            Self::ReferencedBy => "Referenced by",
            Self::Annotations => "Comments & suggestions",
            Self::Orphaned => "Orphaned",
            Self::Closed => "Closed",
            Self::Depicts => "Events shown",
            Self::BasedOn => "Based on this scene",
            Self::Details => "Details",
            Self::Stale => "Stale",
            Self::Revisions => "Revision marks",
            Self::Findings => "Findings",
            Self::Passages => "Passages",
            Self::Records => "Involved",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::Continuity => "continuity",
            Self::Mentions => "mentions",
            Self::Ambiguous => "ambiguous",
            Self::MentionedIn => "mentioned-in",
            Self::ReferencedBy => "referenced-by",
            Self::Annotations => "annotations",
            Self::Orphaned => "orphaned",
            Self::Closed => "closed",
            Self::Depicts => "depicts",
            Self::BasedOn => "based-on",
            Self::Details => "details",
            Self::Stale => "stale",
            Self::Revisions => "revisions",
            Self::Findings => "findings",
            Self::Passages => "passages",
            Self::Records => "records",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        let all = [
            Self::Scene,
            Self::Continuity,
            Self::Mentions,
            Self::Ambiguous,
            Self::MentionedIn,
            Self::ReferencedBy,
            Self::Annotations,
            Self::Orphaned,
            Self::Closed,
            Self::Depicts,
            Self::BasedOn,
            Self::Details,
            Self::Stale,
            Self::Revisions,
            Self::Findings,
            Self::Passages,
            Self::Records,
        ];
        all.into_iter().find(|s| s.key() == key)
    }
}

/// The sections that start collapsed: "Closed", changed for screenshots
/// (`cargo xtask shot --collapse`) by `LONGHAND_INSPECTOR_COLLAPSE`, a
/// comma-separated list of section keys to collapse, or with `+` to expand.
fn initially_collapsed() -> HashSet<Section> {
    let mut collapsed = HashSet::from([Section::Closed]);
    for key in std::env::var("LONGHAND_INSPECTOR_COLLAPSE").unwrap_or_default().split(',') {
        match key.trim().strip_prefix('+') {
            Some(key) => Section::from_key(key).map(|s| collapsed.remove(&s)),
            None => Section::from_key(key.trim()).map(|s| collapsed.insert(s)),
        };
    }
    collapsed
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
    success: Hsla,
    bar: Hsla,
    bar_track: Hsla,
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
            success: theme.success,
            bar: theme.progress_bar,
            bar_track: theme.border,
        }
    }
}

pub struct Inspector {
    pub(crate) fields: Vec<FieldRow>,
    all_facts: bool,
    subject: Subject,
    cards: Cards,
    focus: FocusHandle,
    title: Entity<InputState>,
    status: Entity<SelectState<Vec<StatusItem>>>,
    pov_focus: FocusHandle,
    /// Its own, not one of `stops`: those move along when fields appear.
    more_focus: FocusHandle,
    synopsis: Entity<TextareaState>,
    goal: Entity<InputState>,
    /// The scene's story time as text (`crate::story::time_text`).
    time: Entity<InputState>,
    /// Why the time field's text isn't applied.
    time_error: Option<SharedString>,
    /// Why the goal field's text isn't applied.
    goal_error: Option<SharedString>,
    /// A valid edit that hasn't been accepted or cancelled yet.
    draft: Option<editing::Draft>,
    /// More is open: the form shows every field.
    more: bool,
    /// The fields shown without it.
    needed: MoreFields,
    collapsed: HashSet<Section>,
    /// The open scene's annotations, when a scene is shown.
    annotations: Option<AnnotationList>,
    /// Focus handles for section headers and rows, in the order they're
    /// drawn; the first is always there, for [`Inspector::focus`].
    stops: Vec<FocusHandle>,
    next_stop: usize,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<InspectorEvent> for Inspector {}

impl Inspector {
    /// With `more`, the scene's form starts with every field shown.
    pub fn new(cards: Cards, more: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
        let status = cx.new(|cx| SelectState::new(STATUSES.map(StatusItem).to_vec(), None, window, cx));
        let synopsis = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 10).placeholder("What happens"));
        let goal = cx.new(|cx| InputState::new(window, cx).placeholder("None"));
        let time = cx.new(|cx| InputState::new(window, cx).placeholder("Date, range or relative time"));
        let subscriptions = vec![
            cx.subscribe_in(&title, window, Self::on_title_event),
            cx.subscribe_in(&status, window, Self::on_status_event),
            cx.subscribe_in(&synopsis, window, Self::on_synopsis_event),
            cx.subscribe_in(&goal, window, Self::on_goal_event),
            cx.subscribe_in(&time, window, Self::on_time_event),
        ];
        Self {
            subject: Subject::None,
            fields: Vec::new(),
            all_facts: false,
            cards,
            focus: cx.focus_handle(),
            title,
            status,
            pov_focus: cx.focus_handle(),
            more_focus: cx.focus_handle().tab_stop(true),
            synopsis,
            goal,
            time,
            time_error: None,
            goal_error: None,
            draft: None,
            more,
            needed: MoreFields::default(),
            // Closed annotations are history; shown on request.
            collapsed: initially_collapsed(),
            annotations: None,
            stops: vec![cx.focus_handle().tab_stop(true)],
            next_stop: 0,
            _subscriptions: subscriptions,
        }
    }

    /// Show a subject. Called whenever the open item or the project changes;
    /// for the same scene, inputs the writer is editing keep their text.
    pub fn set_subject(&mut self, subject: Subject, cards: Cards, window: &mut Window, cx: &mut Context<Self>) {
        let mut same = false;
        if let Subject::Scene(info) = &subject {
            same = matches!(&self.subject, Subject::Scene(old) if old.meta.id == info.meta.id);
            self.load_scene(&info.meta, !same, window, cx);
            self.load_time(info, !same, window, cx);
        } else if let Subject::Section(info) = &subject {
            same = matches!(&self.subject, Subject::Section(old) if old.id == info.id);
            let (focused, text) = textarea_state(&self.synopsis, window, cx);
            if !(same && (focused || text.trim() == info.synopsis)) {
                self.synopsis.update(cx, |input, cx| input.set_value(info.synopsis.clone(), window, cx));
            }
        }
        if !same {
            self.draft = None;
        }
        self.subject = subject;
        self.update_needed_fields(!same);
        self.cards = cards;
        cx.notify();
    }

    /// Whether the keyboard is in the inspector.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    pub fn editing_synopsis(&self, window: &Window, cx: &App) -> bool {
        self.synopsis.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Focus the first control: the scene's title, or the first section of
    /// an entity.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.subject {
            Subject::Scene(_) => self.title.update(cx, |input, cx| input.focus(window, cx)),
            Subject::Section(_) | Subject::Entity(_) | Subject::Record(_) | Subject::Finding(_) => {
                if let Some(first) = self.stops.first() {
                    first.focus(window, cx);
                }
            }
            Subject::None => self.focus.focus(window, cx),
        }
    }

    #[cfg(test)]
    pub fn subject(&self) -> &Subject {
        &self.subject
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
    fn load_scene(&mut self, meta: &SceneMeta, reset: bool, window: &mut Window, cx: &mut Context<Self>) {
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

        let (focused, text) = textarea_state(&self.synopsis, window, cx);
        if !keeps(focused, text.trim() == meta.synopsis) {
            self.synopsis.update(cx, |input, cx| input.set_value(meta.synopsis.clone(), window, cx));
        }

        let (focused, text) = input_state(&self.goal, window, cx);
        if !keeps(focused, parse_goal(&text) == Ok(meta.goal_words)) {
            let text = meta.goal_words.map(|g| g.to_string()).unwrap_or_default();
            self.goal.update(cx, |input, cx| input.set_value(text, window, cx));
            self.goal_error = None;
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
