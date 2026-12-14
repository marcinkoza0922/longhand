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

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use longhand_core::manifest::Goals;
use longhand_core::stats::{self, DayTotal, PACE_DAYS, Session};
use longhand_core::{Project, Slug};

use crate::sheet::{form_row, tab_moves_focus};
use crate::story::StoryEvent;
use crate::workspace::format_count;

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
    pub chapters: Vec<ChapterRow>,
    /// The last sessions, newest first: the running one (if it has words)
    /// first, marked `true`.
    pub sessions: Vec<(Session, bool)>,
    /// Scene titles, for the sessions' scenes.
    pub scene_titles: HashMap<String, String>,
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
    pub fn build(project: &Project, running: Option<&Session>, now: Timestamp, tz: TimeZone) -> Self {
        let (mut sessions, problems) = match stats::read(project.root()) {
            Ok((sessions, problems)) => (sessions, problems.into_iter().map(|p| p.message).collect()),
            Err(e) => (Vec::new(), vec![e.to_string()]),
        };
        let running = running.filter(|s| !s.is_empty()).cloned();
        if let Some(running) = &running {
            sessions.push(running.clone());
        }
        let progress = stats::progress(&sessions, &project.manifest.goals, project.manuscript_word_count(), now, &tz);
        let chapters = project
            .structure
            .chapters
            .iter()
            .map(|chapter| {
                let goals: Vec<u64> = (chapter.scenes.iter())
                    .filter_map(|id| project.scene(id)?.meta().goal_words.map(u64::from))
                    .collect();
                ChapterRow {
                    id: chapter.id.clone(),
                    title: chapter.title.clone(),
                    words: project.chapter_word_count(&chapter.id),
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
        let scene_titles = project.scenes().map(|(id, s)| (id.to_string(), s.meta().title.clone())).collect();
        Self { progress, chapters, sessions: recent, scene_titles, problems, tz }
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

    fn label(self) -> &'static str {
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
            _ => "None",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Words => "Words in the finished manuscript.",
            Self::Deadline => "The day it should be done, for the words a day needed.",
            Self::Daily => "Words a day; the streak counts days that meet it.",
            Self::Session => "The goal a new writing session starts with (Set session goal… changes one).",
        }
    }

    /// The field's text for `goals`.
    fn text(self, goals: &Goals) -> String {
        let count = |n: Option<u64>| n.map(|n| format_count(n as usize)).unwrap_or_default();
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
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<StoryEvent> for ProgressView {}

impl ProgressView {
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
        Self {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            data,
            goals,
            fields,
            fields_stale: false,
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
        self.data = data;
        self.goals = goals;
        self.fields_stale = true;
        cx.notify();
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

// ---- Text -------------------------------------------------------------------------

/// `412`, `-30` → `−30`.
fn signed(n: i64) -> String {
    if n < 0 { format!("−{}", format_count(n.unsigned_abs() as usize)) } else { format_count(n as usize) }
}

fn plural(n: impl Into<i64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{} {}", signed(n), if n == 1 { one } else { many })
}

/// `30 June 2027`.
pub fn long_date(date: Date) -> String {
    date.strftime("%-d %B %Y").to_string()
}

/// `Mon 14 Dec`.
pub fn short_date(date: Date) -> String {
    date.strftime("%a %-d %b").to_string()
}

/// `1 h 13 min`, `25 min`, `under a minute`.
pub fn duration(d: jiff::SignedDuration) -> String {
    let mins = d.as_secs().max(0) / 60;
    match (mins / 60, mins % 60) {
        (0, 0) => "under a minute".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// What the manuscript card says under the bar: words left, the deadline,
/// the projection. One line each.
pub fn summary_lines(p: &stats::Progress) -> Vec<String> {
    let mut lines = Vec::new();
    match (p.target, p.words_left) {
        (Some(target), Some(0)) => lines.push(format!("Target of {} words reached.", format_count(target as usize))),
        (Some(target), Some(left)) => {
            let percent = (p.manuscript as f64 / target as f64 * 100.).floor();
            lines.push(format!("{} words left ({percent}% written).", format_count(left as usize)))
        }
        _ => lines.push("Set a manuscript target below to see the words left and a projected finish.".into()),
    }
    match (&p.deadline, p.days_to_deadline, p.needed_per_day) {
        (Some(Err(e)), _, _) => lines.push(format!("Deadline: {e}.")),
        (Some(Ok(date)), Some(days), _) if days <= 0 => {
            lines.push(format!("The deadline, {}, has passed.", long_date(*date)))
        }
        (Some(Ok(date)), Some(days), Some(needed)) if p.words_left != Some(0) => lines.push(format!(
            "Deadline {}: {} to go, {} words a day needed.",
            long_date(*date),
            plural(days, "day", "days"),
            format_count(needed as usize)
        )),
        (Some(Ok(date)), Some(days), _) => {
            lines.push(format!("Deadline {}: {} to go.", long_date(*date), plural(days, "day", "days")))
        }
        _ => {}
    }
    if p.words_left.is_some_and(|left| left > 0) {
        let pace = p.pace.round() as i64;
        lines.push(match p.projected_finish {
            Some(date) => format!(
                "At {} words a day (the last {PACE_DAYS} days), you'd finish on {}.",
                signed(pace),
                long_date(date)
            ),
            None => format!("No words written in the last {PACE_DAYS} days to project a finish from."),
        });
    }
    lines
}

/// The streak, as the view and `project_info` say it.
pub fn streak_text(streak: stats::Streak, daily: Option<u64>) -> String {
    let what = if daily.is_some() { "meeting the daily goal" } else { "writing" };
    match (streak.days, streak.includes_today) {
        (0, _) => format!("No streak yet: start one by {what} today."),
        (n, true) => format!("{} in a row {what}, today included.", plural(n, "day", "days")),
        (n, false) => format!("{} in a row {what}; today keeps it going.", plural(n, "day", "days")),
    }
}

// ---- Rendering --------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    border: Hsla,
    track: Hsla,
    bar: Hsla,
    met: Hsla,
    danger: Hsla,
    goal: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            track: theme.muted,
            bar: theme.primary.opacity(0.55),
            met: theme.success,
            danger: theme.danger,
            goal: theme.foreground.opacity(0.7),
        }
    }
}

fn section(title: &'static str, c: Colors) -> Div {
    v_flex().gap_2().child(div().text_sm().font_semibold().text_color(c.fg).child(title))
}

/// A horizontal bar, `part` of `whole` filled.
fn meter(part: f64, whole: f64, color: Hsla, c: Colors) -> Div {
    let fraction = if whole > 0. { (part / whole).clamp(0., 1.) as f32 } else { 0. };
    div()
        .h(px(8.))
        .w_full()
        .rounded_full()
        .bg(c.track)
        .child(div().h_full().w(relative(fraction)).rounded_full().bg(color))
}

fn tile(label: &'static str, value: String, note: Option<String>, c: Colors) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(150.))
        .p_3()
        .gap_0p5()
        .rounded_md()
        .border_1()
        .border_color(c.border)
        .child(div().text_xs().text_color(c.muted).child(label))
        .child(div().text_xl().font_semibold().text_color(c.fg).child(value))
        .children(note.map(|n| div().text_xs().text_color(c.muted).child(n)))
}

impl ProgressView {
    fn render_manuscript(&self, c: Colors) -> Div {
        let p = &self.data.progress;
        let headline = match p.target {
            Some(target) => {
                format!("{} of {} words", format_count(p.manuscript as usize), format_count(target as usize))
            }
            None => format!("{} words", format_count(p.manuscript as usize)),
        };
        v_flex()
            .gap_2()
            .child(div().text_2xl().font_semibold().text_color(c.fg).child(headline))
            .when_some(p.target, |this, target| {
                let color = if p.words_left == Some(0) { c.met } else { c.bar.opacity(1.) };
                this.child(meter(p.manuscript as f64, target as f64, color, c))
            })
            .children(summary_lines(p).into_iter().map(|line| div().text_sm().text_color(c.muted).child(line)))
    }

    fn render_tiles(&self, c: Colors) -> Div {
        let p = &self.data.progress;
        let today = match p.daily {
            Some(daily) => (signed(p.today_words), Some(format!("of {} a day", format_count(daily as usize)))),
            None => (signed(p.today_words), Some("words".into())),
        };
        let streak = (
            plural(p.streak.days, "day", "days"),
            Some(if p.daily.is_some() { "meeting the daily goal" } else { "writing" }.to_owned()),
        );
        let pace = (signed(p.pace.round() as i64), Some(format!("words a day, last {PACE_DAYS} days")));
        h_flex()
            .flex_wrap()
            .gap_3()
            .child(tile("Today", today.0, today.1, c))
            .child(tile("Streak", streak.0, streak.1, c))
            .child(tile("Pace", pace.0, pace.1, c))
    }

    fn render_chart(&self, c: Colors) -> Div {
        let p = &self.data.progress;
        let days = stats::last_days(&p.days, p.today, CHART_DAYS);
        let max_day = days.iter().map(|(_, d)| d.net()).max().unwrap_or(0).max(0) as f64;
        let goal = p.daily.map(|g| g as f64);
        let top = nice_max(max_day.max(goal.unwrap_or(0.) * 1.15));
        let daily = p.daily;
        let bars = days.iter().enumerate().map(|(ix, (date, day))| {
            let net = day.net();
            let met = daily.is_some_and(|g| net >= g as i64) || (daily.is_none() && net > 0);
            let height = if top > 0. { (net.max(0) as f64 / top) as f32 } else { 0. };
            let tip = day_tooltip(*date, day, daily);
            let bar = div().w_full().h(relative(height)).min_h(px(if net != 0 { 2. } else { 0. })).rounded_t(px(2.));
            let bar = match net {
                n if n < 0 => bar.bg(c.danger),
                _ if met => bar.bg(c.met.opacity(0.8)),
                _ => bar.bg(c.bar),
            };
            div()
                .id(("progress-day", ix))
                .flex_1()
                .h_full()
                .flex()
                .items_end()
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(bar)
        });
        // The goal: a line across the bars, its number on the axis.
        let goal_at = goal.filter(|_| top > 0.).map(|g| (g, (g / top) as f32));
        let goal_line = goal_at.map(|(_, at)| {
            div().absolute().left_0().right_0().bottom(relative(at)).h(px(0.)).border_t_1().border_color(c.goal)
        });
        let goal_label = goal_at.map(|(g, at)| {
            div()
                .absolute()
                .right_0()
                .bottom(relative(at))
                .mb(px(-7.))
                .text_xs()
                .font_semibold()
                .text_color(c.fg)
                .child(format_count(g as usize))
        });
        let labels = days.iter().enumerate().map(|(ix, (date, _))| {
            // Every week back from today.
            let shown = (days.len() - 1 - ix).is_multiple_of(7);
            div().flex_1().flex().justify_center().whitespace_nowrap().when(shown, |this| {
                this.child(if ix + 1 == days.len() { "Today".to_owned() } else { short_date(*date) })
            })
        });
        let axis = |text: String| div().text_xs().text_color(c.muted).child(text);
        let swatch = |color: Hsla| div().size(px(8.)).rounded_sm().bg(color);
        let legend = h_flex()
            .gap_4()
            .text_xs()
            .text_color(c.muted)
            .child(h_flex().gap_1().child(swatch(c.met.opacity(0.8))).child(match daily {
                Some(_) => "met the daily goal",
                None => "words written",
            }))
            .when(daily.is_some(), |this| {
                this.child(h_flex().gap_1().child(swatch(c.bar)).child("below it")).child(
                    h_flex()
                        .gap_1()
                        .child(div().w(px(12.)).h(px(0.)).border_t_1().border_color(c.goal))
                        .child(format!("daily goal, {} words", format_count(daily.unwrap_or(0) as usize))),
                )
            })
            .child(h_flex().gap_1().child(swatch(c.danger)).child("more removed than added"));
        section("Words a day, last 30 days", c).child(
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .relative()
                        .h(px(CHART_H))
                        .w(px(44.))
                        // Unless the goal's number would sit on it.
                        .when(goal_at.is_none_or(|(_, at)| at < 0.8), |this| {
                            this.child(div().absolute().top_0().right_0().child(axis(format_count(top as usize))))
                        })
                        .child(div().absolute().bottom_0().right_0().child(axis("0".into())))
                        .children(goal_label),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .gap_1()
                        .child(
                            div()
                                .relative()
                                .h(px(CHART_H))
                                .border_b_1()
                                .border_color(c.border)
                                .child(h_flex().size_full().items_end().gap(px(3.)).children(bars))
                                .children(goal_line),
                        )
                        .child(h_flex().gap(px(3.)).text_xs().text_color(c.muted).children(labels))
                        .child(legend.pt_1()),
                ),
        )
    }

    fn render_goals(&self, cx: &mut Context<Self>) -> Div {
        let c = Colors::new(cx);
        let rows: Vec<_> = self
            .fields
            .iter()
            .map(|(field, input)| {
                let note = match self.field_error(*field, cx) {
                    Some(e) => div().text_xs().text_color(c.danger).child(e),
                    None => div().text_xs().text_color(c.muted).child(field.hint()),
                };
                form_row(field.label(), cx).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(div().w(px(200.)).child(Input::new(input).small()))
                        .child(note),
                )
            })
            .collect();
        section("Goals", c).child(
            v_flex()
                .gap_2()
                .child(div().text_xs().text_color(c.muted).child("Saved in longhand.toml under [goals]."))
                .children(rows),
        )
    }

    fn render_chapters(&self, c: Colors) -> Div {
        let rows = self.data.chapters.iter().map(|ch| {
            let goal = match ch.goal {
                Some(g) => format!("of {}", format_count(g as usize)),
                None => "no goal".into(),
            };
            let met = ch.goal.is_some_and(|g| ch.words as u64 >= g);
            h_flex()
                .gap_3()
                .py_1()
                .border_b_1()
                .border_color(c.border)
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().text_color(c.fg).child(ch.title.clone()))
                .child(div().w(px(80.)).text_right().text_color(c.fg).child(format_count(ch.words)))
                .child(div().w(px(90.)).text_color(c.muted).child(goal))
                .child(div().w(px(160.)).when_some(ch.goal, |this, g| {
                    this.child(meter(ch.words as f64, g as f64, if met { c.met } else { c.bar.opacity(1.) }, c))
                }))
        });
        let empty =
            self.data.chapters.is_empty().then(|| div().text_sm().text_color(c.muted).child("No chapters yet."));
        section("Chapters", c)
            .child(div().text_xs().text_color(c.muted).child("A chapter's goal is the sum of its scenes' word goals."))
            .children(rows)
            .children(empty)
    }

    fn render_sessions(&self, c: Colors) -> Div {
        let tz = self.data.tz.clone();
        let titles = &self.data.scene_titles;
        let header = h_flex()
            .gap_3()
            .text_xs()
            .text_color(c.muted)
            .child(div().w(px(150.)).child("Started"))
            .child(div().w(px(100.)).child("Length"))
            .child(div().w(px(110.)).text_right().child("Added / removed"))
            .child(div().w(px(60.)).text_right().child("Net"))
            .child(div().w(px(80.)).child("Goal"))
            .child(div().flex_1().child("Scenes"));
        let rows = self.data.sessions.iter().map(|(s, running)| {
            let start = s.start.to_zoned_datetime(tz.clone());
            let when = format!("{} {}", short_date(start.date()), start.time().strftime("%H:%M"));
            let length = if *running { format!("{} so far", duration(s.duration())) } else { duration(s.duration()) };
            let goal = match (s.goal, s.met_goal()) {
                (Some(g), Some(true)) => format!("✓ {}", format_count(g as usize)),
                (Some(g), _) => format!("✗ {}", format_count(g as usize)),
                (None, _) => "—".into(),
            };
            let mut scenes: Vec<(&String, &i64)> = s.scenes.iter().collect();
            scenes.sort_by_key(|(_, net)| std::cmp::Reverse(net.unsigned_abs()));
            let scenes = scenes
                .iter()
                .map(|(id, _)| titles.get(*id).cloned().unwrap_or_else(|| (*id).clone()))
                .collect::<Vec<_>>()
                .join(", ");
            h_flex()
                .gap_3()
                .py_1()
                .border_b_1()
                .border_color(c.border)
                .text_sm()
                .text_color(c.fg)
                .child(div().w(px(150.)).child(when).when(*running, |this| this.font_semibold()))
                .child(div().w(px(100.)).text_color(c.muted).child(length))
                .child(div().w(px(110.)).text_right().text_color(c.muted).child(format!(
                    "+{} / −{}",
                    format_count(s.added as usize),
                    format_count(s.removed as usize)
                )))
                .child(div().w(px(60.)).text_right().child(signed(s.net())))
                .child(
                    div().w(px(80.)).text_color(if s.met_goal() == Some(true) { c.met } else { c.muted }).child(goal),
                )
                .child(div().flex_1().min_w_0().truncate().text_color(c.muted).child(scenes))
        });
        let empty = self.data.sessions.is_empty().then(|| {
            div().text_sm().text_color(c.muted).child("No sessions yet: a session starts when you change a scene.")
        });
        let problems = (!self.data.problems.is_empty()).then(|| {
            let n = self.data.problems.len();
            let what = if n == 1 { "line" } else { "lines" };
            div()
                .text_xs()
                .text_color(c.danger)
                .child(format!("{n} {what} of {} couldn't be read (see terminal).", stats::SESSIONS_FILE))
        });
        section("Recent sessions", c)
            .children(problems)
            .when(!self.data.sessions.is_empty(), |this| this.child(header))
            .children(rows)
            .children(empty)
    }
}

/// A round number at or above `n` for the top of the chart.
fn nice_max(n: f64) -> f64 {
    if n <= 0. {
        return 0.;
    }
    // At most five steps of 1, 2, 2.5 or 5 times a power of ten.
    let least = n / 5.;
    let magnitude = 10f64.powf(least.log10().floor());
    let step = [1., 2., 2.5, 5., 10.].into_iter().map(|m| m * magnitude).find(|s| *s >= least).unwrap_or(least);
    (n / step).ceil() * step
}

fn day_tooltip(date: Date, day: &DayTotal, daily: Option<u64>) -> SharedString {
    let mut text = format!("{}: {} words", short_date(date), signed(day.net()));
    if day.sessions > 0 {
        let sessions = if day.sessions == 1 { "session".to_owned() } else { format!("{} sessions", day.sessions) };
        text.push_str(&format!(
            " (+{} / −{}, {sessions})",
            format_count(day.added as usize),
            format_count(day.removed as usize)
        ));
    }
    if let Some(goal) = daily {
        text.push_str(if day.net() >= goal as i64 { ", goal met" } else { "" });
    }
    text.into()
}

impl Focusable for ProgressView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ProgressView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.fields_stale {
            self.sync_fields(window, cx);
        }
        let c = Colors::new(cx);
        let column = v_flex()
            .w_full()
            .max_w(px(WIDTH))
            .px_6()
            .pt_4()
            .pb_8()
            .gap_6()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(c.muted).child("PROGRESS"))
                    .child(self.render_manuscript(c)),
            )
            .child(self.render_tiles(c))
            .child(
                div()
                    .text_sm()
                    .text_color(c.muted)
                    .child(streak_text(self.data.progress.streak, self.data.progress.daily)),
            )
            .child(self.render_chart(c))
            .child(self.render_goals(cx))
            .child(self.render_chapters(c))
            .child(self.render_sessions(c));
        tab_moves_focus(
            div()
                .id("progress")
                .key_context(CONTEXT)
                .track_focus(&self.focus)
                .size_full()
                .on_action(cx.listener(Self::on_focus_goals))
                .on_action(cx.listener(Self::on_leave_field))
                .on_action(cx.listener(Self::on_scroll_up))
                .on_action(cx.listener(Self::on_scroll_down))
                .on_action(cx.listener(Self::on_page_up))
                .on_action(cx.listener(Self::on_page_down))
                .on_action(cx.listener(Self::on_top))
                .on_action(cx.listener(Self::on_bottom))
                .child(
                    div()
                        .id("progress-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .child(h_flex().w_full().justify_center().child(column))
                        .vertical_scrollbar(&self.scroll),
                ),
        )
    }
}
