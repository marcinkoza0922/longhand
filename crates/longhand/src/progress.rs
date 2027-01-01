//! The Progress view (`docs/design/editor/writing-aids.md`, "In the app
//! (milestone 7)"): the manuscript against its target, the words a day
//! a deadline needs, the finish projected at the last 14 days' pace,
//! words a day for the last 30 days against the daily goal, the streak,
//! the chapters with their words and goals, the last sessions, and the
//! goals themselves, editable.
//!
//! It opens in the editor area like the story views (`view:progress`).
//! The workspace gives it a [`Data`] snapshot (`new`, `set_data`) and saves
//! the goals it reads back with [`ProgressView::goals`], after a pause
//! ([`StoryEvent::Changed`]), like a record sheet.
//!
//! Keyboard: Up and Down scroll, Page Up and Page Down by a screen, Home
//! and End to the ends; `progress::FocusGoals` goes to the first goal; Tab
//! moves between the goals; Escape leaves a goal for the view, and from the
//! view goes to the binder.

mod chart;
mod render;
pub(crate) mod revision;
#[cfg(test)]
mod tests;
mod text;

use std::collections::HashMap;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::*;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use longhand_core::levels::{Level, Stage};
use longhand_core::manifest::Goals;
use longhand_core::stats::{self, Session};
use longhand_core::{Project, Slug};

use crate::choice_select::{ChoiceDelegate, ChoiceValue};
use crate::story::StoryEvent;

pub const CONTEXT: &str = "Progress";

/// Days in the chart.
pub const CHART_DAYS: i64 = 30;
/// Sessions listed.
pub const RECENT_SESSIONS: usize = 20;

const WIDTH: f32 = 860.;
const CHART_H: f32 = 150.;
/// Scrolled by Up and Down.
const LINE: f32 = 40.;

actions!(
    progress,
    [
        /// Go to the first goal.
        FocusGoals,
        /// Leave the goal for the view, so the view's keys apply.
        LeaveField,
        ScrollUp,
        ScrollDown,
        ScrollPageUp,
        ScrollPageDown,
        ScrollToTop,
        ScrollToBottom,
    ]
);

/// What the view shows, worked out by the workspace at one moment.
#[derive(Debug, Clone)]
pub struct Data {
    pub progress: stats::Progress,
    pub settings: revision::Settings,
    pub revision: revision::Revision,
    pub stage: Stage,
    pub explicit: bool,
    pub planning: (usize, usize),
    pub document_words: usize,
    pub snapshot: Option<String>,
    pub can_snapshot: bool,
    pub books: Vec<(String, usize, Goals)>,
    pub chapters: Vec<ChapterRow>,
    /// What the chapters are called: the novel's lowest level.
    pub level: Level,
    /// The last sessions, newest first: the running one (if it has words)
    /// first, marked `true`.
    pub sessions: Vec<(Session, bool)>,
    /// Scene titles, for the sessions' scenes.
    pub document_titles: HashMap<String, String>,
    /// Lines of `stats/sessions.jsonl` that couldn't be read, or why the
    /// file couldn't be.
    pub problems: Vec<String>,
    pub tz: TimeZone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChapterRow {
    pub id: Slug,
    pub title: String,
    pub words: usize,
    /// The sum of its scenes' `goal_words`, if any has one.
    pub goal: Option<u64>,
}

impl Data {
    /// From the project (its sessions file, goals and word counts) and the
    /// running session, at `now` in `tz`.
    pub fn build(
        project: &Project, running: Option<&Session>, now: Timestamp, tz: TimeZone,
        settings: revision::Settings,
    ) -> Self {
        let (mut sessions, problems) = match stats::read(project.root()) {
            Ok((sessions, problems)) => (sessions, problems.into_iter().map(|p| p.message).collect()),
            Err(e) => (Vec::new(), vec![e.to_string()]),
        };
        let running = running.filter(|s| !s.is_empty()).cloned();
        if let Some(running) = &running {
            sessions.push(running.clone());
        }
        let progress = stats::progress(&sessions, &project.manifest.goals, project.manuscript_word_count(), now, &tz);
        let revision = revision::Revision::build(project, &sessions, &tz, &settings);
        let book = revision.active_book.as_ref();
        let stage = project.effective_stage(book);
        let explicit = book.map_or(project.manifest.manuscript.stage.is_some(), |id| {
            project.book_settings(Some(id)).is_some_and(|settings| settings.stage.is_some())
        });
        let mut planning = (0, 0);
        let document_words = book.map_or_else(|| project.manuscript_word_count(), |id| project.section_word_count(id));
        for row in &revision.report.scenes {
            if let Some(scene) = project.document(&row.scene) {
                let meta = scene.meta();
                planning.0 += usize::from(!meta.synopsis.trim().is_empty());
                planning.1 += usize::from(matches!(meta.status, longhand_core::scene::DocumentStatus::Idea | longhand_core::scene::DocumentStatus::Outline));
            }
        }
        let snapshot = (stage == Stage::Complete).then(|| {
            longhand_core::vcs::snapshot::list(project.root()).ok()?.into_iter().max_by_key(|(item, _)| item.time).map(|(item, _)| item.name)
        }).flatten();
        let books = project.manuscripts().map(|s| {
            (s.title.clone(), project.section_word_count(&s.id), project.book_goals(Some(&s.id)))
        }).collect();
        let chapters = project
            .chapters()
            .map(|chapter| {
                let goals: Vec<u64> = project
                    .structure
                    .included_documents_in(&chapter.id)
                    .filter_map(|id| project.document(id)?.meta().goal_words.map(u64::from))
                    .collect();
                ChapterRow {
                    id: chapter.id.clone(),
                    title: project.manuscript_of(&chapter.id).map_or_else(|| chapter.title.clone(), |s| format!("{} › {}", s.title, chapter.title)),
                    words: project.section_word_count(&chapter.id),
                    goal: (!goals.is_empty()).then(|| goals.iter().sum()),
                }
            })
            .collect();
        // Newest first, by start: the file's order is the order they ended
        // in, and merges can interleave.
        let mut recent: Vec<(Session, bool)> = sessions.into_iter().map(|s| (s, false)).collect();
        if let (Some(last), true) = (recent.last_mut(), running.is_some()) {
            last.1 = true;
        }
        recent.sort_by_key(|(s, running)| std::cmp::Reverse((*running, s.start)));
        recent.truncate(RECENT_SESSIONS);
        let document_titles = project.documents().map(|(id, s)| (id.to_string(), crate::scene_title::label(s))).collect();
        let level = project.levels().chapter_level().clone();
        Self { progress, settings, revision, stage, explicit, planning, document_words, snapshot, can_snapshot: false, books, chapters, level, sessions: recent, document_titles, problems, tz }
    }
}

/// A goal the view edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalField {
    Words,
    Deadline,
    Daily,
    Session,
}

impl GoalField {
    pub const ALL: [GoalField; 4] = [Self::Words, Self::Deadline, Self::Daily, Self::Session];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Words => "Manuscript target",
            Self::Deadline => "Deadline",
            Self::Daily => "Daily goal",
            Self::Session => "Session goal",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Deadline => "YYYY-MM-DD",
            Self::Words | Self::Daily | Self::Session => "None",
        }
    }

    pub(crate) const fn hint(self) -> &'static str {
        match self {
            Self::Words => "Total words you aim to write.",
            Self::Deadline => "Used to calculate how many words you need to write each day.",
            Self::Daily => "Reach this word count to extend your writing streak.",
            Self::Session => "Default word goal for each new writing session.",
        }
    }

    /// The field's text for `goals`.
    fn text(self, goals: &Goals) -> String {
        let count = |n: Option<u64>| n.map(text::format_u64).unwrap_or_default();
        match self {
            Self::Words => count(goals.words),
            Self::Deadline => goals.deadline.clone().unwrap_or_default(),
            Self::Daily => count(goals.daily),
            Self::Session => count(goals.session),
        }
    }

    /// Put the field's text into `goals`, or say what's wrong with it.
    fn apply(self, text: &str, goals: &mut Goals) -> Result<(), String> {
        match self {
            Self::Words => goals.words = parse_words(text)?,
            Self::Daily => goals.daily = parse_words(text)?,
            Self::Session => goals.session = parse_words(text)?,
            Self::Deadline => {
                let text = text.trim();
                if !text.is_empty() {
                    stats::parse_deadline(text)?;
                }
                goals.deadline = (!text.is_empty()).then(|| text.to_owned());
            }
        }
        Ok(())
    }
}

/// A number of words as typed: empty for none, else a positive whole
/// number (thousands separators allowed).
pub fn parse_words(text: &str) -> Result<Option<u64>, String> {
    let digits: String = text.chars().filter(|c| !matches!(c, ',' | '_' | ' ' | '\u{a0}' | '\u{202f}')).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    match digits.parse::<u64>() {
        Ok(0) | Err(_) => Err("Enter a whole number of words, or leave it empty for none.".into()),
        Ok(n) => Ok(Some(n)),
    }
}

pub struct ProgressView {
    focus: FocusHandle,
    scroll: ScrollHandle,
    data: Data,
    /// The goals as saved; keys Longhand doesn't know stay in `extra`.
    goals: Goals,
    fields: Vec<(GoalField, Entity<InputState>)>,
    /// The goals changed: the fields follow on the next render.
    fields_stale: bool,
    stage_select: Entity<SelectState<ChoiceDelegate<Stage>>>,
    scope_select: Entity<SelectState<ChoiceDelegate<Slug>>>,
    scope_delegate: ChoiceDelegate<Slug>,
    revision_stale: bool,
    feedback: std::rc::Rc<crate::story::issues_view::Model>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<StoryEvent> for ProgressView {}

impl ProgressView {
    pub(crate) fn set_feedback(&mut self, model: std::rc::Rc<crate::story::issues_view::Model>, cx: &mut Context<Self>) {
        self.feedback = model;
        cx.notify();
    }

    pub fn new(data: Data, goals: Goals, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut fields = Vec::new();
        let mut subscriptions = Vec::new();
        for field in GoalField::ALL {
            let input = cx.new(|cx| {
                InputState::new(window, cx).placeholder(field.placeholder()).default_value(field.text(&goals))
            });
            subscriptions.push(cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.emit(StoryEvent::Changed);
                    cx.notify();
                }
            }));
            fields.push((field, input));
        }
        let stage_select = cx.new(|cx| {
            let mut state = SelectState::new(revision::stage_choices(), None, window, cx);
            state.set_selected_value(&ChoiceValue::Item(data.stage), window, cx);
            state
        });
        subscriptions.push(cx.subscribe(&stage_select, |this, _, event: &SelectEvent<ChoiceDelegate<Stage>>, cx| {
            if let SelectEvent::Confirm(Some(ChoiceValue::Item(stage))) = event {
                cx.emit(StoryEvent::SetStage(this.data.revision.active_book.clone(), Some(*stage)));
                this.revision_stale = true;
                cx.notify();
            }
        }));
        let (scope_delegate, scope_value) = revision::scope_choices(Some(&data.revision));
        let scope_select = cx.new(|cx| {
            let mut state = SelectState::new(scope_delegate.clone(), None, window, cx).searchable(true);
            state.set_selected_value(&scope_value, window, cx);
            state
        });
        subscriptions.push(cx.subscribe(
            &scope_select,
            |_, _, event: &SelectEvent<ChoiceDelegate<Slug>>, cx| {
                let SelectEvent::Confirm(Some(choice)) = event else { return };
                match choice.clone() {
                    ChoiceValue::None => cx.emit(StoryEvent::SelectRevisionScope(None)),
                    ChoiceValue::Item(book) => cx.emit(StoryEvent::SelectRevisionScope(Some(book))),
                    ChoiceValue::Create(_) => {}
                }
            },
        ));
        Self {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            data,
            goals,
            fields,
            fields_stale: false,
            stage_select,
            scope_select,
            scope_delegate,
            revision_stale: false,
            feedback: Default::default(),
            _subscriptions: subscriptions,
        }
    }

    /// How far the view is scrolled: 0 at the top, negative further down.
    #[cfg(test)]
    pub fn scroll_offset(&self) -> f32 {
        self.scroll.offset().y.as_f32()
    }

    #[cfg(test)]
    pub fn data(&self) -> &Data {
        &self.data
    }

    /// New data, and the goals as saved now. The goal fields follow when
    /// the view is next drawn ([`Self::sync_fields`]).
    pub fn set_data(&mut self, data: Data, goals: Goals, cx: &mut Context<Self>) {
        if self.data.settings.revision != data.settings.revision {
            self.scroll.set_offset(Point::default());
        }
        self.data = data;
        // A local display toggle can happen before the goal autosave.
        self.fields_stale |= self.goals != goals;
        self.revision_stale = true;
        self.goals = goals;
        cx.notify();
    }

    pub(super) fn sync_revision_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.revision_stale = false;
        let stage = ChoiceValue::Item(self.data.stage);
        if self.stage_select.read(cx).selected_value() != Some(&stage) {
            self.stage_select.update(cx, |select, cx| select.set_selected_value(&stage, window, cx));
        }
        let (scope_delegate, scope_value) = revision::scope_choices(Some(&self.data.revision));
        if !self.scope_select.read(cx).is_open() {
            if !self.scope_delegate.same_source(&scope_delegate) {
                self.scope_delegate = scope_delegate.clone();
                self.scope_select.update(cx, |select, cx| select.set_items(scope_delegate, window, cx));
            }
            if self.scope_select.read(cx).selected_value() != Some(&scope_value) {
                self.scope_select.update(cx, |select, cx| select.set_selected_value(&scope_value, window, cx));
            }
        }
    }

    /// Show the saved goals in the fields. A goal being typed keeps its
    /// text, and so does one whose text already means the saved value.
    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields_stale = false;
        for (field, input) in &self.fields {
            let (focused, text) = {
                let input = input.read(cx);
                (input.focus_handle(cx).is_focused(window), input.value().to_string())
            };
            let mut typed = self.goals.clone();
            let same = field.apply(&text, &mut typed).is_ok() && typed == self.goals;
            if !focused && !same {
                let text = field.text(&self.goals);
                input.update(cx, |input, cx| input.set_value(text, window, cx));
            }
        }
    }

    /// The goals as typed, if every field reads.
    pub fn goals(&self, cx: &App) -> Option<Goals> {
        let mut goals = self.goals.clone();
        for (field, input) in &self.fields {
            field.apply(&input.read(cx).value(), &mut goals).ok()?;
        }
        Some(goals)
    }

    fn field_error(&self, field: GoalField, cx: &App) -> Option<String> {
        let (_, input) = self.fields.iter().find(|(f, _)| *f == field)?;
        field.apply(&input.read(cx).value(), &mut self.goals.clone()).err()
    }

    pub(crate) fn field(&self, field: GoalField) -> &Entity<InputState> {
        &self.fields.iter().find(|(f, _)| *f == field).expect("every field").1
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    // ---- Actions --------------------------------------------------------

    fn on_focus_goals(&mut self, _: &FocusGoals, window: &mut Window, cx: &mut Context<Self>) {
        if self.data.settings.revision {
            return window.dispatch_action(revision::SetRevisionGoal.boxed_clone(), cx);
        }
        let input = self.field(GoalField::Words).clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        // The goals are below the fold on a small window.
        cx.notify();
    }

    fn on_leave_field(&mut self, _: &LeaveField, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    fn scroll_by(&mut self, dy: f32, cx: &mut Context<Self>) {
        let max = self.scroll.max_offset().y.as_f32();
        let y = (self.scroll.offset().y.as_f32() - dy).clamp(-max, 0.);
        self.scroll.set_offset(point(px(0.), px(y)));
        cx.notify();
    }

    fn page(&self) -> f32 {
        (self.scroll.bounds().size.height.as_f32() - LINE).max(LINE)
    }

    fn on_scroll_up(&mut self, _: &ScrollUp, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(-LINE, cx);
    }

    fn on_scroll_down(&mut self, _: &ScrollDown, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(LINE, cx);
    }

    fn on_page_up(&mut self, _: &ScrollPageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(-self.page(), cx);
    }

    fn on_page_down(&mut self, _: &ScrollPageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(self.page(), cx);
    }

    fn on_top(&mut self, _: &ScrollToTop, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(f32::NEG_INFINITY, cx);
    }

    fn on_bottom(&mut self, _: &ScrollToBottom, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(f32::INFINITY, cx);
    }
}
