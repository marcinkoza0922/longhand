//! A scene's and an entity's sections in the inspector: the scene's form,
//! facts, mentions and ambiguous names, and the entity's references.

use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::num::LossyFrom;

use super::{Colors, EntityInfo, Inspector, InspectorEvent, SceneInfo, Section, empty_note, field, thousands};
use crate::binder::BinderRef;

impl Inspector {
    pub(super) fn render_scene(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_3();
        body = body.child(self.section(Section::Scene, None, c, cx, |this, cx| this.render_form(info, c, cx)));
        body = body.child(self.section(Section::Facts, None, c, cx, |_, _| render_facts(info, c)));
        let detail = (!info.mentions.is_empty()).then(|| info.mentions.len().to_string());
        body = body.child(self.section(Section::Mentions, detail, c, cx, |this, cx| this.render_mentions(info, c, cx)));
        if !info.ambiguous.is_empty() {
            let detail = Some(info.ambiguous.len().to_string());
            body = body.child(self.section(Section::Ambiguous, detail, c, cx, |this, cx| {
                this.render_ambiguous(info, c, cx)
            }));
        }
        body = body.children(self.render_scene_story(info, c, cx));
        body = body.children(self.render_scene_findings(&info.findings, c, cx));
        body = body.children(self.render_annotations(c, cx));
        body.into_any_element()
    }

    fn render_form(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let meta = &info.meta;
        let title_note = self.title_empty.then(|| ("A scene needs a title; the last one is kept.".into(), c.danger));
        let goal_note = self.goal_error.clone().map(|e| (e, c.danger));

        let pov_label = meta.pov.as_ref().map(|id| self.card_name(id)).unwrap_or_else(|| "None".into());
        let pov = h_flex()
            .gap_1()
            .child(
                div().flex_1().min_w_0().child(
                    Button::new("inspector-pov")
                        .track_focus(&self.pov_focus)
                        .small()
                        .outline()
                        .w_full()
                        .dropdown_caret(true)
                        .label(pov_label)
                        .tooltip("Choose the point-of-view character")
                        .on_click(cx.listener(|this, _, window, cx| this.pick_pov(window, cx))),
                ),
            )
            .when_some(meta.pov.clone(), |row, id| {
                row.child(
                    Button::new("inspector-open-pov")
                        .small()
                        .ghost()
                        .icon(IconName::ArrowRight)
                        .tooltip("Open the point-of-view character")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(InspectorEvent::Open(BinderRef::Entity(id.clone())))
                        })),
                )
            });

        let time = self.render_time_field(info, c);
        let threads = self.render_threads_field(info, c, cx);

        v_flex()
            .gap_2()
            .px_1()
            .child(field("Title", Input::new(&self.title).small().aria_label("Title"), title_note, c))
            .child(field("Status", Select::new(&self.status).small().accessibility_label("Status"), None, c))
            .child(field("POV", pov, None, c))
            .child(field("Synopsis", Textarea::new(&self.synopsis).small().aria_label("Synopsis"), None, c))
            .child(field(
                "Goal",
                Input::new(&self.goal)
                    .small()
                    .aria_label("Word goal")
                    .suffix(div().text_xs().text_color(c.muted).child("words")),
                goal_note,
                c,
            ))
            .child(time)
            .child(threads)
            .into_any_element()
    }

    fn render_mentions(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if info.mentions.is_empty() {
            return empty_note("No Codex entries are mentioned in this scene.", c);
        }
        // Grouped by type, types by name; within a type, most mentioned first.
        let mut groups: BTreeMap<String, Vec<(Slug, usize)>> = BTreeMap::new();
        for (id, count) in &info.mentions {
            let ty = self.cards.get(id).map(|c| c.type_name.clone()).unwrap_or_else(|| "Missing entries".into());
            groups.entry(ty).or_default().push((id.clone(), *count));
        }
        let mut body = v_flex().gap_2();
        for (ty, entities) in groups {
            let mut group = v_flex().child(div().px_1().text_xs().text_color(c.muted).child(ty));
            for (id, count) in entities {
                let name = self.card_name(&id);
                let row = self.link_row(format!("mention-{id}"), BinderRef::Entity(id), name, Some(times(count)), c, cx);
                group = group.child(row);
            }
            body = body.child(group);
        }
        body.into_any_element()
    }

    fn render_ambiguous(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_1p5().child(
            div()
                .px_1()
                .text_xs()
                .text_color(c.muted)
                .child("Names that more than one entry uses aren't linked automatically, and don't count above."),
        );
        for (name, candidates, count) in &info.ambiguous {
            let mut line = h_flex()
                .px_1()
                .flex_wrap()
                .gap_x_1()
                .text_sm()
                .child(div().font_semibold().child(format!("“{name}”")))
                .child(div().text_color(c.muted).child(format!("{} — could be", times(*count))));
            let last = candidates.len().saturating_sub(1);
            for (i, id) in candidates.iter().enumerate() {
                if i > 0 {
                    line = line.child(div().text_color(c.muted).child(if i == last { "or" } else { "," }));
                }
                line = line.child(self.inline_link(format!("ambiguous-{name}-{id}"), id.clone(), c, cx));
            }
            body = body.child(line);
        }
        body.into_any_element()
    }

    pub(super) fn render_entity(&mut self, info: &EntityInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (name, type_name) = match self.cards.get(&info.id) {
            Some(card) => (card.name.clone(), card.type_name.clone()),
            None => (info.id.to_string(), "Missing entry".into()),
        };
        let header = v_flex()
            .px_1()
            .child(div().text_base().font_semibold().child(name))
            .child(div().text_xs().text_color(c.muted).child(type_name));
        let stale = self.render_stale(&BinderRef::Entity(info.id.clone()), &info.stale, c, cx);

        let detail = (!info.mentioned_in.is_empty()).then(|| info.mentioned_in.len().to_string());
        let mentioned = self.section(Section::MentionedIn, detail, c, cx, |this, cx| {
            if info.mentioned_in.is_empty() {
                return empty_note("No scene mentions this entry yet.", c);
            }
            let rows: Vec<_> = info
                .mentioned_in
                .iter()
                .map(|(id, title, count)| {
                    let target = BinderRef::Scene(id.clone());
                    this.link_row(format!("scene-{id}"), target, title.clone(), Some(times(*count)), c, cx)
                })
                .collect();
            v_flex().children(rows).into_any_element()
        });

        let referenced = self.render_referenced_by(&info.referenced_by, "Nothing refers to this entry yet.", c, cx);

        v_flex().gap_3().child(header).children(stale).child(mentioned).child(referenced).into_any_element()
    }
}

fn render_facts(info: &SceneInfo, c: Colors) -> AnyElement {
    let fact = |label: SharedString, value: AnyElement| {
        h_flex()
            .items_start()
            .gap_2()
            .text_sm()
            .child(div().flex_none().w(px(64.)).truncate().text_color(c.muted).child(label))
            .child(div().flex_1().min_w_0().child(value))
    };
    let chapter = match &info.chapter {
        Some(title) => div().child(title.clone()),
        None => div().text_color(c.muted).child("Unplaced"),
    };
    let words = match info.meta.goal_words {
        None => div().child(format!("{} words", thousands(info.words))).into_any_element(),
        Some(goal) => {
            let goal = usize::lossy_from(goal);
            let fraction = if goal == 0 { 1.0 } else { (f32::lossy_from(info.words) / f32::lossy_from(goal)).min(1.0) };
            let text = if info.words >= goal {
                format!("{} of {} — goal reached", thousands(info.words), thousands(goal))
            } else {
                format!("{} of {} ({}%)", thousands(info.words), thousands(goal), u32::lossy_from((fraction * 100.).floor()))
            };
            let fill = if info.words >= goal { c.success } else { c.bar };
            v_flex()
                .gap_1()
                .child(text)
                .child(
                    div()
                        .w_full()
                        .h(px(3.))
                        .rounded_full()
                        .bg(c.bar_track)
                        .child(div().h_full().rounded_full().w(relative(fraction)).bg(fill)),
                )
                .into_any_element()
        }
    };
    v_flex()
        .gap_1()
        .px_1()
        .child(fact(info.level.clone().into(), chapter.into_any_element()))
        .child(fact("Words".into(), words))
        .into_any_element()
}

fn times(count: usize) -> String {
    format!("×{count}")
}
