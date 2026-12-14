//! The inspector: the right panel, showing context for the open item
//! (`docs/design/ui/README.md#layout`).
//!
//! For a scene: its metadata as a form, a few facts (chapter, words toward
//! the goal), the story-bible entries its prose mentions and the names it
//! can't link, its annotations (`annotations`), and its story: its time and
//! threads in the form, the events it shows and the records based on it
//! (`story`). For an entity: whether it's stale, the scenes that mention it
//! and what refers to it. For an event, fact or thread: a summary, whether
//! it's stale and what refers to it. Every edit in the form is applied at
//! once and reported to the workspace as the scene's whole new metadata.
//!
//! Keyboard: every control, section header and row that leads somewhere is a
//! tab stop (Tab and Shift-Tab come from GPUI Kit's root); Enter or Space
//! activates a row or toggles a section.

use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::{SceneMeta, SceneStatus};

use crate::bible::Cards;
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

mod annotations;
mod story;
pub use annotations::{AnnotationList, AnnotationRequest, AnnotationRow};
pub use story::{Link, RecordInfo, StaleScene, TimeShown};

pub const CONTEXT: &str = "Inspector";

/// What the inspector shows. Built by the workspace from the project.
#[derive(Clone)]
pub enum Subject {
    None,
    Scene(SceneInfo),
    Entity(EntityInfo),
    /// An event, fact or thread.
    Record(RecordInfo),
}

#[derive(Clone)]
pub struct SceneInfo {
    pub meta: SceneMeta,
    /// The chapter's title; `None` for an unplaced scene.
    pub chapter: Option<String>,
    pub words: usize,
    /// Entities mentioned in the scene's prose (as saved), most mentioned first.
    pub mentions: Vec<(Slug, usize)>,
    /// Names in the prose that more than one entity uses: the name, the
    /// entities, and how often it occurs.
    pub ambiguous: Vec<(String, Vec<Slug>, usize)>,
    /// Its story time, resolved.
    pub time: TimeShown,
    /// Every thread in the project, `(id, title)`, for the threads field.
    pub threads: Vec<(Slug, String)>,
    /// Threads it's in through the events it shows, besides its own.
    pub event_threads: Vec<Slug>,
    /// The events it shows (`depicted_in`), in story order: id, title.
    pub depicted: Vec<(Slug, String)>,
    /// Records derived from it (`source_hashes`): target, title, kind
    /// ("Event", "Character"), and whether it's stale.
    pub based_on: Vec<(BinderRef, String, String, bool)>,
    /// Every scene id, to read a relative time's bare id as a scene's.
    pub scenes: Rc<HashSet<Slug>>,
}

#[derive(Clone)]
pub struct EntityInfo {
    pub id: Slug,
    /// Scenes that mention the entity, in reading order: id, title, count.
    pub mentioned_in: Vec<(Slug, String, usize)>,
    /// What refers to the entity: where to go, a label such as "POV of
    /// Dockside" or "owner of The Brass Key", and how, for story records
    /// ("event · participants").
    pub referenced_by: Vec<(BinderRef, String, String)>,
    /// The scenes that changed since it was written, if it's stale.
    pub stale: Vec<StaleScene>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InspectorEvent {
    /// The writer edited the scene's metadata in the inspector.
    SceneMetaChanged(SceneMeta),
    /// The writer picked something to open.
    Open(BinderRef),
    /// The writer acted on an annotation of the open scene.
    Annotation(AnnotationRequest),
    /// The writer checked a stale record (an entity, event, fact or
    /// thread) against its changed scenes.
    MarkUpToDate(BinderRef),
}

const STATUSES: [SceneStatus; 5] =
    [SceneStatus::Idea, SceneStatus::Outline, SceneStatus::Draft, SceneStatus::Revised, SceneStatus::Final];

/// A row in the status select.
#[derive(Clone)]
struct StatusItem(SceneStatus);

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
    Facts,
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
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Scene => "Scene",
            Self::Facts => "Facts",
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
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::Facts => "facts",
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
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        let all = [
            Self::Scene,
            Self::Facts,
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
    subject: Subject,
    cards: Cards,
    focus: FocusHandle,
    title: Entity<InputState>,
    status: Entity<SelectState<Vec<StatusItem>>>,
    pov_focus: FocusHandle,
    synopsis: Entity<TextareaState>,
    goal: Entity<InputState>,
    /// The scene's story time as text (`crate::story::time_text`).
    time: Entity<InputState>,
    /// Why the time field's text isn't applied.
    time_error: Option<SharedString>,
    /// The title field is empty, so the last title is kept.
    title_empty: bool,
    /// Why the goal field's text isn't applied.
    goal_error: Option<SharedString>,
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
    pub fn new(cards: Cards, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
        let status = cx.new(|cx| SelectState::new(STATUSES.map(StatusItem).to_vec(), None, window, cx));
        let synopsis = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 10).placeholder("What happens"));
        let goal = cx.new(|cx| InputState::new(window, cx).placeholder("None"));
        let time = cx.new(|cx| InputState::new(window, cx).placeholder("Undated, or 1182-01-14T18:00, after …"));
        let subscriptions = vec![
            cx.subscribe_in(&title, window, Self::on_title_event),
            cx.subscribe_in(&status, window, Self::on_status_event),
            cx.subscribe_in(&synopsis, window, Self::on_synopsis_event),
            cx.subscribe_in(&goal, window, Self::on_goal_event),
            cx.subscribe_in(&time, window, Self::on_time_event),
        ];
        Self {
            subject: Subject::None,
            cards,
            focus: cx.focus_handle(),
            title,
            status,
            pov_focus: cx.focus_handle(),
            synopsis,
            goal,
            time,
            time_error: None,
            title_empty: false,
            goal_error: None,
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
        if let Subject::Scene(info) = &subject {
            let same = matches!(&self.subject, Subject::Scene(old) if old.meta.id == info.meta.id);
            self.load_scene(&info.meta, !same, window, cx);
            self.load_time(info, !same, window, cx);
        }
        self.subject = subject;
        self.cards = cards;
        cx.notify();
    }

    /// Focus the first control: the scene's title, or the first section of
    /// an entity.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.subject {
            Subject::Scene(_) => self.title.update(cx, |input, cx| input.focus(window, cx)),
            Subject::Entity(_) | Subject::Record(_) => self.stops[0].focus(window, cx),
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
            _ => None,
        }
    }

    // ---- Loading -------------------------------------------------------

    /// Put `meta` in the form. With `reset` (another scene) every field
    /// takes the new value; otherwise a field keeps its text while it has
    /// focus, or when the text already means the same.
    fn load_scene(&mut self, meta: &SceneMeta, reset: bool, window: &mut Window, cx: &mut Context<Self>) {
        let keeps = |focused: bool, same: bool| !reset && (focused || same);

        let (focused, text) = input_state(&self.title, window, cx);
        if !keeps(focused, text.trim() == meta.title) {
            self.title.update(cx, |input, cx| input.set_value(meta.title.clone(), window, cx));
            self.title_empty = false;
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

    // ---- Editing -------------------------------------------------------

    /// Change the scene's metadata and report it, if it changed.
    fn apply(&mut self, edit: impl FnOnce(&mut SceneMeta), cx: &mut Context<Self>) {
        let Subject::Scene(info) = &mut self.subject else { return };
        let mut meta = info.meta.clone();
        edit(&mut meta);
        if meta != info.meta {
            info.meta = meta.clone();
            cx.emit(InspectorEvent::SceneMetaChanged(meta));
        }
        cx.notify();
    }

    fn on_title_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {}
            // Leaving the field empty puts the kept title back.
            InputEvent::Blur if self.title_empty => {
                if let Some(title) = self.scene_meta().map(|m| m.title.clone()) {
                    self.title.update(cx, |input, cx| input.set_value(title, window, cx));
                }
                self.title_empty = false;
                cx.notify();
                return;
            }
            _ => return,
        }
        let title = self.title.read(cx).value().trim().to_owned();
        self.title_empty = title.is_empty();
        if self.title_empty {
            cx.notify();
            return;
        }
        self.apply(|meta| meta.title = title, cx);
    }

    fn on_status_event(
        &mut self,
        _: &Entity<SelectState<Vec<StatusItem>>>,
        event: &SelectEvent<Vec<StatusItem>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(status)) = event else { return };
        let status = *status;
        self.apply(|meta| meta.status = status, cx);
    }

    fn on_synopsis_event(&mut self, _: &Entity<TextareaState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let synopsis = self.synopsis.read(cx).value().trim().to_owned();
        self.apply(|meta| meta.synopsis = synopsis, cx);
    }

    fn on_goal_event(&mut self, _: &Entity<InputState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        match parse_goal(&self.goal.read(cx).value()) {
            Ok(goal) => {
                self.goal_error = None;
                self.apply(|meta| meta.goal_words = goal, cx);
            }
            Err(message) => {
                self.goal_error = Some(message.into());
                cx.notify();
            }
        }
    }

    /// Ask for the point-of-view character: characters first, then every
    /// other entry, then "None".
    fn pick_pov(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Scene(info) = &self.subject else { return };
        let current = info.meta.pov.clone();
        let mut cards: Vec<_> = self.cards.values().collect();
        cards.sort_by_cached_key(|c| (c.type_id.as_str() != "character", c.name.to_lowercase()));
        let mut targets: Vec<Option<Slug>> = cards.iter().map(|c| Some(c.id.clone())).collect();
        let mut items: Vec<PickerItem> = cards
            .iter()
            .map(|c| {
                let detail = if current.as_ref() == Some(&c.id) {
                    format!("{} · current", c.type_name)
                } else {
                    c.type_name.clone()
                };
                PickerItem::new(c.name.clone()).detail(detail)
            })
            .collect();
        targets.push(None);
        items.push(PickerItem::new("None").detail("no point-of-view character"));
        let this = cx.entity().downgrade();
        Picker::open(
            "Point-of-view character…",
            items,
            move |ix, _, cx| {
                let pov = targets[ix].clone();
                this.update(cx, |this, cx| this.apply(|meta| meta.pov = pov, cx)).ok();
            },
            window,
            cx,
        );
    }

    // ---- Rendering -----------------------------------------------------

    /// The next focus handle in drawing order.
    fn next_stop(&mut self, cx: &mut Context<Self>) -> FocusHandle {
        if self.next_stop == self.stops.len() {
            self.stops.push(cx.focus_handle().tab_stop(true));
        }
        self.next_stop += 1;
        self.stops[self.next_stop - 1].clone()
    }

    fn card_name(&self, id: &Slug) -> String {
        self.cards.get(id).map(|c| c.name.clone()).unwrap_or_else(|| format!("{id} (missing)"))
    }

    /// A section: a header that toggles it, then its body unless collapsed.
    fn section(
        &mut self,
        section: Section,
        detail: Option<String>,
        c: Colors,
        cx: &mut Context<Self>,
        body: impl FnOnce(&mut Self, &mut Context<Self>) -> AnyElement,
    ) -> AnyElement {
        let collapsed = self.collapsed.contains(&section);
        let handle = self.next_stop(cx);
        let chevron = if collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
        let header = h_flex()
            .id(("inspector-section", section as usize))
            .debug_selector(|| format!("section-{}", section.key()))
            .tooltip(crate::keys::tip(if collapsed { "Show this section" } else { "Hide this section" }))
            .track_focus(&handle)
            .gap_1()
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_xs()
            .font_semibold()
            .text_color(c.muted)
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(Icon::new(chevron).xsmall())
            .child(div().flex_1().min_w_0().truncate().child(section.title().to_uppercase()))
            .children(detail.map(|d| div().flex_none().font_normal().child(d)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.collapsed.remove(&section) {
                    this.collapsed.insert(section);
                }
                cx.notify();
            }));
        v_flex()
            .gap_1()
            .child(header)
            .when(!collapsed, |this| this.child(body(self, cx)))
            .into_any_element()
    }

    /// A row that opens `target`: clickable, a tab stop, Enter or Space.
    fn link_row(
        &mut self,
        selector: String,
        target: BinderRef,
        label: String,
        trailing: Option<String>,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.next_stop(cx);
        let ix = self.next_stop;
        // A long name wraps rather than being cut off; what is beside it
        // keeps at most half the row.
        h_flex()
            .id(("inspector-row", ix))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .items_start()
            .gap_2()
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_sm()
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(div().flex_1().min_w_0().child(label))
            .children(trailing.map(|t| {
                div().flex_shrink_0().max_w(relative(0.5)).pt(px(2.)).text_xs().text_color(c.muted).child(t)
            }))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(InspectorEvent::Open(target.clone()))))
            .into_any_element()
    }

    /// An inline link to an entity, inside running text.
    fn inline_link(&mut self, selector: String, id: Slug, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let name = self.card_name(&id);
        self.inline_link_to(selector, BinderRef::Entity(id), name, c, cx)
    }

    /// An inline link to anything, inside running text.
    fn inline_link_to(
        &mut self,
        selector: String,
        target: BinderRef,
        name: String,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.next_stop(cx);
        let ix = self.next_stop;
        div()
            .id(("inspector-row", ix))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .px_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_color(c.link)
            .underline()
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(name)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(InspectorEvent::Open(target.clone()))))
            .into_any_element()
    }

    fn render_scene(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_3();
        body = body.child(self.section(Section::Scene, None, c, cx, |this, cx| this.render_form(info, c, cx)));
        body = body.child(self.section(Section::Facts, None, c, cx, |_, _| render_facts(info, c)));
        let detail = (!info.mentions.is_empty()).then(|| info.mentions.len().to_string());
        body = body.child(self.section(Section::Mentions, detail, c, cx, |this, cx| this.render_mentions(info, c, cx)));
        if !info.ambiguous.is_empty() {
            let detail = Some(info.ambiguous.len().to_string());
            body = body.child(self.section(Section::Ambiguous, detail, c, cx, |this, cx| {
                this.render_ambiguous(info, c, cx)
            }));
        }
        body = body.children(self.render_scene_story(info, c, cx));
        body = body.children(self.render_annotations(c, cx));
        body.into_any_element()
    }

    fn render_form(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let meta = &info.meta;
        let title_note = self.title_empty.then(|| ("A scene needs a title; the last one is kept.".into(), c.danger));
        let goal_note = self.goal_error.clone().map(|e| (e, c.danger));

        let pov_label = meta.pov.as_ref().map(|id| self.card_name(id)).unwrap_or_else(|| "None".into());
        let pov = h_flex()
            .gap_1()
            .child(
                div().flex_1().min_w_0().child(
                    Button::new("inspector-pov")
                        .track_focus(&self.pov_focus)
                        .small()
                        .outline()
                        .w_full()
                        .dropdown_caret(true)
                        .label(pov_label)
                        .tooltip("Choose the point-of-view character")
                        .on_click(cx.listener(|this, _, window, cx| this.pick_pov(window, cx))),
                ),
            )
            .when_some(meta.pov.clone(), |row, id| {
                row.child(
                    Button::new("inspector-open-pov")
                        .small()
                        .ghost()
                        .icon(IconName::ArrowRight)
                        .tooltip("Open the point-of-view character")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(InspectorEvent::Open(BinderRef::Entity(id.clone())))
                        })),
                )
            });

        let time = self.render_time_field(info, c);
        let threads = self.render_threads_field(info, c, cx);

        v_flex()
            .gap_2()
            .px_1()
            .child(field("Title", Input::new(&self.title).small().aria_label("Title"), title_note, c))
            .child(field("Status", Select::new(&self.status).small().accessibility_label("Status"), None, c))
            .child(field("POV", pov, None, c))
            .child(field("Synopsis", Textarea::new(&self.synopsis).small().aria_label("Synopsis"), None, c))
            .child(field(
                "Goal",
                Input::new(&self.goal)
                    .small()
                    .aria_label("Word goal")
                    .suffix(div().text_xs().text_color(c.muted).child("words")),
                goal_note,
                c,
            ))
            .child(time)
            .child(threads)
            .into_any_element()
    }

    fn render_mentions(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if info.mentions.is_empty() {
            return empty_note("No story-bible entries are mentioned in this scene.", c);
        }
        // Grouped by type, types by name; within a type, most mentioned first.
        let mut groups: BTreeMap<String, Vec<(Slug, usize)>> = BTreeMap::new();
        for (id, count) in &info.mentions {
            let ty = self.cards.get(id).map(|c| c.type_name.clone()).unwrap_or_else(|| "Missing entries".into());
            groups.entry(ty).or_default().push((id.clone(), *count));
        }
        let mut body = v_flex().gap_2();
        for (ty, entities) in groups {
            let mut group = v_flex().child(div().px_1().text_xs().text_color(c.muted).child(ty));
            for (id, count) in entities {
                let name = self.card_name(&id);
                let row = self.link_row(format!("mention-{id}"), BinderRef::Entity(id), name, Some(times(count)), c, cx);
                group = group.child(row);
            }
            body = body.child(group);
        }
        body.into_any_element()
    }

    fn render_ambiguous(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_1p5().child(
            div()
                .px_1()
                .text_xs()
                .text_color(c.muted)
                .child("Names that more than one entry uses aren't linked automatically, and don't count above."),
        );
        for (name, candidates, count) in &info.ambiguous {
            let mut line = h_flex()
                .px_1()
                .flex_wrap()
                .gap_x_1()
                .text_sm()
                .child(div().font_semibold().child(format!("“{name}”")))
                .child(div().text_color(c.muted).child(format!("{} — could be", times(*count))));
            let last = candidates.len().saturating_sub(1);
            for (i, id) in candidates.iter().enumerate() {
                if i > 0 {
                    line = line.child(div().text_color(c.muted).child(if i == last { "or" } else { "," }));
                }
                line = line.child(self.inline_link(format!("ambiguous-{name}-{id}"), id.clone(), c, cx));
            }
            body = body.child(line);
        }
        body.into_any_element()
    }

    fn render_entity(&mut self, info: &EntityInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (name, type_name) = match self.cards.get(&info.id) {
            Some(card) => (card.name.clone(), card.type_name.clone()),
            None => (info.id.to_string(), "Missing entry".into()),
        };
        let header = v_flex()
            .px_1()
            .child(div().text_base().font_semibold().child(name))
            .child(div().text_xs().text_color(c.muted).child(type_name));
        let stale = self.render_stale(&BinderRef::Entity(info.id.clone()), &info.stale, c, cx);

        let detail = (!info.mentioned_in.is_empty()).then(|| info.mentioned_in.len().to_string());
        let mentioned = self.section(Section::MentionedIn, detail, c, cx, |this, cx| {
            if info.mentioned_in.is_empty() {
                return empty_note("No scene mentions this entry yet.", c);
            }
            let rows: Vec<_> = info
                .mentioned_in
                .iter()
                .map(|(id, title, count)| {
                    let target = BinderRef::Scene(id.clone());
                    this.link_row(format!("scene-{id}"), target, title.clone(), Some(times(*count)), c, cx)
                })
                .collect();
            v_flex().children(rows).into_any_element()
        });

        let referenced = self.render_referenced_by(&info.referenced_by, "Nothing refers to this entry yet.", c, cx);

        v_flex().gap_3().child(header).children(stale).child(mentioned).child(referenced).into_any_element()
    }
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.next_stop = 0;
        let c = Colors::new(cx);
        let subject = self.subject.clone();
        let body = match &subject {
            Subject::None => div()
                .px_1()
                .pt_2()
                .text_sm()
                .text_color(c.muted)
                .child("Open a scene or a story-bible entry to see its details here.")
                .into_any_element(),
            Subject::Scene(info) => self.render_scene(info, c, cx),
            Subject::Entity(info) => self.render_entity(info, c, cx),
            Subject::Record(info) => self.render_record(info, c, cx),
        };
        let theme = cx.theme();
        v_flex()
            .id("inspector")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .child(
                h_flex()
                    .flex_none()
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("INSPECTOR"),
            )
            .child(
                div().flex_1().min_h_0().child(
                    v_flex().size_full().px_2().pb_3().text_color(c.fg).child(body).overflow_y_scrollbar(),
                ),
            )
    }
}

/// A labelled form field, with a note under it (an error, say).
fn field(label: &'static str, control: impl IntoElement, note: Option<(SharedString, Hsla)>, c: Colors) -> Div {
    v_flex()
        .gap_0p5()
        .child(div().text_xs().text_color(c.muted).child(label))
        .child(control)
        .children(note.map(|(text, color)| {
            h_flex()
                .gap_1()
                .text_xs()
                .text_color(color)
                .child(Icon::new(IconName::CircleAlert).xsmall())
                .child(div().flex_1().min_w_0().child(text))
        }))
}

fn render_facts(info: &SceneInfo, c: Colors) -> AnyElement {
    let fact = |label: &'static str, value: AnyElement| {
        h_flex()
            .items_start()
            .gap_2()
            .text_sm()
            .child(div().flex_none().w(px(64.)).text_color(c.muted).child(label))
            .child(div().flex_1().min_w_0().child(value))
    };
    let chapter = match &info.chapter {
        Some(title) => div().child(title.clone()),
        None => div().text_color(c.muted).child("Unplaced"),
    };
    let words = match info.meta.goal_words {
        None => div().child(format!("{} words", thousands(info.words))).into_any_element(),
        Some(goal) => {
            let goal = goal as usize;
            let fraction = if goal == 0 { 1.0 } else { (info.words as f32 / goal as f32).min(1.0) };
            let text = if info.words >= goal {
                format!("{} of {} — goal reached", thousands(info.words), thousands(goal))
            } else {
                format!("{} of {} ({}%)", thousands(info.words), thousands(goal), (fraction * 100.).floor() as u32)
            };
            let fill = if info.words >= goal { c.success } else { c.bar };
            v_flex()
                .gap_1()
                .child(text)
                .child(
                    div()
                        .w_full()
                        .h(px(3.))
                        .rounded_full()
                        .bg(c.bar_track)
                        .child(div().h_full().rounded_full().w(relative(fraction)).bg(fill)),
                )
                .into_any_element()
        }
    };
    v_flex()
        .gap_1()
        .px_1()
        .child(fact("Chapter", chapter.into_any_element()))
        .child(fact("Words", words))
        .into_any_element()
}

fn empty_note(text: &'static str, c: Colors) -> AnyElement {
    div().px_1().text_sm().text_color(c.muted).child(text).into_any_element()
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

/// A word goal as typed: empty for none, else a positive whole number
/// (thousands separators allowed).
fn parse_goal(text: &str) -> Result<Option<u32>, &'static str> {
    let digits: String = text.chars().filter(|c| !matches!(c, ',' | '_' | ' ' | '\u{a0}' | '\u{202f}')).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    match digits.parse::<u32>() {
        Ok(0) | Err(_) => Err("Enter a whole number of words, or leave it empty for no goal."),
        Ok(n) => Ok(Some(n)),
    }
}

/// `1234567` → `1,234,567`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn times(count: usize) -> String {
    format!("×{count}")
}

#[cfg(test)]
mod tests;
