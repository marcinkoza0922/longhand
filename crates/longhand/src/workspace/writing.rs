//! Writing sessions and the Progress view in the workspace
//! (`docs/design/editor/writing-aids.md`, "In the app (milestone 7)").
//!
//! - A session starts with the first change to a scene's prose (not an
//!   entity sheet's) after the project opens or after [`stats::IDLE`]
//!   without one, and ends after [`stats::IDLE`] without one or when the
//!   project closes. Its `end` is its last change.
//! - Each save of a scene adds the change in its word count since its last
//!   save to the running session ([`Session::record`]).
//! - The running session is kept in UI state with every save, so a crash
//!   loses at most the last few words; a session found there when the
//!   project opens is appended to `stats/sessions.jsonl` then.
//! - An ended session with words added or removed is appended; an empty
//!   one (typing undone before the save) is dropped. Appending schedules
//!   the idle commit, so the line is committed like any other change.
//!
//! Time comes from a [`Clock`], which tests replace with one that follows
//! GPUI's test executor.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use gpui_kit::*;
use jiff::{Timestamp, civil::Date};
use longhand_core::Slug;
use jiff::tz::TimeZone;
use longhand_core::num::LossyFrom;
use longhand_core::stats::{self, Session};

use crate::binder::{BinderRef, StoryView};
use super::{Doc, OpenProgress, SetSessionGoal, Workspace, format_count};
use crate::progress::{self, ProgressView};

/// Where the time comes from.
pub(crate) enum Clock {
    System,
    /// For tests: `wall` at the executor's instant `at`, moving with the
    /// executor's clock (`advance_clock`).
    #[cfg(test)]
    Executor {
        wall: Timestamp,
        at: std::time::Instant,
    },
}

impl Clock {
    pub(crate) fn now(&self, cx: &App) -> Timestamp {
        let _ = cx;
        match self {
            Self::System => Timestamp::now(),
            #[cfg(test)]
            Self::Executor { wall, at } => {
                let elapsed = cx.background_executor().now().saturating_duration_since(*at);
                wall.checked_add(elapsed).unwrap_or(*wall)
            }
        }
    }
}

/// The writing session state of a workspace.
pub(super) struct Writing {
    pub(super) progress: progress::revision::Settings,
    pub(super) clock: Clock,
    /// Local days are this zone's.
    pub(super) tz: TimeZone,
    /// The session in progress.
    pub(super) running: Option<Session>,
    /// A goal set with "Set session goal…" while no session was running:
    /// the next session starts with it instead of `[goals] session`.
    pub(super) next_goal: Option<Option<u64>>,
    manual_goal: bool,
    finished: BTreeMap<Date, stats::DayTotal>,
    // Resolve ownership against today's structure, even after a chapter moves.
    by_scene: BTreeMap<Date, BTreeMap<String, i64>>,
    announced: BTreeSet<(Date, Option<Slug>)>,
    /// Ends the session once writing has paused for [`stats::IDLE`].
    idle: Option<Task<()>>,
    /// When the idle check runs after a change: [`stats::IDLE`]. Tests
    /// shorten it, and move the clock instead (stepping GPUI's test clock
    /// through half an hour of timers is slow).
    pub(super) idle_after: Duration,
}

impl Writing {
    pub(super) fn new(progress: progress::revision::Settings) -> Self {
        let idle_after = Duration::try_from(stats::IDLE).unwrap_or_default();
        Self {
            progress, clock: Clock::System, tz: TimeZone::system(), running: None, next_goal: None, idle: None, idle_after,
            manual_goal: false, finished: BTreeMap::new(), by_scene: BTreeMap::new(), announced: BTreeSet::new(),
        }
    }
}

/// The status bar's text for a session of `words` against `goal`.
pub(crate) fn session_label(words: i64, goal: Option<u64>) -> String {
    goal_label("Session", words, goal)
}

fn goal_label(period: &str, words: i64, goal: Option<u64>) -> String {
    let words = if words < 0 {
        format!("−{}", format_count(usize::lossy_from(words.unsigned_abs())))
    } else {
        format_count(usize::lossy_from(words))
    };
    match goal {
        Some(goal) => format!("{period}: {words} / {}", format_count(usize::lossy_from(goal))),
        None => format!("{period}: {words} words"),
    }
}

impl Workspace {
    // ---- Sessions ---------------------------------------------------------

    /// Read once on open and after appending, never during layout.
    pub(super) fn read_session_totals(&mut self) {
        match stats::read(self.project.root()) {
            Ok((sessions, _)) => {
                let writing = &mut self.writing;
                writing.finished = stats::by_day(&sessions, &writing.tz);
                writing.by_scene.clear();
                for session in sessions {
                    let day = stats::local_date(session.start, &writing.tz);
                    let counts = writing.by_scene.entry(day).or_default();
                    for (scene, words) in session.scenes {
                        *counts.entry(scene).or_default() += words;
                    }
                }
            }
            Err(e) => eprintln!("longhand: {e}"),
        }
    }

    pub(super) fn today_words(&self, cx: &App) -> i64 {
        let writing = &self.writing;
        let today = stats::local_date(writing.clock.now(cx), &writing.tz);
        let running = writing.running.as_ref().filter(|s| stats::local_date(s.start, &writing.tz) == today);
        if let Some(book) = self.open_book() {
            let saved = writing.by_scene.get(&today);
            return self.project.structure.scenes_in(book).map(|id| {
                saved.and_then(|day| day.get(id.as_str())).copied().unwrap_or_default()
                    + running.and_then(|s| s.scenes.get(id.as_str())).copied().unwrap_or_default()
            }).sum();
        }
        writing.finished.get(&today).map_or(0, stats::DayTotal::net) + running.map_or(0, Session::net)
    }

    pub(super) fn count_session_words(&mut self, scene: &str, before: usize, after: usize, cx: &mut Context<Self>) {
        if before == after || self.writing.running.is_none() {
            return;
        }
        let previous = self.today_words(cx);
        if self.info.as_ref().is_some_and(|(message, _)| message.as_ref() == "Daily goal met") {
            self.info = None;
        }
        if let Some(session) = &mut self.writing.running {
            session.record_in_pass(scene, before, after, self.revision_pass.as_deref());
        }
        let today = stats::local_date(self.writing.clock.now(cx), &self.writing.tz);
        if !self.writing.progress.revision
            && let Some(goal) = self.active_goals().daily.filter(|g| *g > 0).and_then(|g| i64::try_from(g).ok())
            && previous < goal && self.today_words(cx) >= goal
            && self.writing.announced.insert((today, self.open_book().cloned()))
        {
            self.report_info("Daily goal met".into(), None, cx);
        }
    }

    /// A session left in UI state by a crash: write it down now.
    pub(super) fn recover_session(&mut self, session: Session, cx: &mut Context<Self>) {
        if !session.is_empty()
            && let Err(e) = stats::append(self.project.root(), &session)
        {
            self.report_error(e, cx);
        }
        self.persist_ui_state(cx);
    }

    /// The goal a session starting now would have.
    pub(super) fn next_session_goal(&self) -> Option<u64> {
        self.writing.next_goal.unwrap_or(self.active_goals().session).filter(|g| *g > 0)
    }

    /// The open scene's prose changed: start a session, or go on with the
    /// running one (ending it first if it has been idle too long).
    /// Record prose activity; returns whether a new writing session started.
    pub(super) fn scene_prose_changed(&mut self, cx: &mut Context<Self>) -> bool {
        self.focus_mode_typing(cx);
        let now = self.writing.clock.now(cx);
        if self.writing.running.as_ref().is_some_and(|s| s.is_idle(now)) {
            self.end_session(cx);
        }
        let started = self.writing.running.is_none();
        if started {
            let goal = self.next_session_goal();
            self.writing.next_goal = None;
            self.writing.running = Some(Session::start(now, goal));
        }
        if let Some(session) = &mut self.writing.running {
            session.touch(now);
        }
        let idle_after = self.writing.idle_after;
        self.writing.idle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(idle_after).await;
            this.update(cx, |this, cx| this.end_idle_session(cx)).ok();
        }));
        started
    }

    /// End the session if writing has paused for long enough.
    pub(crate) fn end_idle_session(&mut self, cx: &mut Context<Self>) {
        let now = self.writing.clock.now(cx);
        if self.writing.running.as_ref().is_some_and(|s| s.is_idle(now)) {
            self.end_session(cx);
        }
    }

    /// End the running session: append it, if it has words, and commit it
    /// with the next idle commit.
    pub(super) fn end_session(&mut self, cx: &mut Context<Self>) {
        self.writing.idle = None;
        let Some(session) = self.writing.running.take() else { return };
        self.writing.manual_goal = false;
        if !session.is_empty() {
            match stats::append(self.project.root(), &session) {
                Ok(()) => {
                    self.read_session_totals();
                    self.schedule_commit(cx);
                }
                Err(e) => self.report_error(e, cx),
            }
        }
        self.persist_ui_state(cx);
        self.refresh_progress(cx);
        cx.notify();
    }

    pub(super) fn on_set_session_goal(&mut self, _: &SetSessionGoal, window: &mut Window, cx: &mut Context<Self>) {
        let current = match &self.writing.running {
            Some(session) => session.goal,
            None => self.next_session_goal(),
        };
        let detail = if self.writing.running.is_some() {
            "Words for this session; leave it empty for no goal."
        } else {
            "Words for the next session; leave it empty for no goal."
        };
        let initial = current.map(|g| g.to_string()).unwrap_or_default();
        self.prompt(
            "Set session goal",
            detail,
            initial,
            "Set goal",
            |this, text, _, cx| {
                let goal = progress::parse_words(&text)?;
                this.writing.manual_goal = goal.is_some();
                match &mut this.writing.running {
                    Some(session) => session.goal = goal,
                    None => this.writing.next_goal = Some(goal),
                }
                this.persist_ui_state(cx);
                this.refresh_progress(cx);
                cx.notify();
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn goal_status(&self, cx: &App) -> Option<(String, String, bool)> {
        if self.writing.progress.revision {
            return Some(self.revision_goal_status(cx));
        }
        let session = self.writing.running.as_ref();
        let goal = session.map_or_else(|| self.next_session_goal(), |s| s.goal.filter(|g| *g > 0));
        let words = session.map_or(0, Session::net);
        let label = session_label(words, goal);
        if !self.writing.manual_goal && let Some(daily) = self.active_goals().daily.filter(|g| *g > 0) {
            let today = self.today_words(cx);
            let count = goal_label("Today", today, Some(daily));
            return Some((count, format!("{label}. Click for Progress"), today >= i64::lossy_from(daily)));
        }
        if session.is_none() && goal.is_none() {
            return None;
        }
        let met = goal.is_some_and(|g| words >= i64::lossy_from(g));
        let tooltip = if session.is_some() {
            "Words written this session, against its goal. Click for Progress"
        } else {
            "The next session's goal: a session starts when you change a scene. Click for Progress"
        };
        Some((label, tooltip.to_owned(), met))
    }

    /// Completion fraction (`0.0..=1.0`) for the active daily or session word goal.
    fn goal_progress(&self, cx: &App) -> Option<f32> {
        if self.writing.progress.revision {
            return None;
        }
        let session = self.writing.running.as_ref();
        if !self.writing.manual_goal
            && let Some(daily) = self.active_goals().daily.filter(|g| *g > 0)
        {
            let today = self.today_words(cx).max(0);
            return Some((f32::lossy_from(today) / f32::lossy_from(daily)).clamp(0., 1.));
        }
        let goal = session.map_or_else(|| self.next_session_goal(), |s| s.goal.filter(|g| *g > 0))?;
        let words = session.map_or(0, Session::net).max(0);
        Some((f32::lossy_from(words) / f32::lossy_from(goal)).clamp(0., 1.))
    }

    pub(super) fn render_session_status(&self, cx: &App) -> Option<AnyElement> {
        use gpui_kit::component::button::{Button, ButtonVariants as _};
        use gpui_kit::component::{ActiveTheme as _, Sizable as _};
        use gpui_kit::prelude::FluentBuilder as _;
        let (label, tooltip, met) = self.goal_status(cx)?;
        let tooltip = crate::keys::tooltip(&tooltip, &OpenProgress, cx);
        let button = Button::new("session-words")
            .ghost()
            .xsmall()
            .label(label)
            .tooltip(tooltip)
            .on_click(|_, window, cx| window.dispatch_action(OpenProgress.boxed_clone(), cx));
        let theme = cx.theme();
        let color = if met { theme.success } else { theme.muted_foreground };
        let progress = self.goal_progress(cx).filter(|p| *p > 0.);
        let fill = if met { theme.success.opacity(0.18) } else { theme.primary.opacity(0.15) };
        Some(
            div()
                .relative()
                .overflow_hidden()
                .rounded_sm()
                .text_color(color)
                .when_some(progress, |this, ratio| {
                    this.child(div().absolute().top_0().bottom_0().left_0().w(relative(ratio)).bg(fill))
                })
                .child(button)
                .into_any_element(),
        )
    }

    // ---- Progress ---------------------------------------------------------

    fn progress_data(&self, cx: &App) -> progress::Data {
        let now = self.writing.clock.now(cx);
        progress::Data::build(
            &self.project, self.writing.running.as_ref(), now, self.writing.tz.clone(),
            self.writing.progress.clone(), self.active_pass(),
        )
    }

    /// A Progress view, for the Story document (`story_doc`).
    pub(super) fn new_progress_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<ProgressView> {
        let data = self.progress_data(cx);
        for problem in &data.problems {
            eprintln!("longhand: {}: {problem}", stats::SESSIONS_FILE);
        }
        let goals = self.project.manifest.goals.clone();
        cx.new(|cx| ProgressView::new(data, goals, window, cx))
    }

    /// Show the Progress view what changed, if it's open.
    pub(super) fn refresh_progress(&mut self, cx: &mut Context<Self>) {
        if self.is_beside(&BinderRef::View(StoryView::Progress)) {
            self.beside_dirty = true;
        }
        let Some(Doc::Progress(view)) = self.pane.open.as_ref().map(|open| &open.doc) else { return };
        let view = view.clone();
        let data = self.progress_data(cx);
        let goals = self.project.manifest.goals.clone();
        view.update(cx, |view, cx| view.set_data(data, goals, cx));
    }

    /// Save the goals typed in the Progress view, if it's open: `None` if
    /// the open document is something else. Goals that don't read yet
    /// aren't saved (the view says why).
    pub(super) fn save_progress_doc(&mut self, cx: &mut Context<Self>) -> Option<Result<(), super::SaveError>> {
        let Some(Doc::Progress(view)) = self.pane.open.as_ref().map(|open| &open.doc) else { return None };
        let Some(goals) = view.read(cx).goals(cx) else { return Some(Ok(())) };
        if goals == self.project.manifest.goals {
            return Some(Ok(()));
        }
        let result = self.project.set_goals(goals).map_err(super::SaveError::from);
        if result.is_ok() {
            self.refresh_progress(cx);
        }
        Some(result)
    }

    /// Whether the open document is the Progress view.
    #[cfg(test)]
    pub(crate) fn progress_view(&self) -> Option<Entity<ProgressView>> {
        match &self.pane.open.as_ref()?.doc {
            Doc::Progress(view) => Some(view.clone()),
            _ => None,
        }
    }
}
