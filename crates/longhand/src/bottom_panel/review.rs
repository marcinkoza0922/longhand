//! The Review tab: the list of proposals, notes and stale records, with the
//! selected proposal's diff or record beside it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::proposal::ProposalState;

use super::{
    BottomPanel, BottomPanelEvent, Colors, NoteItem, ProposalItem, ReviewItem, StaleItem, diff_view, empty, group_header,
    list_row,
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
        let stale = self.review.iter().filter(|i| matches!(i, ReviewItem::Stale(_))).count();
        for (ix, item) in self.review.iter().enumerate() {
            let group = item.group().to_owned();
            if last_group.as_ref() != Some(&group) {
                let title = match item {
                    ReviewItem::Proposal(_) => format!("Proposals · {proposals}"),
                    ReviewItem::Note(n) => {
                        let count = self.review.iter().filter(|i| matches!(i, ReviewItem::Note(m) if m.scene == n.scene)).count();
                        format!("{} · {count}", n.scene_title)
                    }
                    ReviewItem::Stale(_) => format!("Stale · {stale}"),
                };
                rows.push(group_header(title, c));
                last_group = Some(group);
            }
            let selected = ix == self.review_selected;
            let row = match item {
                ReviewItem::Proposal(p) => proposal_row(p, c),
                ReviewItem::Note(n) => note_row(n, c),
                ReviewItem::Stale(s) => stale_row(s, c),
            };
            let click_item = item.clone();
            rows.push(
                list_row(("review-row", ix), selected, focused, c)
                    .debug_selector(move || format!("review-row-{ix}"))
                    .child(row)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.focus(window, cx);
                        this.select_review(ix, cx);
                        // A note or a stale record opens at once; a proposal
                        // is read here first.
                        if !matches!(click_item, ReviewItem::Proposal(_)) {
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
            Some(ReviewItem::Note(n)) => self.render_note(&n, c, cx),
            Some(ReviewItem::Stale(s)) => render_stale(&s, c),
            None => empty("", c),
        };
        h_flex()
            .size_full()
            .items_start()
            .child(div().h_full().w(relative(0.38)).min_w(px(260.)).max_w(px(520.)).border_r_1().border_color(c.border).child(list))
            .child(
                div().h_full().flex_1().min_w_0().child(
                    div()
                        .id("review-detail")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.detail_scroll)
                        .child(detail)
                        .vertical_scrollbar(&self.detail_scroll),
                ),
            )
            .into_any_element()
    }

    fn render_proposal(&self, p: &ProposalItem, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (accept_id, reject_id) = (p.id.clone(), p.id.clone());
        let mut byline = format!("{} · proposed by {} · {}", p.kind, p.author, p.created);
        if let Some(task) = &p.task {
            byline.push_str(&format!(" · task: {task}"));
        }
        let state = match p.state {
            ProposalState::Current => None,
            ProposalState::TargetChanged if p.planning => Some((c.warning,"The field, evidence or saved view changed. Ask for a new proposal.")),
            ProposalState::TargetChanged => Some((
                c.warning,
                "This changed since the proposal was made. The diff is against it as it is now; accepting replaces it, and asks first.",
            )),
            ProposalState::TargetMissing => {
                Some((c.danger, "What this would change no longer exists. The proposal can only be rejected."))
            }
        };
        let header = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().text_sm().font_semibold().truncate().child(p.record.clone()))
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
                                .disabled(p.state == ProposalState::TargetMissing)
                                .tooltip(match p.state {
                                    ProposalState::TargetMissing => "What it changes is gone from the novel".into(),
                                    ProposalState::Current | ProposalState::TargetChanged => crate::keys::tooltip("Replace the current version with the proposed one", &AcceptProposal, cx),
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
                                .tooltip(crate::keys::tooltip("Discard the proposal; nothing else changes", &RejectProposal, cx))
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
        let hint = if n.placed {
            "Enter opens it in the scene, where Apply and Reject work as usual (with undo)."
        } else {
            "Its text is gone: open the scene to place it again or delete it."
        };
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
            .child(div().text_xs().text_color(c.muted).child(hint))
            .into_any_element()
    }

}

fn proposal_row(p: &ProposalItem, c: Colors) -> AnyElement {
    let state = match p.state {
        ProposalState::Current => None,
        ProposalState::TargetChanged => Some(("changed since", c.warning)),
        ProposalState::TargetMissing => Some(("deleted", c.danger)),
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
                .child(format!("Changed since: {}", scenes.join(", "))),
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
        .child(div().text_sm().child("It was derived from these scenes, which changed since:"))
        .child(v_flex().gap_0p5().children(scenes))
        .child(div().text_xs().text_color(c.muted).child(
            "Enter opens it. Once it's checked against the scenes (or an agent has updated it), \
             Mark up to date clears this.",
        ))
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
