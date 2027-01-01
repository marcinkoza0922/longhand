//! Scope, stage and the matching summary for either Progress detail.

use super::{Colors, ProgressView};
use crate::story::StoryEvent;
use crate::story::issues_view::{Group, Scope};
use gpui_kit::*;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::select::Select;
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::levels::Stage;
use longhand_core::review::{Kind, Outcome};
use longhand_core::stats::revision::ReviewState;

impl ProgressView {
    pub(super) fn feedback_link(&self, label: String, kind: Option<Kind>, outcome: Option<Outcome>, checks: bool, cx: &Context<Self>) -> Button {
        let book = self.data.revision.active_book.clone();
        Button::new(SharedString::from(format!("progress-{kind:?}-{outcome:?}"))).small().outline().label(label)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(StoryEvent::ProgressFeedback(book.clone(), kind, outcome, checks))))
    }

    pub(super) fn stage_summary(&self, c: Colors, cx: &Context<Self>) -> Div {
        let data = &self.data;
        let book = &data.revision.active_book;
        let series = !data.books.is_empty();
        let label = if series && book.is_none() { "Project stage" } else { "Stage" };
        let controls = h_flex().flex_wrap().gap_2().items_center()
            .when(series, |row| row.child(div().w_48().debug_selector(|| "progress-scope".into())
                .child(Select::new(&self.scope_select).small().accessibility_label("Progress scope").menu_width(px(240.)))))
            .child(label)
            .child(div().w_40().debug_selector(|| "progress-stage".into())
                .child(Select::new(&self.stage_select).small().accessibility_label(label)))
            .when(data.explicit, |row| row.child(div().debug_selector(|| "progress-reset-stage".into()).child(Button::new("reset-stage").ghost().small().label("Reset")
                .on_click(cx.listener(|this, _, _, cx| cx.emit(StoryEvent::SetStage(this.data.revision.active_book.clone(), None)))))))
            .when(data.can_snapshot, |row| row.child(Button::new("progress-snapshot").outline().small().label("Save snapshot…")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(StoryEvent::ProgressSnapshot)))));
        let mut summary = h_flex().flex_wrap().gap_2().items_center().text_sm();
        let report = &data.revision.report;
        let scope = book.clone().map_or(Scope::Project, Scope::Section);
        let rows = self.feedback.rows.iter().filter(|row| scope == Scope::Project || row.scopes.contains(&scope));
        let count = |kind: Option<Kind>, outcome: Outcome| rows.clone().filter(|r| {
            r.group == Group::Feedback && kind.is_none_or(|k| r.summary.kind == k) && r.summary.outcome == outcome
        }).count();
        let link = |label, kind, outcome, checks| self.feedback_link(label, kind, outcome, checks, cx);
        let words = data.document_words;
        match data.stage {
            Stage::Plan => {
                let (synopses, planning) = data.planning;
                summary = summary.child(format!("{synopses} of {} scenes with synopses · {planning} at Idea or Outline", report.scenes.len()));
            }
            Stage::Draft => {
                if data.settings.revision {
                    let goal = data.progress.target.map_or_else(String::new, |n| format!(" / {n}"));
                    let today = report.days.get(&data.progress.today).and_then(|day| day.words.net).unwrap_or_default();
                    summary = summary.child(format!("{words}{goal} words · {today} today"));
                }
            }
            Stage::Revision => {
                let reviewed = report.scenes.iter().filter(|s| s.state == ReviewState::Reviewed).count();
                let changed = report.scenes.iter().filter(|s| s.state == ReviewState::Changed).count();
                if !data.settings.revision {
                    summary = summary.child(format!("{reviewed} reviewed · {changed} changed since review"));
                }
                for (outcome, label) in [(Outcome::Open, "open issues"), (Outcome::Resolved, "resolved issues")] {
                    let n = count(Some(Kind::Issue), outcome);
                    summary = summary.child(link(format!("{n} {label}"), Some(Kind::Issue), Some(outcome), false));
                }
            }
            Stage::Editing => {
                let decided = count(Some(Kind::Suggestion), Outcome::Accepted) + count(Some(Kind::Suggestion), Outcome::Rejected);
                let today = rows.clone().filter(|row| {
                    let item = &row.summary;
                    matches!((item.kind, item.outcome),
                        (Kind::Suggestion, Outcome::Accepted | Outcome::Rejected) | (Kind::Comment, Outcome::Resolved)) && item.decided_at.as_deref()
                        .and_then(|s| s.parse().ok())
                        .is_some_and(|at| longhand_core::stats::local_date(at, &data.tz) == data.progress.today)
                }).count();
                if today > 0 {
                    summary = summary.child(format!("{today} decisions today"));
                }
                summary = summary.child(link(format!("{decided} suggestions decided"), Some(Kind::Suggestion), None, false));
                for (outcome, label) in [(Outcome::Open, "open comments"), (Outcome::Resolved, "resolved comments")] {
                    let n = count(Some(Kind::Comment), outcome);
                    summary = summary.child(link(format!("{n} {label}"), Some(Kind::Comment), Some(outcome), false));
                }
            }
            Stage::Proofreading => {
                let n = rows.filter(|r| r.diagnostic.is_some()).count();
                summary = summary.child(link(format!("{n} spelling and grammar results"), None, Some(Outcome::Open), true))
                    .when_some(self.feedback.checking.as_ref(), |row, checking| row.child(checking.label()));
            }
            Stage::Complete => {
                let n = count(None, Outcome::Open);
                summary = summary.when(data.settings.revision || book.is_some(), |row| row.child(format!("{words} words")))
                    .child(link(format!("{n} open items"), None, Some(Outcome::Open), false))
                    .when_some(data.snapshot.as_ref(), |row, name| row.child(format!("Latest project snapshot · {name}")));
            }
        }
        v_flex().gap_2().child(controls)
            .when(book.is_some() && !data.explicit, |row| row.child(div().text_xs().text_color(c.muted).child("Inherited from project defaults")))
            .when(data.stage != Stage::Draft || data.settings.revision, |row| row.child(summary))
    }
}
