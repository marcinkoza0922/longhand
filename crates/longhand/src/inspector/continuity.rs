//! The document inspector's comparison of POV and reader knowledge, filtered to
//! facts relevant to the open document by default with compact scannable rows.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::continuity::Answer;
use longhand_core::story::records::KnowledgeState;

use super::render::SectionOpts;
use super::{Colors, Inspector, InspectorEvent, Link, DocumentInfo, Section};
use crate::binder::BinderRef;

#[derive(Default)]
pub(crate) struct DocumentContinuity {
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
    /// True when the fact changes here, conflicts, is stale, is tracked here,
    /// or has an active knowledge state involving the document's POV or mentions.
    pub relevant: bool,
}

pub(crate) struct StateRow {
    pub who: String,
    pub answer: Answer,
    pub here: bool,
    pub detail: String,
    pub anchors: Vec<Link>,
    pub unplaced: usize,
}

const SHORT_LIST: usize = 5;

impl Inspector {
    pub(super) fn render_continuity(&mut self, info: &DocumentInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let data = &info.continuity;
        let total_facts = data.facts.len();
        let relevant_facts = data.facts.iter().filter(|f| f.relevant).count();
        let has_alert = !data.anachronisms.is_empty()
            || data
                .facts
                .iter()
                .any(|f| !f.stale.is_empty() || f.states.iter().any(|s| s.answer == Answer::Conflict));
        let detail = if data.anachronisms.is_empty() {
            if relevant_facts == total_facts {
                Some(total_facts.to_string())
            } else {
                Some(format!("{relevant_facts} of {total_facts}"))
            }
        } else {
            Some((relevant_facts + data.anachronisms.len()).to_string())
        };
        let opts = SectionOpts {
            detail,
            tooltip: Some("POV follows story time; reader follows manuscript order."),
            alert: has_alert,
            expand_when_alert: true,
        };
        self.section_with(Section::Continuity, opts, c, cx, |this, cx| {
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
            let visible: Vec<&FactRow> = if this.all_facts {
                data.facts.iter().collect()
            } else {
                data.facts.iter().filter(|f| f.relevant).take(SHORT_LIST).collect()
            };
            if visible.is_empty() && total_facts > 0 && data.anachronisms.is_empty() {
                body = body.child(div().px_1().text_color(c.muted).child("No facts apply to this scene."));
            }
            for fact in &visible {
                body = body.child(this.fact_row(fact, &info.meta.id, c, cx));
            }
            let hidden = total_facts.saturating_sub(visible.len());
            if hidden > 0 || (this.all_facts && total_facts > relevant_facts.min(SHORT_LIST)) {
                let label = if this.all_facts {
                    "Show relevant only".to_owned()
                } else {
                    format!("Show all {total_facts} facts")
                };
                body = body.child(
                    h_flex().px_1().child(
                        div().debug_selector(|| "show-all-facts".into()).child(
                            Button::new("show-all-facts")
                                .xsmall()
                                .ghost()
                                .text_color(c.muted)
                                .label(label)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.all_facts = !this.all_facts;
                                    cx.notify();
                                })),
                        ),
                    ),
                );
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
        let has_conflict = fact.states.iter().any(|s| s.answer == Answer::Conflict);
        let border = if !fact.stale.is_empty() || has_conflict {
            c.warning
        } else if fact.states.iter().any(|s| s.here) {
            c.link
        } else {
            c.bar_track
        };
        let mut body = v_flex().gap_0p5().border_l_2().pl_1().border_color(border).child(title);

        // Compact inline status line(s): keep simple states together on one line,
        // and include evidence links directly inline without extra vertical blocks.
        let mut states_wrap = h_flex().px_1().flex_wrap().gap_x_2().gap_y_0p5().items_center();
        for state in &fact.states {
            let conflict = state.answer == Answer::Conflict;
            let quiet = matches!(state.answer, Answer::Unknown | Answer::State(KnowledgeState::Unaware));
            let text_color = if conflict {
                c.warning
            } else if state.here {
                c.link
            } else if quiet {
                c.muted
            } else {
                c.fg
            };
            let mut item = h_flex().flex_wrap().items_center().gap_1().child(
                div()
                    .when(!quiet || conflict || state.here, |d| d.font_medium())
                    .text_color(text_color)
                    .child(format!("{}: {}", state.who, state.answer.label())),
            );
            if !state.detail.is_empty() {
                item = item.child(div().text_color(c.muted).child(state.detail.clone()));
            }
            for link in &state.anchors {
                item = item.child(self.evidence_link(link, c, cx));
            }
            if state.unplaced > 0 {
                item = item.child(div().text_color(c.warning).child(format!("{} unplaced", state.unplaced)));
            }
            states_wrap = states_wrap.child(item);
        }
        if !fact.states.is_empty() {
            body = body.child(states_wrap);
        }

        if !fact.stale.is_empty() {
            let warning = format!("Stale · {}", fact.stale.join(", "));
            body = body
                .child(div().px_1().text_color(c.warning).child(warning))
                .child(Self::review_fact_button(&fact.id, cx));
        }

        // Compact quiet utility row: expandable extra sources + ghost track toggle.
        let sources_open = self.expanded_facts.contains(&fact.id);
        let mut footer = h_flex().px_0p5().items_center().gap_1().flex_wrap();
        let mut has_footer = false;
        if !fact.sources.is_empty() {
            has_footer = true;
            let fact_id = fact.id.clone();
            let chevron = if sources_open { IconName::ChevronDown } else { IconName::ChevronRight };
            let count = fact.sources.len();
            let label = if count == 1 { "1 source".to_owned() } else { format!("{count} sources") };
            footer = footer.child(
                Button::new(SharedString::from(format!("fact-sources-{}", fact.id)))
                    .ghost()
                    .xsmall()
                    .text_color(c.muted)
                    .child(h_flex().items_center().gap_0p5().child(Icon::new(chevron).xsmall()).child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.expanded_facts.remove(&fact_id) {
                            this.expanded_facts.insert(fact_id.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        if fact.stale.is_empty() {
            has_footer = true;
            let (id, scene, track) = (fact.id.clone(), scene.clone(), !fact.tracked);
            let (label, tip) = if track {
                ("Track", "Mark this fact stale when this scene’s prose changes")
            } else {
                ("Tracked", "Stop tracking this scene as a source of the fact")
            };
            footer = footer.child(
                div()
                    .debug_selector({
                        let id = id.clone();
                        move || format!("track-fact-{id}")
                    })
                    .child(
                        Button::new(SharedString::from(format!("track-{id}")))
                            .ghost()
                            .xsmall()
                            .text_color(if fact.tracked { c.fg } else { c.muted })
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
            );
        }
        if has_footer {
            body = body.child(footer);
        }
        if sources_open && !fact.sources.is_empty() {
            let mut src_row = h_flex().px_1().flex_wrap().gap_1();
            for link in &fact.sources {
                src_row = src_row.child(self.evidence_link(link, c, cx));
            }
            body = body.child(src_row);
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
        h_flex().px_1().child(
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
