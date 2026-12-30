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

pub(crate) fn decision_buttons<T: 'static>(
    row: &Rc<Row>,
    writable: bool,
    cx: &Context<T>,
    decide: fn(&mut T, Rc<Row>, bool, &mut Context<T>),
) -> Div {
    let mut actions = h_flex().flex_wrap().gap_2();
    let previous = row.summary.kind == Kind::PreviousEdit;
    let choices = if previous {
        [(true, "Keep change", "keep-change"), (false, "Revert change", "revert-change")]
    } else {
        [(true, "Accept", "proposal-accept"), (false, "Reject", "proposal-reject")]
    };
    for (accept, label, id) in choices {
        let enabled = writable
            && if previous {
                row.summary.availability == Availability::Current && row.note.as_ref().is_some_and(|note| note.original.is_some())
            } else if accept {
                row.summary.can_accept()
            } else {
                row.summary.can_reject()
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
                    .on_click(
                        cx.listener(move |this, _, _, cx| decide(this, row.clone(), accept, cx)),
                    ),
            ),
        );
    }
    actions
}

pub(crate) fn copy_original(text: &str) -> Button {
    let text = text.to_owned();
    Button::new("copy-original").ghost().small().label("Copy original")
        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())))
}

pub(crate) fn text_preview(note: &longhand_core::annotation::Annotation, cx: &App) -> AnyElement {
    let before = note
        .expected
        .as_ref()
        .or(note.anchor.as_ref())
        .map_or("", |a| a.quote.as_str());
    if note.is_revision() {
        let original = note.original.as_deref().unwrap_or_default();
        let display = |text: &str| if text.is_empty() { "—".to_owned() } else { text.to_owned() };
        return v_flex().gap_1()
            .child(div().font_medium().child("Before"))
            .child(display(original))
            .child(copy_original(original))
            .child(div().font_medium().child("Current"))
            .child(display(before))
            .into_any_element();
    }
    let after = note.replacement.as_deref().unwrap_or_default();
    let diff = longhand_core::diff::lines(before, after);
    v_flex()
        .gap_1()
        .when(before.is_empty(), |d| d.child("Inserted"))
        .when(after.is_empty(), |d| d.child("Removed"))
        .child(diff_view::prose(&diff, cx))
        .into_any_element()
}

impl IssuesView {
    pub(crate) fn resolvable_comment(&self) -> Option<&Rc<Row>> {
        self.row().filter(|row| {
            row.group == Group::Feedback && row.summary.kind == Kind::Comment
                && row.summary.outcome == Outcome::Open && !self.model.readonly
                && row.summary.availability != Availability::Unreadable
        })
    }

    pub(super) fn detail(&self, row: &Rc<Row>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let summary = &row.summary;
        let c = Colors::new(cx);
        let key = summary.key.clone();
        let mut byline = row.author.clone();
        if !summary.created.is_empty() {
            byline.push_str(" · ");
            byline.push_str(&crate::editor::annotations::time_label(&summary.created));
        }
        if summary.outcome != Outcome::Open {
            byline.push_str(" · ");
            byline.push_str(outcome_label(summary.outcome));
        }
        let mut body = v_flex()
            .p_4()
            .gap_2()
            .text_sm()
            .child(div().font_semibold().child(row.kind.clone()))
            .when(summary.kind != Kind::PreviousEdit, |body| body.child(div().text_base().font_medium().child(row.title.clone())))
            .child(div().text_xs().text_color(c.muted).child(byline))
            .when(summary.uncertain, |body| body.child("Uncertain"))
            .when_some(summary.decided_at.as_ref(), |body, time| {
                body.child(crate::editor::annotations::time_label(time))
            })
            .children(row.evidence.iter().cloned());
        let mut actions = h_flex().flex_wrap().gap_2();
        let writable = !self.model.readonly && summary.availability != Availability::Unreadable;
        if summary.kind == Kind::PreviousEdit && summary.outcome == Outcome::Open {
            actions = actions.child(decision_buttons(row, writable, cx, |_, row, keep, cx| {
                cx.emit(Event::Decide(row, keep))
            }));
        }
        if summary.kind == Kind::Suggestion && summary.outcome == Outcome::Open {
            actions = actions.child(decision_buttons(row, writable, cx, |_, row, accept, cx| {
                cx.emit(Event::Decide(row, accept))
            }));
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
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(Event::Reply(reply.clone()))),
                        ),
                );
            }
            let decision = row.clone();
            actions = actions.child(
                Button::new("resolve")
                    .debug_selector(|| "issue-resolve".into())
                    .small()
                    .outline()
                    .label(if open { "Resolve" } else { "Reopen" })
                    .disabled(!writable)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Event::Decide(decision.clone(), open))
                    })),
            );
            if let ReviewKey::Issue(id) = &key {
                if open {
                    let issue = id.clone();
                    let target = row.clone();
                    actions = actions
                        .child(
                            Button::new("add-location")
                                .small()
                                .ghost()
                                .label("Add location…")
                                .disabled(!writable)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(Event::AddLocation(issue.clone()))
                                })),
                        )
                        .child(
                            Button::new("suggest-for")
                                .small()
                                .ghost()
                                .label("Suggest change…")
                                .disabled(!writable)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(Event::SuggestFor(target.clone()))
                                })),
                        );
                    let id = id.clone();
                    actions = actions.child(
                        Button::new("dismiss")
                            .small()
                            .outline()
                            .label("Dismiss…")
                            .disabled(!writable)
                            .on_click(
                                cx.listener(move |_, _, _, cx| cx.emit(Event::Dismiss(id.clone()))),
                            ),
                    );
                }
                let id = id.clone();
                actions = actions.child(
                    Button::new("delete")
                        .small()
                        .ghost()
                        .label("Delete issue…")
                        .disabled(!writable)
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(Event::Delete(id.clone()))),
                        ),
                );
            }
        }
        if let Some(stale) = &row.stale {
            let id = stale.record.clone();
            let compare = id.clone();
            let reviewed = row.clone();
            actions = actions.child(Button::new("compare-sources").small().outline().label("Review changes").on_click(cx.listener(move |_,_,_,cx|cx.emit(Event::Compare(compare.clone())))));
            actions = actions.child(
                Button::new("current")
                    .small()
                    .outline()
                    .label("Mark up to date")
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(Event::MarkCurrent(reviewed.clone()))),
                    ),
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
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(Event::Jump(row.clone(), None, true))
                        })),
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
            && matches!(summary.kind, Kind::Suggestion | Kind::PreviousEdit)
        {
            body = body.child(text_preview(note, cx));
            if note.is_revision() && summary.availability == Availability::Unplaced {
                body = body.child("Jump to the scene, select the passage and choose Place at selection in Review.");
            }
        }
        if row.diagnostic.is_some() {
            body = body.child(check_buttons(row,writable,false,cx,|_,row,action,cx|cx.emit(Event::Proofread(row,action))));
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
                    .when(self.preview.index != Some(ix) && !loc.excerpt.is_empty(), |d| {
                        d.child(div().italic().child(loc.excerpt.clone()))
                    })
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .when(summary.locations.len() > 1, |line| line.child(
                                Button::new(("preview",ix)).small().outline()
                                    .label(if self.preview.index == Some(ix) {"Previewing"} else {"Preview"})
                                    .on_click(cx.listener(move |this, _, _, cx| this.choose_location(ix,cx)))
                            ))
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
            if self.preview.index == Some(ix) && !self.wide_preview()
                && let Some(source) = &self.preview.source {
                body = body.child(source.context(true,cx));
            }
        }
        if row.proposal.is_some() || row.stale.is_some() {
            let target = row.clone();
            body = body.child(
                Button::new("open-record")
                    .small()
                    .ghost()
                    .label("Open record")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Event::Jump(target.clone(), None, false))
                    })),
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
            ReviewKey::Scene(..)
            | ReviewKey::Entry(..)
            | ReviewKey::Record(_)
            | ReviewKey::Language { .. }
            | ReviewKey::Stale(_) => {
                matches!(&r.summary.key,ReviewKey::Issue(id) if summary.issue.as_ref()==Some(id))
            }
        }) {
            let key = related.summary.key.clone();
            body = body.child(
                Button::new(SharedString::from(format!("related-{key:?}")))
                    .small()
                    .ghost()
                    .label(format!("Preview · {}", related.title))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.reveal_key(&key, window, cx)),
                    ),
            );
        }
        body.child(actions)
    }
}
