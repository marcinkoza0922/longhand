//! The Review tab: the list of proposals, notes and stale records, with the
//! selected proposal's diff or record beside it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::record_suggestion::RecordSuggestionState;

use super::{
    BottomPanel, BottomPanelEvent, Colors, FindingItem, NoteItem, ProposalItem, ReviewItem, StaleItem, diagnostics,
    diff_view, empty, group_header, list_row,
};
use crate::empty_state::{Empty, Room};
use crate::workspace::{AcceptProposal, RejectProposal};

impl BottomPanel {
    pub(super) fn render_review(&mut self, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if self.review.is_empty() && self.problems.is_empty() {
            return Empty::Review.render(Room::Panel, cx);
        }
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut last_group: Option<String> = None;
        let proposals = self.proposal_count();
        let findings = self.review.iter().filter(|i| matches!(i, ReviewItem::Finding(_))).count();
        let diags = self.review.iter().filter(|i| matches!(i, ReviewItem::Diagnostic(_))).count();
        let stale = self.review.iter().filter(|i| matches!(i, ReviewItem::Stale(_))).count();
        for (ix, item) in self.review.iter().enumerate() {
            let group = item.group().to_owned();
            if last_group.as_ref() != Some(&group) {
                let title = match item {
                    ReviewItem::Proposal(_) => format!("Proposals · {proposals}"),
                    ReviewItem::Finding(_) => format!("Findings · {findings}"),
                    ReviewItem::Note(n) => {
                        let count = self.review.iter().filter(|i| matches!(i, ReviewItem::Note(m) if m.scene == n.scene)).count();
                        format!("{} · {count}", n.scene_title)
                    }
                    ReviewItem::Diagnostic(_) => format!("Spelling and grammar · {diags}"),
                    ReviewItem::Stale(_) => format!("Stale · {stale}"),
                };
                rows.push(group_header(title, c));
                last_group = Some(group);
            }
            let selected = ix == self.review_selected;
            let row = match item {
                ReviewItem::Proposal(p) => proposal_row(p, c),
                ReviewItem::Finding(f) => finding_row(f, c),
                ReviewItem::Note(n) => note_row(n, c),
                ReviewItem::Diagnostic(d) => diagnostics::row(d, c),
                ReviewItem::Stale(s) => stale_row(s, c),
            };
            let selector = match item {
                ReviewItem::Diagnostic(d) => format!("diagnostic-row-{}", d.index),
                ReviewItem::Proposal(_) | ReviewItem::Finding(_) | ReviewItem::Note(_) | ReviewItem::Stale(_) => {
                    format!("review-row-{ix}")
                }
            };
            let click_item = item.clone();
            rows.push(
                list_row(("review-row", ix), selected, focused, c)
                    .debug_selector(move || selector)
                    .child(row)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.focus(window, cx);
                        this.select_review(ix, cx);
                        this.browsing = false;
                        // Notes, findings, diagnostics and stale items open at once;
                        // proposals are read here first.
                        if !this.compact && !matches!(click_item, ReviewItem::Proposal(_)) {
                            this.activate(window, cx);
                        }
                    }))
                    .into_any_element(),
            );
        }
        let problems = self.problems.iter().map(|p| {
            h_flex()
                .px_2()
                .py_0p5()
                .gap_1()
                .text_xs()
                .text_color(c.warning)
                .child(Icon::new(IconName::TriangleAlert).xsmall())
                .child(div().flex_1().min_w_0().truncate().child(p.clone()))
                .into_any_element()
        });
        let list = div()
            .id("review-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .pb_2()
            .children(problems.collect::<Vec<_>>())
            .children(rows)
            .vertical_scrollbar(&self.list_scroll);
        let detail = match self.selected_review().cloned() {
            Some(ReviewItem::Proposal(p)) => self.render_proposal(&p, c, cx),
            Some(ReviewItem::Finding(f)) => render_finding(&f, c),
            Some(ReviewItem::Note(n)) => self.render_note(&n, c, cx),
            Some(ReviewItem::Diagnostic(d)) => diagnostics::detail(&d, c),
            Some(ReviewItem::Stale(s)) => render_stale(&s, c),
            None => empty("", c),
        };
        self.comparison(list, detail, (self.review_selected, self.review.len()), c, cx)
    }

    fn render_proposal(&self, p: &ProposalItem, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (accept_id, reject_id) = (p.id.clone(), p.id.clone());
        let mut byline = format!("{} · proposed by {} · {}", p.kind, p.author, p.created);
        if let Some(task) = &p.task {
            byline.push_str(&format!(" · task: {task}"));
        }
        let state = match p.state {
            RecordSuggestionState::Current => None,
            RecordSuggestionState::TargetChanged if p.planning => Some((c.warning,"The field, evidence or saved view changed. Ask for a new proposal.")),
            RecordSuggestionState::TargetChanged => Some((
                c.warning,
                "The proposed change conflicts with the current version. Review the differences and ask for a new proposal.",
            )),
            RecordSuggestionState::TargetMissing => {
                Some((c.danger, "The original was deleted. You can only reject this proposal."))
            }
        };
        let header = v_flex()
            .gap_1()
            .child(div().text_sm().font_semibold().child(p.record.clone()))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .when(p.preview,|bar| {
                        let item = ReviewItem::Proposal(p.clone());
                        bar.child(Button::new("plan-preview").small().outline().label("Preview")
                            .on_click(cx.listener(move |_,_,_,cx| cx.emit(BottomPanelEvent::Activate(Box::new(item.clone()))))))
                    })
                    .when(p.planning,|bar| {
                        let id = p.id.clone();
                        bar.child(Button::new("plan-batch").small().outline().label("Select…")
                            .on_click(cx.listener(move |_,_,_,cx| cx.emit(BottomPanelEvent::SelectPlans(id.clone())))))
                    })
                    .child(
                        div().debug_selector(|| "proposal-accept".into()).child(
                            Button::new("proposal-accept")
                                .primary()
                                .xsmall()
                                .label("Accept")
                                .disabled(p.state != RecordSuggestionState::Current)
                                .tooltip(match p.state {
                                    RecordSuggestionState::TargetMissing => "The original was deleted".into(),
                                    RecordSuggestionState::TargetChanged => "Review the conflicting changes".into(),
                                    RecordSuggestionState::Current => crate::keys::tooltip("Apply the proposed changes", &AcceptProposal, cx),
                                })
                                .on_click(cx.listener(move |_, _, _, cx| cx.emit(BottomPanelEvent::Accept(accept_id.clone())))),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "proposal-reject".into()).child(
                            Button::new("proposal-reject")
                                .outline()
                                .xsmall()
                                .label("Reject")
                                .tooltip(crate::keys::tooltip("Record the rejection", &RejectProposal, cx))
                                .on_click(cx.listener(move |_, _, _, cx| cx.emit(BottomPanelEvent::Reject(reject_id.clone())))),
                        ),
                    ),
            )
            .child(div().text_xs().text_color(c.muted).child(byline))
            .when(!p.note.is_empty(), |this| this.child(div().text_sm().child(p.note.clone())))
            .children(state.map(|(color, message)| {
                h_flex()
                    .gap_1p5()
                    .items_start()
                    .text_xs()
                    .text_color(color)
                    .child(Icon::new(IconName::TriangleAlert).xsmall().mt(px(1.)))
                    .child(div().flex_1().min_w_0().child(message))
            }));
        v_flex()
            .px_3()
            .py_2()
            .gap_2()
            .child(header)
            .child(diff_view::render(
                &p.diff,
                p.is_type,
                "No changes: the proposal matches the current version.",
                c,
                cx.theme().mono_font_family.clone(),
            ))
            .into_any_element()
    }

    fn render_note(&self, n: &NoteItem, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let kind = if n.suggestion { "Suggestion" } else { "Comment" };
        let mut byline = format!("{kind} · {} · {} · in {}", n.author, n.created, n.scene_title);
        match n.replies {
            0 => {}
            1 => byline.push_str(" · 1 reply"),
            r => byline.push_str(&format!(" · {r} replies")),
        }
        let change = n.replacement.as_ref().map(|replacement| {
            v_flex()
                .gap_0p5()
                .child(diff_view::marked_line("−", &n.quote, c.removed, c, &mono))
                .child(diff_view::marked_line("+", replacement, c.added, c, &mono))
        });
        v_flex()
            .px_3()
            .py_2()
            .gap_2()
            .child(div().text_xs().text_color(c.muted).child(byline))
            .when(n.replacement.is_none(), |this| this.child(div().text_sm().italic().child(format!("“{}”", n.quote))))
            .children(change)
            .when(!n.body.trim().is_empty(), |this| {
                this.child(v_flex().text_sm().children(n.body.trim_end().split('\n').map(|line| match line.trim() {
                    "" => div().h(px(6.)),
                    _ => div().child(line.trim_end().to_owned()),
                })))
            })
            .child(div().text_xs().text_color(c.muted).child(n.hint()))
            .into_any_element()
    }

}

fn proposal_row(p: &ProposalItem, c: Colors) -> AnyElement {
    let state = match p.state {
        RecordSuggestionState::Current => None,
        RecordSuggestionState::TargetChanged => Some(("changed since", c.warning)),
        RecordSuggestionState::TargetMissing => Some(("deleted", c.danger)),
    };
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_none().max_w(relative(0.6)).truncate().font_medium().child(p.record.clone()))
                .child(div().flex_none().text_xs().text_color(c.muted).child(p.kind.clone()))
                .child(div().flex_1())
                .children(state.map(|(label, color)| div().flex_none().text_xs().text_color(color).child(label))),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.muted)
                .truncate()
                .child(if p.note.is_empty() { p.author.clone() } else { format!("{} — {}", p.author, p.note) }),
        )
        .into_any_element()
}

fn stale_row(s: &StaleItem, c: Colors) -> AnyElement {
    let scenes: Vec<String> = (s.scenes.iter())
        .map(|scene| if scene.missing { format!("{} (deleted)", scene.title) } else { scene.title.clone() })
        .collect();
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_none().max_w(relative(0.6)).truncate().font_medium().child(s.name.clone()))
                .child(div().flex_none().text_xs().text_color(c.muted).child(s.kind.clone()))
                .child(div().flex_1())
                .when(s.target.is_none(), |this| {
                    this.child(div().flex_none().text_xs().text_color(c.danger).child("deleted"))
                }),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.warning)
                .truncate()
                .child(format!("Source scenes · {}", scenes.join(", "))),
        )
        .into_any_element()
}

fn render_stale(s: &StaleItem, c: Colors) -> AnyElement {
    let scenes = s.scenes.iter().map(|scene| {
        let what = if scene.missing { "deleted" } else { "changed" };
        h_flex()
            .gap_2()
            .text_sm()
            .child(div().child(scene.title.clone()))
            .child(div().text_xs().text_color(c.muted).child(what))
    });
    v_flex()
        .px_3()
        .py_2()
        .gap_2()
        .child(div().text_sm().font_semibold().child(s.name.clone()))
        .child(div().text_xs().text_color(c.muted).child(format!("{} · stale", s.kind)))
        .child(div().text_sm().child("These source scenes have changed or been deleted."))
        .child(v_flex().gap_0p5().children(scenes))
        .child(div().text_xs().text_color(c.muted).child(
            "Press Enter to review the item. After checking the sources, choose Mark up to date.",
        ))
        .into_any_element()
}

fn finding_row(f: &FindingItem, c: Colors) -> AnyElement {
    let meta = if f.scenes.is_empty() { f.author.clone() } else { format!("{} · {}", f.scenes, f.author) };
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().font_medium().child(f.summary.clone()))
                .child(div().flex_none().text_xs().text_color(c.muted).child(f.kind.clone()))
                .when(f.changed, |this| {
                    this.child(div().flex_none().text_xs().text_color(c.warning).child("changed"))
                }),
        )
        .child(div().w_full().text_xs().text_color(c.muted).truncate().child(meta))
        .into_any_element()
}

fn render_finding(f: &FindingItem, c: Colors) -> AnyElement {
    let byline = if f.scenes.is_empty() {
        format!("{} · found by {}", f.kind, f.author)
    } else {
        format!("{} · {} · found by {}", f.kind, f.scenes, f.author)
    };
    let passages = f.passages.iter().map(|(scene, quote)| {
        v_flex()
            .gap_0p5()
            .child(div().text_xs().font_medium().text_color(c.muted).child(scene.clone()))
            .when(!quote.is_empty(), |this| this.child(div().text_sm().italic().child(format!("“{quote}”"))))
    });
    v_flex()
        .px_3()
        .py_2()
        .gap_2()
        .child(div().text_xs().text_color(c.muted).child(byline))
        .child(div().text_sm().font_medium().child(f.summary.clone()))
        .when(!f.passages.is_empty(), |this| this.child(v_flex().gap_1p5().children(passages)))
        .child(div().text_xs().text_color(c.muted).child("Press Enter to open this finding."))
        .into_any_element()
}

fn note_row(n: &NoteItem, c: Colors) -> AnyElement {
    let summary = match &n.replacement {
        Some(r) if r.is_empty() => "→ (delete)".to_owned(),
        Some(r) => format!("→ {r}"),
        None => n.body.lines().next().unwrap_or_default().to_owned(),
    };
    let kind = if n.suggestion { "Suggestion" } else { "Comment" };
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().child(format!("“{}”", n.quote)))
                .when(!n.placed, |this| this.child(div().flex_none().text_xs().text_color(c.warning).child("orphaned"))),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.muted)
                .truncate()
                .child(format!("{kind} · {} — {summary}", n.author)),
        )
        .into_any_element()
}
