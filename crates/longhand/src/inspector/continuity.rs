//! The scene inspector's comparison of POV and reader knowledge.

use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::continuity::Answer;

use super::{Colors, Inspector, InspectorEvent, Link, SceneInfo, Section};
use crate::binder::BinderRef;

#[derive(Default)]
pub(crate) struct SceneContinuity {
    pub summary: String,
    pub facts: Vec<FactRow>,
    pub anachronisms: Vec<AnachronismRow>,
}

pub(crate) struct AnachronismRow {
    pub entity: Slug,
    pub matched: String,
    pub reason: String,
}

pub(crate) struct FactRow {
    pub id: Slug,
    pub statement: String,
    pub states: Vec<StateRow>,
    pub stale: Vec<String>,
    pub sources: Vec<Link>,
    pub tracked: bool,
}

pub(crate) struct StateRow {
    pub who: String,
    pub answer: Answer,
    pub here: bool,
    pub detail: String,
    pub anchors: Vec<Link>,
    pub unplaced: usize,
}

const SHORT_LIST: usize = 3;

impl Inspector {
    pub(super) fn render_continuity(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let data = &info.continuity;
        let count = data.facts.len() + data.anachronisms.len();
        self.section(Section::Continuity, Some(count.to_string()), c, cx, |this, cx| {
            let mut body = v_flex().gap_2().text_xs();
            if !data.anachronisms.is_empty() {
                let mut block = v_flex()
                    .gap_1()
                    .border_l_2()
                    .pl_1()
                    .border_color(c.warning)
                    .child(div().px_1().font_medium().text_color(c.warning).child("Timed name warnings"));
                for (ix, item) in data.anachronisms.iter().enumerate() {
                    let link = this.inline_link_to(
                        format!("anachronism-{ix}-{}", item.entity),
                        BinderRef::Entity(item.entity.clone()),
                        item.matched.clone(),
                        c,
                        cx,
                    );
                    block = block.child(
                        v_flex()
                            .gap_0p5()
                            .child(link)
                            .child(div().px_1().text_color(c.muted).child(item.reason.clone())),
                    );
                }
                body = body.child(block);
            }
            if !data.summary.is_empty() {
                body = body.child(div().px_1().text_color(c.muted).child(data.summary.clone()));
            }
            let fact_count = data.facts.len();
            let limit = if this.all_facts { fact_count } else { SHORT_LIST };
            for fact in data.facts.iter().take(limit) {
                body = body.child(this.fact_row(fact, &info.meta.id, c, cx));
            }
            if fact_count > SHORT_LIST {
                let label = if this.all_facts {
                    "Show fewer facts".into()
                } else {
                    format!("Show all {fact_count} facts")
                };
                body = body.child(Button::new("show-all-facts").small().outline().label(label).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.all_facts = !this.all_facts;
                        cx.notify();
                    },
                )));
            }
            body.into_any_element()
        })
    }

    fn fact_row(&mut self, fact: &FactRow, scene: &Slug, c: Colors, cx: &mut Context<Self>) -> Div {
        let title = self.link_row(
            format!("continuity-fact-{}", fact.id),
            BinderRef::Fact(fact.id.clone()),
            fact.statement.clone(),
            None,
            c,
            cx,
        );
        let mut body = v_flex()
            .gap_1()
            .border_l_2()
            .pl_1()
            .border_color(if fact.stale.is_empty() { c.bar_track } else { c.warning })
            .child(title);
        for state in &fact.states {
            let conflict = state.answer == Answer::Conflict;
            let label = format!("{} · {}", state.who, state.answer.label());
            let mut row = v_flex().px_1().child(
                div()
                    .font_medium()
                    .child(label)
                    .when(conflict, |d| d.text_color(c.warning))
                    .when(state.here && !conflict, |d| d.text_color(c.link)),
            );
            if !state.detail.is_empty() {
                row = row.child(div().text_color(c.muted).child(state.detail.clone()));
            }
            for link in &state.anchors {
                row = row.child(self.evidence_link(link, c, cx));
            }
            if state.unplaced > 0 {
                row = row.child(div().text_color(c.warning).child(format!("Unplaced changes · {}", state.unplaced)));
            }
            body = body.child(row);
        }
        if !fact.sources.is_empty() {
            body = body.child(div().px_1().text_color(c.muted).child("Sources"));
            for link in &fact.sources {
                body = body.child(self.evidence_link(link, c, cx));
            }
        }
        if !fact.stale.is_empty() {
            let warning = format!("Stale · {}", fact.stale.join(", "));
            body = body
                .child(div().px_1().text_color(c.warning).child(warning))
                .child(Self::review_fact_button(&fact.id, cx));
        } else {
            let (id, scene, track) = (fact.id.clone(), scene.clone(), !fact.tracked);
            let (label, tip) = if track {
                ("Track this scene", "Mark this fact stale when this scene’s prose changes")
            } else {
                ("Stop tracking", "Remove this scene as a source of the fact")
            };
            body = body.child(
                h_flex().child(
                    div()
                        .debug_selector({
                            let id = id.clone();
                            move || format!("track-fact-{id}")
                        })
                        .child(
                            Button::new(SharedString::from(format!("track-{id}")))
                                .outline()
                                .xsmall()
                                .label(label)
                                .tooltip(tip)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(InspectorEvent::TrackFact {
                                        fact: id.clone(),
                                        scene: scene.clone(),
                                        track,
                                    });
                                })),
                        ),
                ),
            );
        }
        body
    }

    fn evidence_link(&mut self, link: &Link, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        match &link.target {
            Some(target) => {
                self.inline_link_to(format!("evidence-{}", target.id()), target.clone(), link.label.clone(), c, cx)
            }
            None => div().px_1().text_color(c.muted).child(link.label.clone()).into_any_element(),
        }
    }

    pub(super) fn review_fact_button(id: &Slug, cx: &mut Context<Self>) -> Div {
        let fact = id.clone();
        h_flex().child(
            div()
                .debug_selector({
                    let id = id.clone();
                    move || format!("review-fact-{id}")
                })
                .child(
                    Button::new(SharedString::from(format!("review-{id}")))
                        .outline()
                        .xsmall()
                        .label("Review changes")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::ReviewFact(fact.clone())))),
                ),
        )
    }
}
