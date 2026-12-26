//! Decisions and supporting evidence for the selected feedback.

use super::*;
use crate::bottom_panel::{Colors, diff_view};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::review::{Availability, Kind};

impl IssuesView {
    pub(super) fn detail(&self, row: &Rc<Row>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let summary = &row.summary;
        let c = Colors::new(cx);
        let key = summary.key.clone();
        let mut body = v_flex()
            .p_4()
            .gap_3()
            .text_sm()
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .gap_2()
                    .child(div().font_semibold().child(row.kind.clone()))
                    .child(model::outcome_label(summary.outcome)),
            )
            .child(div().text_base().font_medium().child(row.title.clone()))
            .child(div().text_xs().text_color(c.muted).child(format!(
                "{} · {}",
                row.author,
                crate::editor::annotations::time_label(&summary.created)
            )))
            .when(summary.uncertain, |body| body.child("Uncertain"))
            .when_some(summary.decided_at.as_ref(), |body, time| {
                body.child(crate::editor::annotations::time_label(time))
            })
            .children(row.evidence.iter().cloned());
        let mut actions = h_flex().flex_wrap().gap_2();
        let writable = !self.model.readonly && summary.availability != Availability::Unreadable;
        if summary.kind == Kind::Suggestion && summary.outcome == Outcome::Open {
            for (accept, label, id) in [
                (true, "Accept", "proposal-accept"),
                (false, "Reject", "proposal-reject"),
            ] {
                let enabled = writable
                    && if accept {
                        summary.can_accept()
                    } else {
                        summary.can_reject()
                    };
                let row = row.clone();
                actions = actions.child(
                    div().debug_selector(move || id.into()).child(
                        Button::new(id)
                            .small()
                            .outline()
                            .label(label)
                            .disabled(!enabled)
                            .tooltip(if enabled {
                                label
                            } else {
                                "Review the source and try again"
                            })
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Decide(row.clone(), accept)))),
                    ),
                );
            }
            let link = key.clone();
            actions = actions.child(
                Button::new("link")
                    .small()
                    .ghost()
                    .label(if summary.issue.is_some() {
                        "Remove link"
                    } else {
                        "Link to issue…"
                    })
                    .disabled(!writable)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Link(link.clone())))),
            );
        }
        if row.group == Group::Feedback && matches!(summary.kind, Kind::Issue | Kind::Comment) {
            let open = summary.outcome == Outcome::Open;
            if open {
                let reply = key.clone();
                actions = actions.child(
                    Button::new("reply")
                        .small()
                        .outline()
                        .label("Reply…")
                        .disabled(!writable)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Reply(reply.clone())))),
                );
            }
            let row = row.clone();
            actions = actions.child(
                Button::new("resolve")
                    .small()
                    .outline()
                    .label(if open { "Resolve" } else { "Reopen" })
                    .disabled(!writable)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Decide(row.clone(), open)))),
            );
            if let ReviewKey::Issue(id) = &key {
                if open {
                    let id = id.clone();
                    actions = actions.child(
                        Button::new("dismiss")
                            .small()
                            .outline()
                            .label("Dismiss…")
                            .disabled(!writable)
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Dismiss(id.clone())))),
                    );
                }
                let id = id.clone();
                actions = actions.child(
                    Button::new("delete")
                        .small()
                        .ghost()
                        .label("Delete issue…")
                        .disabled(!writable)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Delete(id.clone())))),
                );
            }
        }
        if let Some(stale) = &row.stale {
            let id = stale.record.clone();
            actions = actions.child(
                Button::new("current")
                    .small()
                    .outline()
                    .label("Mark up to date")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::MarkCurrent(id.clone())))),
            );
        }
        if let Some(p) = &row.proposal {
            body = body
                .child(
                    div()
                        .font_semibold()
                        .child(format!("{} · {}", p.kind, p.record.clone())),
                )
                .children(p.task.clone());
            if p.planning && summary.outcome == Outcome::Open {
                let row = row.clone();
                actions = actions.child(
                    Button::new("plan-batch")
                        .small()
                        .outline()
                        .label("Select…")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Jump(row.clone(), None, true)))),
                );
            }
            if let Some(diff) = &self.comparison {
                body = body.child(diff_view::render(
                    diff,
                    p.is_type,
                    "The suggested values match the current version.",
                    c,
                    cx.theme().mono_font_family.clone(),
                ));
            }
        }
        if let Some(note) = &row.note
            && summary.kind == Kind::Suggestion
        {
            let proposed = note.replacement.as_deref().unwrap_or_default();
            let before = if summary.excerpt.is_empty() {
                "Inserted".into()
            } else {
                format!("− {}", summary.excerpt)
            };
            let after = if proposed.is_empty() {
                "Removed".into()
            } else {
                format!("+ {proposed}")
            };
            body = body
                .child(div().p_2().bg(c.removed).child(before))
                .child(div().p_2().bg(c.added).child(after));
        }
        if let Some(diagnostic) = &row.diagnostic {
            body = body
                .child(diagnostic.rule.clone())
                .children(diagnostic.fixes.iter().map(|fix| fix.label.clone()));
        }
        if !writable {
            body = body.child(
                div()
                    .text_color(c.warning)
                    .child("Refresh the project to review this item again."),
            );
        }
        if summary.availability == Availability::Changed {
            body = body.child(div().text_color(c.warning).child("Changed since reported"));
        }
        for (ix, loc) in summary.locations.iter().enumerate() {
            let label = row.labels.get(ix).cloned().unwrap_or_default();
            let target = row.clone();
            let side = row.clone();
            let missing = loc.availability == Availability::Missing;
            let status = match loc.availability {
                Availability::Current => None,
                Availability::Changed => Some("Changed since reported"),
                Availability::Unplaced => Some("Unplaced"),
                Availability::Missing => Some("Missing source"),
                Availability::Unreadable => Some("Unreadable"),
            };
            body = body.child(
                v_flex()
                    .border_t_1()
                    .border_color(c.border)
                    .pt_2()
                    .gap_1()
                    .child(div().font_medium().child(label))
                    .children(status)
                    .when(!loc.excerpt.is_empty(), |d| {
                        d.child(div().italic().child(loc.excerpt.clone()))
                    })
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new(("jump", ix))
                                    .small()
                                    .ghost()
                                    .label("Jump to")
                                    .disabled(missing)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(Event::Jump(target.clone(), Some(ix), false))
                                    })),
                            )
                            .child(
                                Button::new(("side", ix))
                                    .small()
                                    .ghost()
                                    .label("Open to the side")
                                    .disabled(missing)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(Event::Jump(side.clone(), Some(ix), true))
                                    })),
                            ),
                    ),
            );
        }
        if row.proposal.is_some() || row.stale.is_some() {
            let target = row.clone();
            body = body.child(
                Button::new("open-record")
                    .small()
                    .ghost()
                    .label("Open record")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Jump(target.clone(), None, false)))),
            );
        }
        for (author, text) in &row.discussion {
            body = body.child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(c.muted).child(author.clone()))
                    .child(text.clone()),
            );
        }
        for related in self.model.rows.iter().filter(|r| match &key {
            ReviewKey::Issue(id) => r.summary.issue.as_ref() == Some(id),
            ReviewKey::Scene(..) | ReviewKey::Entry(..) | ReviewKey::Record(_) | ReviewKey::Language { .. } | ReviewKey::Stale(_) => matches!(&r.summary.key,ReviewKey::Issue(id) if summary.issue.as_ref()==Some(id)),
        }) {
            let key = related.summary.key.clone();
            body = body.child(
                Button::new(SharedString::from(format!("related-{key:?}")))
                    .small()
                    .ghost()
                    .label(format!("Preview · {}", related.title))
                    .on_click(cx.listener(move |this, _, window, cx| this.reveal_key(&key, window, cx))),
            );
        }
        body.child(actions)
    }
}
