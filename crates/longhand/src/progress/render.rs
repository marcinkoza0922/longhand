//! Drawing Progress: the header, then the manuscript meter, the tiles,
//! the goals form, the chapters and the sessions, in one scrolling column (`Render`).

use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::levels::plural as plural_level;
use longhand_core::num::{LossyFrom as _, LossyInto as _};
use longhand_core::stats::{self, PACE_DAYS};

use super::text::{duration, format_u64, plural, short_date, signed, streak_text, summary_lines};
use super::{CONTEXT, ProgressView, WIDTH};
use crate::empty_state::{Empty, Room};
use crate::sheet::{form_row, tab_moves_focus};
use crate::story::toolbar::header;
use crate::workspace::format_count;

mod revision;

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub(super) fg: Hsla,
    pub(super) muted: Hsla,
    pub(super) border: Hsla,
    pub(super) track: Hsla,
    pub(super) bar: Hsla,
    pub(super) met: Hsla,
    pub(super) danger: Hsla,
    pub(super) goal: Hsla,
}

impl Colors {
    pub(super) fn new(cx: &App) -> Self {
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

pub(super) fn section(title: &str, c: Colors) -> Div {
    v_flex().gap_2().child(div().text_sm().font_semibold().text_color(c.fg).child(title.to_owned()))
}

/// A horizontal bar, `part` of `whole` filled.
fn meter(part: f64, whole: f64, color: Hsla, c: Colors) -> Div {
    let fraction = if whole > 0. { f32::lossy_from((part / whole).clamp(0., 1.)) } else { 0. };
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
                format!("{} of {} words", format_u64(p.manuscript), format_u64(target))
            }
            None => format!("{} words", format_u64(p.manuscript)),
        };
        v_flex()
            .gap_2()
            .when(!self.data.books.is_empty(), |this| this.child("Project"))
            .child(div().text_2xl().font_semibold().text_color(c.fg).child(headline))
            .when_some(p.target, |this, target| {
                let color = if p.words_left == Some(0) { c.met } else { c.bar.opacity(1.) };
                this.child(meter(f64::lossy_from(p.manuscript), f64::lossy_from(target), color, c))
            })
            .children(summary_lines(p, !self.data.settings.hide_projection).into_iter()
                .map(|line| div().text_sm().text_color(c.muted).child(line)))
            .children(self.data.books.iter().map(|(title, words, goals)| {
                let target = goals.words.map_or_else(String::new, |n| format!(" of {}", format_u64(n)));
                let deadline = goals.deadline.as_ref().map_or_else(String::new, |date| format!(" · due {date}"));
                div().text_sm().child(format!("{title} · {}{target} words{deadline}", format_count(*words)))
            }))
    }

    fn render_tiles(&self, c: Colors) -> Div {
        let p = &self.data.progress;
        let today = match p.daily {
            Some(daily) => (signed(p.today_words), Some(format!("of {} a day", format_u64(daily)))),
            None => (signed(p.today_words), Some("words".into())),
        };
        let streak = (
            plural(p.streak.days, "day", "days"),
            Some(if p.daily.is_some() { "meeting the daily goal" } else { "writing" }.to_owned()),
        );
        let pace = (signed(p.pace.round().lossy_into()), Some(format!("words a day, last {PACE_DAYS} days")));
        h_flex()
            .flex_wrap()
            .gap_3()
            .child(tile("Today", today.0, today.1, c))
            .when(!self.data.settings.hide_streak, |row| row.child(tile("Streak", streak.0, streak.1, c)))
            .child(tile("Pace", pace.0, pace.1, c))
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
                .child(div().text_xs().text_color(c.muted).child("Edit project goals here. Set goals for individual books in Manuscript settings."))
                .children(rows),
        )
    }

    fn render_chapters(&self, c: Colors) -> Div {
        let rows = self.data.chapters.iter().map(|ch| {
            let goal = match ch.goal {
                Some(g) => format!("of {}", format_u64(g)),
                None => "no goal".into(),
            };
            let met = ch.goal.is_some_and(|g| u64::lossy_from(ch.words) >= g);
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
                    this.child(meter(f64::lossy_from(ch.words), f64::lossy_from(g), if met { c.met } else { c.bar.opacity(1.) }, c))
                }))
        });
        let many = plural_level(&self.data.level.lower());
        let empty =
            self.data.chapters.is_empty().then(|| div().text_sm().text_color(c.muted).child(format!("No {many} yet.")));
        section(&plural_level(&self.data.level.name), c)
            .child(div().text_xs().text_color(c.muted).child("The goal of each is the sum of its scenes' word goals."))
            .children(rows)
            .children(empty)
    }

    fn render_sessions(&self, c: Colors, cx: &App) -> Div {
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
                (Some(g), Some(true)) => format!("✓ {}", format_u64(g)),
                (Some(g), _) => format!("✗ {}", format_u64(g)),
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
                    format_u64(s.added),
                    format_u64(s.removed)
                )))
                .child(div().w(px(60.)).text_right().child(signed(s.net())))
                .child(
                    div().w(px(80.)).text_color(if s.met_goal() == Some(true) { c.met } else { c.muted }).child(goal),
                )
                .child(div().flex_1().min_w_0().truncate().text_color(c.muted).child(scenes))
        });
        let empty = self.data.sessions.is_empty().then(|| {
            Empty::Sessions.render(Room::Section, cx)
        });
        let problems = (!self.data.problems.is_empty()).then(|| {
            let n = self.data.problems.len();
            let what = if n == 1 { "line" } else { "lines" };
            div()
                .text_xs()
                .text_color(c.danger)
                .child(format!("{n} {what} of {} couldn't be read (see terminal).", stats::SESSIONS_FILE))
        });
        section("Recent sessions · Word changes between saves", c)
            .children(problems)
            .when(!self.data.sessions.is_empty(), |this| this.child(header))
            .children(rows)
            .children(empty)
    }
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
        if self.revision_stale {
            self.sync_revision_selects(window, cx);
        }
        let c = Colors::new(cx);
        let column = v_flex()
            .w_full()
            .max_w(px(WIDTH))
            .px_6()
            .pt_4()
            .pb_8()
            .gap_6();
        let column = if let Some(revision) = &self.data.revision {
            self.render_revision(column, revision, c, cx)
        } else {
            column.child(self.render_manuscript(c))
                .when_some(self.proofreading.as_ref(), |column,(count,status)| {
                    column.child(div().text_sm().child(format!("Proofreading · {count} spelling and grammar results · {}",status.label())))
                })
                .child(self.render_tiles(c))
                .when(!self.data.settings.hide_streak, |column| column.child(
                    div().text_sm().text_color(c.muted)
                        .child(streak_text(self.data.progress.streak, self.data.progress.daily)),
                ))
                .child(self.render_chart(c))
                .child(self.render_goals(cx))
                .child(self.render_chapters(c))
                .child(self.render_sessions(c, cx))
        };
        let keys = tab_moves_focus(
            div()
                .id("progress")
                .key_context(CONTEXT)
                .track_focus(&self.focus)
                .flex_1()
                .min_h_0()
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
        );
        // The keys are the page's, not the header's: its dropdown is typed in.
        v_flex()
            .size_full()
            .child(header(cx).child(self.progress_controls(cx)))
            .child(keys)
    }
}
