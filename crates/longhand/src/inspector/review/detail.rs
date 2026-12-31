//! Compact previews and expanded actions. The toggle is a sibling of the
//! detail, so clicks on decisions and passage controls never toggle the row.
use super::super::{
    AnnotationRequest, Colors, FindingAction, Inspector, InspectorEvent, annotations::kind_label, groups::Item,
};
use crate::story::issues_view::{self, outcome_label};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{
    annotation::Kind as Mark,
    review::{Availability, Kind, Outcome, ReviewKey},
};

impl Item {
    pub(super) fn hover_target(&self) -> Option<super::super::ReviewTarget> {
        use super::super::ReviewTarget;
        if let Some(mark) = &self.mark {
            return mark.offset.map(|_| ReviewTarget::Annotation(mark.id.clone()));
        }
        if !self.passages.is_empty() {
            let passage = self.first_passage()?;
            return Some(ReviewTarget::Passage(passage.finding.clone(), passage.passage));
        }
        let location = self.saved.as_ref()?.summary.locations.get(self.location?)?;
        if location.field.is_some() || !matches!(location.availability, Availability::Changed | Availability::Current) {
            return None;
        }
        Some(ReviewTarget::Prose(location.range.clone()?))
    }

    fn first_passage(&self) -> Option<&super::super::ScenePassageRow> {
        self.passages.iter().filter(|p| p.offset.is_some()).min_by_key(|p| p.offset)
    }

    pub(super) fn reveal(&self) -> Option<InspectorEvent> {
        if let Some(mark) = &self.mark {
            return (mark.offset.is_some() && !matches!(mark.kind, Mark::Cut | Mark::SceneVersion))
                .then(|| InspectorEvent::RevealAnnotation(mark.id.clone()));
        }
        if !self.passages.is_empty() {
            let passage = self.first_passage()?;
            return Some(InspectorEvent::RevealPassage(passage.finding.clone(), passage.passage));
        }
        self.saved_jump()
    }

    fn saved_jump(&self) -> Option<InspectorEvent> {
        let row = self.saved.as_ref()?;
        let ix = self.location?;
        let loc = row.summary.locations.get(ix)?;
        matches!(loc.availability, Availability::Changed | Availability::Current)
            .then(|| InspectorEvent::Jump(row.clone(), ix))
    }

    pub(super) fn has_text_preview(&self) -> bool {
        self.saved.as_ref().is_some_and(|row| {
            row.summary.kind == Kind::Suggestion
                && row.note.as_ref().is_some_and(|note| note.replacement.is_some())
        })
    }

    pub(super) fn preview(&self) -> (String, String, String) {
        let saved = self.saved.as_deref();
        let local = saved.and_then(|row| row.summary.locations.get(self.location?));
        let quote = self
            .mark
            .as_ref()
            .map(|mark| mark.excerpt.as_str())
            .or_else(|| {
                self.passages
                    .iter()
                    .min_by_key(|p| p.offset.unwrap_or(usize::MAX))
                    .map(|p| p.row.quote.as_str())
            })
            .or_else(|| local.map(|loc| loc.excerpt.as_str()))
            .unwrap_or_default();
        let body = if let Some(mark) = &self.mark {
            if mark.kind == Mark::Comment {
                mark.body.clone()
            } else {
                mark.summary.clone()
            }
        } else if let Some(row) = saved {
            if let Some(replacement) = row.note.as_ref().and_then(|n| n.replacement.as_ref()) {
                if replacement.is_empty() {
                    "→ (delete)".into()
                } else {
                    format!("→ {replacement}")
                }
            } else if row.title == quote {
                String::new()
            } else {
                row.title.clone()
            }
        } else {
            String::new()
        };
        let mut meta = Vec::new();
        if let Some(field) = local.and_then(|l| l.field.as_ref()) {
            meta.push(longhand_core::entity::humanize(field));
        }
        if let Some(row) = saved {
            if row.summary.outcome != Outcome::Open {
                meta.push(outcome_label(row.summary.outcome).into());
            }
            if row.diagnostic.is_none() && row.stale.is_none() && !row.author.is_empty() {
                meta.push(row.author.clone());
            }
        } else if let Some(mark) = &self.mark {
            if !mark.author.is_empty() {
                meta.push(mark.author.clone());
            }
            if !mark.status.is_open()
                || !matches!(
                    mark.kind,
                    Mark::Comment | Mark::Suggestion | Mark::Cut | Mark::SceneVersion
                )
            {
                meta.push(kind_label(mark).into());
            }
        }
        let replies = self
            .mark
            .as_ref()
            .map_or_else(|| saved.map_or(0, |r| r.summary.replies), |m| m.replies);
        if replies > 0 {
            meta.push(if replies == 1 {
                "1 reply".into()
            } else {
                format!("{replies} replies")
            });
        }
        let quote = if quote.is_empty() {
            String::new()
        } else {
            format!("“{quote}”")
        };
        (quote, body, meta.join(" · "))
    }
}

pub(super) fn preview_column(
    selector: &str,
    quote: String,
    body: String,
    meta: String,
    accent: Option<Hsla>,
    c: Colors,
    origin: AnyElement,
) -> Div {
    let mut origin = Some(origin);
    v_flex()
        .relative()
        .w_full()
        .min_w_0()
        .pl(super::CONTENT_START)
        .gap_0p5()
        .when(!quote.is_empty(), |col| {
            col.child(
                div()
                    .debug_selector(|| format!("{selector}-quote"))
                    .relative()
                    .children(origin.take().map(|measure| {
                        div().absolute().left(-super::CONTENT_START).top_0().bottom_0().w_full().child(measure)
                    }))
                    .child(div().text_sm().text_color(c.fg.blend(c.muted.opacity(0.4))).truncate().child(quote))
                    .when_some(accent, |line, color| {
                        line.child(
                            div()
                                .debug_selector(|| format!("{selector}-quote-line"))
                                .absolute()
                                .left(-super::BADGE_TO_LABEL)
                                .ml(px(-2.))
                                .top_0()
                                .bottom_0()
                                .w(px(2.))
                                .bg(color.opacity(0.75)),
                        )
                    }),
            )
        })
        .children(origin)
        .when(!body.is_empty(), |col| {
            col.child(
                div()
                    .debug_selector(|| format!("{selector}-body"))
                    .text_sm()
                    .text_color(c.fg)
                    .whitespace_normal()
                    .line_clamp(2)
                    .child(body),
            )
        })
        .when(!meta.is_empty(), |col| {
            col.child(div().text_xs().text_color(c.muted).truncate().child(meta))
        })
}

impl Inspector {
    pub(super) fn review_detail(&mut self, item: &Item, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().debug_selector(|| "review-detail".into()).pr_1().gap_1().text_sm();
        let mut actions = h_flex().gap_2().flex_wrap();
        let key = item.key.clone();
        if let Some(mark) = &item.mark {
            let id = mark.id.clone();
            if matches!(mark.kind, Mark::Cut | Mark::SceneVersion) {
                let delete = id.clone();
                return body
                    .child(mark.body.clone())
                    .child(
                        actions
                            .child(
                                Button::new("preview-cut")
                                    .small()
                                    .outline()
                                    .label("Compare")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(InspectorEvent::Annotation(AnnotationRequest::PreviewCut(id.clone())))
                                    })),
                            )
                            .child(
                                Button::new("delete-cut")
                                    .small()
                                    .outline()
                                    .label("Delete")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(InspectorEvent::Annotation(AnnotationRequest::DeleteCut(
                                            delete.clone(),
                                        )))
                                    })),
                            ),
                    )
                    .into_any_element();
            }
            if mark.offset.is_none() && mark.status.is_open() {
                actions = actions.child(
                    Button::new("place")
                        .small()
                        .outline()
                        .label("Place at selection")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(InspectorEvent::Annotation(AnnotationRequest::Place(id.clone())))
                        })),
                );
            }
            let draft = matches!(mark.kind, Mark::Todo | Mark::Provisional);
            if mark.status.is_open() && (draft || mark.offset.is_none()) {
                let delete = mark.id.clone();
                actions = actions.child(
                    Button::new("delete-mark")
                        .small()
                        .outline()
                        .label(if draft { "Clear mark" } else { "Delete" })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(InspectorEvent::Annotation(AnnotationRequest::Delete(delete.clone())))
                        })),
                );
            }
            if !mark.body.is_empty() && !item.has_text_preview() {
                body = body.child(mark.body.clone());
            }
        }
        if let Some(row) = &item.saved {
            if item.mark.is_none() && !item.has_text_preview() {
                if row.issue.is_some() {
                    body = body.child(div().text_xs().text_color(c.muted).child(row.kind.clone()));
                }
                body = body.child(row.title.clone());
            }
            if row.summary.uncertain {
                body = body.child("Uncertain");
            }
            if row.summary.availability == Availability::Unreadable {
                body = body.child(div().text_color(c.warning).child("Couldn’t read the source."));
            }
            for (ix, loc) in row.summary.locations.iter().enumerate() {
                let label = row.labels.get(ix).cloned().unwrap_or_default();
                let warning = match loc.availability {
                    Availability::Current => None,
                    Availability::Changed => Some("Changed since"),
                    Availability::Unplaced => Some("Unplaced"),
                    Availability::Missing => Some("Source missing"),
                    Availability::Unreadable => Some("Unreadable"),
                };
                if item.mark.is_none() && item.passages.is_empty() && row.diagnostic.is_none() {
                    body = body
                        .child(div().text_xs().text_color(c.muted).child(label))
                        .when(!loc.excerpt.is_empty(), |col| col.child(loc.excerpt.clone()));
                }
                if let Some(warning) = warning {
                    body = body.child(div().text_xs().text_color(c.warning).child(warning));
                }
            }
            for p in &item.passages {
                body = body.child(self.passage_row(&p.finding, p.passage, true, &p.row, c, cx));
            }
            if matches!(key, ReviewKey::Entry(..))
                && row.summary.outcome == Outcome::Open
                && row.summary.availability == Availability::Unplaced
            {
                let target = key.clone();
                actions = actions.child(
                    Button::new("place-entry")
                        .outline()
                        .small()
                        .label("Place at selection")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::PlaceEntry(target.clone())))),
                );
            }
            let mut included: Vec<_> = item
                .passages
                .iter()
                .filter(|p| !p.row.note.is_empty())
                .map(|p| &p.row.note)
                .collect();
            body = body.children(
                row.evidence
                    .iter()
                    .filter(|text| {
                        if let Some(ix) = included.iter().position(|note| *note == *text) {
                            included.remove(ix);
                            false
                        } else {
                            true
                        }
                    })
                    .cloned(),
            );
            if let Some(stale) = &row.stale {
                for scene in &stale.scenes {
                    body = body.child(format!(
                        "{} · {}",
                        scene.title,
                        if scene.missing { "Deleted" } else { "Changed" }
                    ));
                }
                let target = row.clone();
                actions = actions.child(
                    Button::new("mark-current")
                        .small()
                        .outline()
                        .label("Mark up to date")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::MarkCurrent(target.clone())))),
                );
            } else if row.diagnostic.is_some() {
                body = body.child(issues_view::check_buttons(
                    row,
                    row.summary.availability != Availability::Unreadable,
                    true,
                    cx,
                    |_, row, action, cx| cx.emit(InspectorEvent::Proofread(row, action)),
                ));
            } else if row.summary.kind == Kind::Suggestion {
                if let Some(note) = &row.note {
                    body = body.child(issues_view::text_preview(note, cx));
                    if !note.body.is_empty() && !row.evidence.contains(&note.body)
                        && !item.passages.iter().any(|p| p.row.note == note.body)
                    {
                        body = body.child(note.body.clone());
                    }
                }
                if let Some(p) = &row.proposal
                    && let Some(diff) = self.comparisons.get(&p.reviewed.id)
                {
                    body = body.child(crate::bottom_panel::diff_view::render(
                        diff,
                        p.is_type,
                        "The suggested values match the current version.",
                        crate::bottom_panel::Colors::new(cx),
                        cx.theme().mono_font_family.clone(),
                    ));
                }
                if row.summary.outcome == Outcome::Open {
                    body = body.child(issues_view::decision_buttons(
                        row,
                        row.summary.availability != Availability::Unreadable,
                        cx,
                        |_, row, accept, cx| cx.emit(InspectorEvent::Decide(row, accept)),
                    ));
                }
            } else {
                let open = row.summary.outcome == Outcome::Open;
                let reply = key.clone();
                let decision = row.clone();
                actions =
                    actions
                        .when(open, |line| {
                            line.child(Button::new("reply").small().outline().label("Reply…").on_click(
                                cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::Reply(reply.clone()))),
                            ))
                        })
                        .child(
                            Button::new("resolve")
                                .small()
                                .outline()
                                .label(if open { "Resolve" } else { "Reopen" })
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(InspectorEvent::Decide(decision.clone(), open))
                                })),
                        );
                if let ReviewKey::Issue(id) = &key {
                    let issue = id.clone();
                    let delete = id.clone();
                    actions =
                        actions
                            .when(open, |line| {
                                line.child(Button::new("dismiss").small().outline().label("Dismiss…").on_click(
                                    cx.listener(move |_, _, _, cx| {
                                        cx.emit(InspectorEvent::Finding(FindingAction::Dismiss(issue.clone())))
                                    }),
                                ))
                            })
                            .child(
                                Button::new("delete-issue")
                                    .small()
                                    .outline()
                                    .label("Delete issue…")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(InspectorEvent::Finding(FindingAction::Delete(delete.clone())))
                                    })),
                            );
                }
            }
            for (author, text) in &row.discussion {
                body = body
                    .child(div().text_xs().text_color(c.muted).child(author.clone()))
                    .child(text.clone());
            }
            if row.ignored.is_none() { actions = actions.child(
                Button::new("show-issues").flex_1().min_w(px(100.))
                    .small()
                    .ghost()
                    .label("Show in Issues")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::ShowInIssues(key.clone())))),
            ); }
        }
        let jump = if let Some(mark) = &item.mark {
            mark.offset.map(|_| InspectorEvent::Annotation(AnnotationRequest::Jump(mark.id.clone())))
        } else {
            item.saved_jump()
        };
        if item.passages.is_empty() && let Some(jump) = jump {
            actions = actions.child(
                Button::new("jump").flex_1().min_w(px(100.))
                    .small()
                    .ghost()
                    .label("Jump to")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(jump.clone()))),
            );
        }
        body.child(actions).into_any_element()
    }
}
