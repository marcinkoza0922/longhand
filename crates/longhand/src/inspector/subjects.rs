//! A scene's tabs (Details, Story, Review) and an entity's sections in the
//! inspector: mentions, ambiguous names, and filterable/capped references.

use std::collections::BTreeMap;

use gpui_kit::component::input::Input;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::render::{SectionOpts, section_stack};
use super::{Colors, EntityInfo, Inspector, InspectorTab, SceneInfo, Section};
use crate::binder::BinderRef;
use crate::empty_state::{Empty, Room};

/// Default row cap for scene mentions before offering "Show all".
const SCENE_MENTION_LIMIT: usize = 12;
/// Default row cap for an entity's "Mentioned in" list.
const ENTITY_MENTION_LIMIT: usize = 10;
/// Show an inline filter input on entities/records once total rows exceed this.
pub(super) const FILTER_THRESHOLD: usize = 12;

impl Inspector {
    pub(super) fn render_scene(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        match self.tab {
            InspectorTab::Details => self.render_scene_details(info, c, cx),
            InspectorTab::Story => self.render_scene_story_tab(info, c, cx),
            InspectorTab::Review => self.render_scene_review_tab(info, c, cx),
        }
    }

    fn render_scene_details(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        section_stack(vec![self.render_form(info, c, cx)], c)
    }

    fn render_scene_story_tab(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut sections = Vec::new();
        if !info.continuity.facts.is_empty() || !info.continuity.anachronisms.is_empty() {
            sections.push(self.render_continuity(info, c, cx));
        }
        let detail = (!info.mentions.is_empty()).then(|| info.mentions.len().to_string());
        sections.push(self.section(Section::Mentions, detail, c, cx, |this, cx| this.render_mentions(info, c, cx)));
        if !info.ambiguous.is_empty() {
            let opts = SectionOpts {
                detail: Some(info.ambiguous.len().to_string()),
                tooltip: Some(
                    "Names that more than one entry uses aren't linked automatically, and don't count above.",
                ),
                alert: true,
                expand_when_alert: true,
            };
            sections.push(self.section_with(Section::Ambiguous, opts, c, cx, |this, cx| {
                this.render_ambiguous(info, c, cx)
            }));
        }
        sections.extend(self.render_scene_story(info, c, cx));
        section_stack(sections, c)
    }

    pub(super) fn show_in_issues(&self,row:&super::AnnotationRow,cx:&mut Context<Self>)->Option<Button>{
        use gpui_kit::component::button::ButtonVariants as _;
        if !matches!(row.kind,longhand_core::annotation::Kind::Comment|longhand_core::annotation::Kind::Suggestion){return None;}
        let super::Subject::Scene(info)=&self.subject else{return None};
        let key=longhand_core::review::ReviewKey::Scene(info.meta.id.clone(),row.id.clone());
        Some(Button::new(SharedString::from(format!("show-{}",row.id))).ghost().xsmall().label("Show in Issues").on_click(cx.listener(move |_,_,_,cx|{
            cx.stop_propagation();
            cx.emit(super::InspectorEvent::ShowInIssues(key.clone()));
        })))
    }

    pub(super) fn feedback_rows(&self,scene:bool,c:Colors,cx:&mut Context<Self>)->AnyElement{
        use gpui_kit::component::button::ButtonVariants as _;
        use longhand_core::review::ReviewKey;
        let mut list=v_flex().gap_2();
        for row in &self.feedback{
            let key=row.summary.key.clone();
            if scene && matches!(key,ReviewKey::Scene(..)|ReviewKey::Issue(_)){continue;}
            list=list.child(v_flex().gap_1().border_b_1().border_color(c.border).pb_2()
                .child(div().text_xs().text_color(c.muted).child(format!("{} · {}",row.kind,row.author)))
                .child(div().text_sm().child(row.title.clone()))
                .child(Button::new(SharedString::from(format!("feedback-{key:?}"))).small().ghost().label("Show in Issues")
                    .on_click(cx.listener(move |_,_,_,cx|cx.emit(super::InspectorEvent::ShowInIssues(key.clone()))))));
        }
        list.when(!scene&&self.feedback.is_empty(),|d|d.child("No feedback on this entry.")).into_any_element()
    }

    fn render_scene_review_tab(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut sections = Vec::new();
        if let Some(orphaned) = self.render_orphaned_annotations(c, cx) {
            sections.push(orphaned);
        }
        if let Some(findings) = self.render_scene_findings(&info.findings, c, cx) {
            sections.push(findings);
        }
        if let Some(open) = self.render_open_annotations(c, cx) {
            sections.push(open);
        }
        if self.feedback.iter().any(|r| !matches!(r.summary.key,longhand_core::review::ReviewKey::Scene(..)|longhand_core::review::ReviewKey::Issue(_))){sections.push(self.feedback_rows(true,c,cx));}
        if let Some(revisions) = self.render_revision_annotations(c, cx) {
            sections.push(revisions);
        }
        if let Some(cuts) = self.render_scene_cuts(c, cx) {
            sections.push(cuts);
        }
        if let Some(closed) = self.render_closed_annotations(c, cx) {
            sections.push(closed);
        }
        if sections.is_empty() {
            return div().pt_2().child(Empty::Comments.render(Room::Section, cx)).into_any_element();
        }
        section_stack(sections, c)
    }

    fn render_mentions(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if info.mentions.is_empty() {
            return Empty::Mentions.render(Room::Section, cx);
        }
        let expanded = self.expanded_lists.contains("scene-mentions");
        let total = info.mentions.len();
        let limit = if expanded { total } else { SCENE_MENTION_LIMIT.min(total) };

        // Group by top-level Codex type (merging e.g. "Character › Main" and
        // "Character › Minor" into "Character") to avoid redundant sub-headers.
        let mut groups: BTreeMap<String, Vec<(Slug, usize)>> = BTreeMap::new();
        for (id, count) in info.mentions.iter().take(limit) {
            let ty = self
                .cards
                .get(id)
                .map(|c| top_level_type(&c.type_name).to_owned())
                .unwrap_or_else(|| "Missing entries".into());
            groups.entry(ty).or_default().push((id.clone(), *count));
        }
        let mut body = v_flex().gap_2();
        for (ty, mut entities) in groups {
            entities.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let mut group = v_flex().child(div().px_1().text_xs().text_color(c.muted).child(ty));
            for (id, count) in entities {
                let name = self.card_name(&id);
                let row = self.link_row(format!("mention-{id}"), BinderRef::Entity(id), name, Some(times(count)), c, cx);
                group = group.child(row);
            }
            body = body.child(group);
        }
        if total > SCENE_MENTION_LIMIT {
            body = body.child(self.list_toggle("scene-mentions", total, "entries", c, cx));
        }
        body.into_any_element()
    }

    fn render_ambiguous(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_1p5();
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

        let show_filter = info.mentioned_in.len() + info.referenced_by.len() > FILTER_THRESHOLD;
        let query = if show_filter { self.list_filter.read(cx).value().trim().to_lowercase() } else { String::new() };

        let mut sections = Vec::new();
        let top = v_flex()
            .gap_2()
            .child(header)
            .when(show_filter, |this| {
                this.child(
                    div().px_1().debug_selector(|| "inspector-list-filter".into()).child(
                        Input::new(&self.list_filter).small().cleanable(true).aria_label("Filter mentions and references"),
                    ),
                )
            })
            .into_any_element();
        sections.push(top);

        if let Some(stale) = self.render_stale(&BinderRef::Entity(info.id.clone()), &info.stale, c, cx) {
            sections.push(stale);
        }

        let filtered_mentions: Vec<&(Slug, String, usize)> = if query.is_empty() {
            info.mentioned_in.iter().collect()
        } else {
            info.mentioned_in.iter().filter(|(_, title, _)| title.to_lowercase().contains(&query)).collect()
        };
        let detail = if info.mentioned_in.is_empty() {
            None
        } else if !query.is_empty() {
            Some(format!("{} of {}", filtered_mentions.len(), info.mentioned_in.len()))
        } else {
            Some(info.mentioned_in.len().to_string())
        };
        let mentioned = self.section(Section::MentionedIn, detail, c, cx, |this, cx| {
            if info.mentioned_in.is_empty() {
                return Empty::MentionedIn.render(Room::Section, cx);
            }
            if filtered_mentions.is_empty() {
                return super::empty_note("No matching scenes.", c);
            }
            let expanded = !query.is_empty() || this.expanded_lists.contains("mentioned-in");
            let total = filtered_mentions.len();
            let limit = if expanded { total } else { ENTITY_MENTION_LIMIT.min(total) };
            let rows: Vec<_> = filtered_mentions
                .iter()
                .take(limit)
                .map(|(id, title, count)| {
                    let target = BinderRef::Scene(id.clone());
                    this.link_row(format!("scene-{id}"), target, title.clone(), Some(times(*count)), c, cx)
                })
                .collect();
            let mut list = v_flex().children(rows);
            if query.is_empty() && total > ENTITY_MENTION_LIMIT {
                list = list.child(this.list_toggle("mentioned-in", total, "scenes", c, cx));
            }
            list.into_any_element()
        });
        sections.push(mentioned);

        let referenced = self.render_referenced_by(&info.referenced_by, &query, "Nothing refers to this entry yet.", c, cx);
        sections.push(referenced);

        section_stack(sections, c)
    }
}

/// Top-level Codex type name (`"Character › Main"` → `"Character"`).
fn top_level_type(type_name: &str) -> &str {
    type_name.split_once(" › ").map_or(type_name, |(top, _)| top)
}

fn times(count: usize) -> String {
    format!("×{count}")
}
