//! Revision progress in the same scrolling column as the word goals.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::select::Select;
use gpui_kit::component::{IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use longhand_core::stats::revision::{ReviewState, Words};

use super::{Colors, ProgressView, meter, section, tile};
use crate::binder::BinderRef;
use crate::progress::revision::{
    Metric, NextSceneReview, Revision, SetRevisionGoal, ToggleFinishProjection, ToggleProgressStreak,
    ToggleRevisionProgress,
};
use crate::progress::text::{format_u64, short_date, signed};
use crate::story::StoryEvent;
use crate::story::toolbar::{ChipColors, chip};
use crate::workspace::format_count;

impl ProgressView {
    pub(super) fn progress_controls(&self, cx: &App) -> Div {
        let settings = &self.data.settings;
        let colors = ChipColors::of(cx);
        let toggle = |id: &'static str, text: &'static str, active: bool, action: Box<dyn Action>| {
            let focus = self.focus.clone();
            let btn = Button::new(id)
                .xsmall()
                .label(text)
                .when(active, |b| b.outline().icon(IconName::Check))
                .when(!active, |b| b.ghost().text_color(colors.muted))
                .on_click(move |_, window, cx| {
                    focus.focus(window, cx);
                    focus.dispatch_action(action.as_ref(), window, cx);
                });
            div().debug_selector(move || id.into()).child(btn)
        };
        let mode = |id: &'static str, text, revision| {
            let selected = settings.revision == revision;
            let focus = self.focus.clone();
            chip(id, text, selected, true, colors).debug_selector(move || id.into())
                .on_click(move |_, window, cx| {
                    if !selected {
                        focus.focus(window, cx);
                        focus.dispatch_action(&ToggleRevisionProgress, window, cx);
                    }
                })
        };
        let tabs = h_flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .child(mode("progress-words", "Words", false))
            .child(mode("progress-revision", "Revision", true));
        h_flex().flex_none().items_center().gap_2()
            .child(tabs)
            .when(!settings.revision, |row| row
                .child(div().h(px(16.)).w(px(1.)).bg(colors.border))
                .child(toggle("progress-streak", "Streak", !settings.hide_streak, Box::new(ToggleProgressStreak)))
                .child(toggle("progress-projection", "Projected finish", !settings.hide_projection, Box::new(ToggleFinishProjection))))
    }

    fn revision_button(&self, id: &'static str, label: String, action: impl Action) -> impl IntoElement {
        let focus = self.focus.clone();
        div().debug_selector(move || id.into()).child(
            Button::new(id).small().outline().label(label)
                .on_click(move |_, window, cx| focus.dispatch_action(&action, window, cx)),
        )
    }

    pub(super) fn render_revision(
        &self, column: Div, revision: &Revision, c: Colors, cx: &Context<Self>,
    ) -> Div {
        let report = &revision.report;
        let today = report.days.get(&self.data.progress.today).cloned().unwrap_or_default();
        let settings = &self.data.settings;
        let metric = settings.metric;
        let count = metric.count(today.counts);
        let goal = match settings.daily {
            Some(n) => format!("{} · {} / {} today", metric.label(), format_count(count), format_count(n)),
            None => format!("{} · {} today", metric.label(), format_count(count)),
        };
        let pass_control = div().debug_selector(|| "progress-pass".into()).min_w(px(170.)).child(
            Select::new(&self.pass_select)
                .small()
                .menu_width(px(240.))
                .placeholder("Start revision pass…")
                .accessibility_label("Revision pass")
                .search_placeholder("Search or type a new pass…"),
        );
        let scope_control = div().debug_selector(|| "progress-scope".into()).min_w(px(150.)).child(
            Select::new(&self.scope_select)
                .small()
                .menu_width(px(220.))
                .accessibility_label("Revision scope")
                .search_placeholder("Search books…"),
        );
        let controls = h_flex().flex_wrap().items_center().gap_2()
            .child(pass_control)
            .when(!self.data.books.is_empty(), |row| row.child(scope_control))
            .child(self.revision_button("progress-goal", "Daily goal…".into(), SetRevisionGoal));
        let note = if revision.pass.is_some() {
            "This pass also marks your edits. Use Revise → Finish Scene Review when you’ve checked a scene."
        } else {
            "Start a pass to review scenes and mark edits. Until then, findings include all passes."
        };
        let ready = revision.pass.is_some() || metric == Metric::Findings;
        let heading = v_flex().gap_2()
            .child(controls)
            .child(div().text_xs().text_color(c.muted).child(note))
            .when(ready, |part| part
                .child(div().mt_2().text_xl().font_semibold().text_color(c.fg).child(goal))
                .when_some(settings.daily, |part, n| {
                    let color = if count >= n { c.met } else { c.bar.opacity(1.) };
                    part.child(meter(f64::lossy_from(count), f64::lossy_from(n), color, c))
                }));
        let total = report.total;
        let detail = |n| Some(format!("{} total", format_count(n)));
        let today_tiles = h_flex().flex_wrap().gap_3()
            .when(revision.pass.is_some(), |row| row.child(tile(
                "Reviewed today", format_count(today.counts.reviewed),
                Some(format!("{} of {} scenes", format_count(total.reviewed), format_count(report.scenes.len()))), c,
            )))
            .child(tile("Resolved today", format_count(today.counts.resolved), detail(total.resolved), c))
            .child(tile("Dismissed today", format_count(today.counts.dismissed), detail(total.dismissed), c));
        let past = report.days.iter().rev().filter(|(date, _)| **date < self.data.progress.today).take(20);
        let unavailable = std::iter::once(&today).chain(past.clone().map(|(_, day)| day))
            .any(|day| day.words.added.is_none() || (revision.pass.is_some() && day.pass_words.added.is_none()));
        let words = section("Words between saves · Today", c)
            .child(word_row("All saves", today.words, c))
            .when(revision.pass.is_some(), |part| part.child(word_row("This pass", today.pass_words, c)))
            .when(unavailable, |part| part.child(div().text_xs().text_color(c.muted)
                .child("— Unavailable where the session history lacks this breakdown.")))
            .when(!self.data.problems.is_empty(), |part| part.child(div().text_xs().text_color(c.danger)
                .child("Some writing sessions couldn’t be read. Word totals may be incomplete.")));
        let mut column = column.child(heading).child(today_tiles).child(words);
        if revision.pass.is_some() {
            column = column.child(self.scene_reviews(revision, c, cx));
        }
        if past.clone().next().is_some() {
            column = column.child(section("Recent days", c).children(past.map(|(date, day)| {
                let counts = day.counts;
                let reviewed = revision.pass.as_ref().map_or_else(String::new, |_| format!(" · {} reviewed", counts.reviewed));
                v_flex().py_1().gap_1().text_sm().border_b_1().border_color(c.border)
                    .child(format!("{}{reviewed} · {} resolved · {} dismissed",
                        short_date(*date), counts.resolved, counts.dismissed))
                    .child(word_row("All saves", day.words, c))
                    .when(revision.pass.is_some(), |row| row.child(word_row("This pass", day.pass_words, c)))
            })));
        }
        column
    }

    fn scene_reviews(&self, revision: &Revision, c: Colors, cx: &Context<Self>) -> Div {
        let rows = &revision.report.scenes;
        let remaining = rows.iter().filter(|s| s.state == ReviewState::Pending).count();
        let changed = rows.iter().filter(|s| s.state == ReviewState::Changed).count();
        let summary = format!("{} remaining · {} changed since review", format_count(remaining), format_count(changed));
        let mut scenes = section("Scene reviews", c).child(
            h_flex().flex_wrap().gap_3().text_sm().child(summary)
                .when(remaining + changed > 0, |row| row.child(
                    self.revision_button("progress-next", "Next scene to review".into(), NextSceneReview),
                )),
        );
        if changed > 0 {
            scenes = scenes.child(div().text_xs().text_color(c.muted)
                .child("Changed scenes keep their credit and appear again for another look."));
        }
        let pending = rows.iter().filter(|r| r.state != ReviewState::Reviewed);
        let done = rows.iter().filter(|r| r.state == ReviewState::Reviewed);
        scenes.children(pending.chain(done).enumerate().map(|(ix, row)| {
            let id = row.scene.clone();
            let name = self.data.scene_titles.get(id.as_str()).cloned().unwrap_or_else(|| id.to_string());
            let state = match row.state {
                ReviewState::Pending => "To review",
                ReviewState::Reviewed => "Reviewed",
                ReviewState::Changed => "Changed",
            };
            let status = row.date.map_or_else(|| state.to_owned(), |d| format!("{state} · {}", short_date(d)));
            h_flex().id(("progress-scene", ix)).gap_3().py_1()
                .cursor_pointer().hover(move |s| s.bg(c.track))
                .border_b_1().border_color(c.border).text_sm()
                .child(div().min_w_0().flex_1().truncate().child(name))
                .child(div().text_xs().text_color(c.muted).child(status))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(StoryEvent::Open(BinderRef::Scene(id.clone())))))
        }))
    }
}

fn word_row(label: &'static str, words: Words, c: Colors) -> Div {
    let number = |n: Option<u64>| n.map_or_else(|| "—".into(), format_u64);
    let cell = |name, value: String| {
        h_flex().gap_2().min_w(px(100.)).flex_1()
            .child(div().text_color(c.muted).child(name))
            .child(div().font_semibold().text_color(c.fg).child(value))
    };
    h_flex().flex_wrap().gap_2().text_sm()
        .child(div().w(px(100.)).child(label))
        .child(cell("Added", number(words.added)))
        .child(cell("Removed", number(words.removed)))
        .child(cell("Net", words.net.map_or_else(|| "—".into(), signed)))
}
