//! A scene's and an entity's sections in the inspector: the scene's
//! mentions and ambiguous names, under its form (`form`), and the entity's
//! references.

use std::collections::BTreeMap;

use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;

use super::{Colors, EntityInfo, Inspector, SceneInfo, Section};
use crate::binder::BinderRef;
use crate::empty_state::{Empty, Room};

impl Inspector {
    pub(super) fn render_scene(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_3();
        body = body.child(self.section(Section::Scene, None, c, cx, |this, cx| this.render_form(info, c, cx)));
        if !info.continuity.facts.is_empty() || !info.continuity.anachronisms.is_empty() {
            body = body.child(self.render_continuity(info, c, cx));
        }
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

    fn render_mentions(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if info.mentions.is_empty() {
            return Empty::Mentions.render(Room::Section, cx);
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
        let provenance_color = if info.provenance == longhand_core::entity::Provenance::Agent {
            c.warning
        } else {
            c.muted
        };
        let header = v_flex()
            .px_1()
            .gap_0p5()
            .child(div().text_base().font_semibold().child(name))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x_1p5()
                    .text_xs()
                    .text_color(c.muted)
                    .child(type_name)
                    .child("·")
                    .child(info.id.to_string()),
            )
            .child(div().text_xs().text_color(provenance_color).child(info.provenance.label()));
        let stale = self.render_stale(&BinderRef::Entity(info.id.clone()), &info.stale, c, cx);

        let detail = (!info.mentioned_in.is_empty()).then(|| info.mentioned_in.len().to_string());
        let mentioned = self.section(Section::MentionedIn, detail, c, cx, |this, cx| {
            if info.mentioned_in.is_empty() {
                return Empty::MentionedIn.render(Room::Section, cx);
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

fn times(count: usize) -> String {
    format!("×{count}")
}
