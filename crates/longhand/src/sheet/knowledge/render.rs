//! Rendering `Facts` (uncategorized / other facts) and `Knowledge` fields on
//! Codex entity sheets.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::KnowledgeEntry;
use crate::sheet::{EntitySheet, EntitySheetEvent};
use crate::story::colors::{group_status_color, state_color, state_icon};

impl EntitySheet {
    pub(in crate::sheet) fn render_facts_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, hover) = (theme.muted_foreground, theme.border, theme.list_hover);
        let entity = self.meta.id.clone();

        let rows = self.knowledge.subject_facts.iter().enumerate().map(|(ix, fact)| {
            let fid = fact.id.clone();
            let fid_remove = fact.id.clone();
            let entity_remove = entity.clone();
            h_flex()
                .id(("sheet-subject-fact", ix))
                .items_center()
                .gap_1p5()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .hover(move |s| s.bg(hover))
                .child(
                    h_flex()
                        .id(("sheet-subject-fact-open", ix))
                        .flex_1()
                        .min_w_0()
                        .gap_1p5()
                        .items_center()
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::OpenFact(fid.clone()));
                        }))
                        .when(!fact.truth, |el| {
                            el.child(div().text_size(px(10.)).text_color(theme.danger).child("FALSE"))
                        })
                        .child(div().flex_1().min_w_0().text_xs().truncate().child(fact.statement.clone()))
                        .when_some(fact.group_name.clone(), |el, group| {
                            el.child(div().flex_none().text_size(px(10.)).text_color(muted).child(group))
                        }),
                )
                .child(
                    Button::new(("sheet-subject-fact-remove", ix))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(IconName::Close)
                        .tooltip("Remove fact from this entry")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::RemoveSubjectFact {
                                entity: entity_remove.clone(),
                                fact: fid_remove.clone(),
                            });
                        })),
                )
        });

        let add_entity = entity.clone();
        let builder_entity = entity.clone();
        let group_entity = entity.clone();
        v_flex()
            .w_full()
            .gap_1()
            .when(self.knowledge.subject_facts.is_empty(), |el| {
                el.child(div().text_xs().text_color(muted).px_1().child("No other facts linked to this entry."))
            })
            .children(rows)
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("sheet-add-subject-fact")
                            .debug_selector(|| "sheet-add-subject-fact".into())
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Plus)
                            .label("Link fact…")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::AddSubjectFact(add_entity.clone()));
                            })),
                    )
                    .child(
                        Button::new("sheet-new-fact-builder")
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .label("New fact…")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::OpenFactBuilder {
                                    entity: Some(builder_entity.clone()),
                                    category: None,
                                    as_knowledge: false,
                                });
                            })),
                    )
                    .child(
                        Button::new("sheet-new-fact-group-subject")
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .label("New fact group…")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::CreateFactGroupForEntity {
                                    entity: group_entity.clone(),
                                    as_knowledge: false,
                                });
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(in crate::sheet) fn render_knowledge_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, hover) = (theme.muted_foreground, theme.border, theme.list_hover);
        let entity = self.meta.id.clone();

        let render_entry = |id_prefix: &'static str, ix: usize, entry: &KnowledgeEntry, cx: &mut Context<Self>| {
            let color = state_color(entry.state, cx);
            let icon = state_icon(entry.state);
            let fid = entry.fact_id.clone();
            let fid_edit = entry.fact_id.clone();
            let who_edit = entity.clone();
            let mut details = Vec::new();
            if !entry.anchor_label.is_empty() {
                details.push(entry.anchor_label.clone());
            }
            if let Some(belief) = entry.belief.as_deref().filter(|s| !s.is_empty()) {
                details.push(format!("believes: {belief}"));
            }
            if let Some(note) = entry.note.as_deref().filter(|s| !s.is_empty()) {
                details.push(note.to_owned());
            }
            h_flex()
                .id((id_prefix, ix))
                .items_center()
                .gap_1p5()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .hover(move |s| s.bg(hover))
                .child(
                    h_flex()
                        .flex_none()
                        .gap_1()
                        .items_center()
                        .text_xs()
                        .font_medium()
                        .text_color(color)
                        .child(icon)
                        .child(entry.state.label()),
                )
                .child(
                    v_flex()
                        .id(SharedString::from(format!("{id_prefix}-open-{ix}")))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::OpenFact(fid.clone()));
                        }))
                        .child(div().text_xs().truncate().child(entry.statement.clone()))
                        .when(!details.is_empty(), |el| {
                            el.child(div().text_size(px(10.)).text_color(muted).truncate().child(details.join(" · ")))
                        }),
                )
                .child(
                    Button::new(SharedString::from(format!("{id_prefix}-edit-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(assets::IconName::CalendarDays)
                        .tooltip("Update knowledge state / date")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::SetKnowledge {
                                entity: who_edit.clone(),
                                fact: Some(fid_edit.clone()),
                            });
                        })),
                )
        };

        let group_blocks: Vec<_> = self.knowledge.knowledge_groups.iter().enumerate().map(|(gix, group)| {
            let color = group_status_color(group.summary.status, cx);
            let pill = h_flex()
                .flex_none()
                .gap_1()
                .px_1p5()
                .py_0p5()
                .rounded(px(4.))
                .bg(color.opacity(0.14))
                .border_1()
                .border_color(color.opacity(0.35))
                .text_size(px(10.))
                .font_medium()
                .text_color(color)
                .child(group.summary.status.icon())
                .child(group.summary.status.label())
                .child(div().text_color(muted).child(format!("· {}", group.summary.detail())));

            let member_rows: Vec<_> = group
                .entries
                .iter()
                .enumerate()
                .map(|(eix, entry)| render_entry("sheet-kg-entry", gix * 1000 + eix, entry, cx))
                .collect();

            v_flex()
                .gap_1()
                .p_1p5()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().text_xs().font_semibold().truncate().child(group.name.clone()))
                        .child(pill),
                )
                .children(member_rows)
        }).collect();

        let ungrouped_rows: Vec<_> = self
            .knowledge
            .ungrouped_knowledge
            .iter()
            .enumerate()
            .map(|(ix, entry)| render_entry("sheet-k-entry", ix, entry, cx))
            .collect();

        let empty = self.knowledge.knowledge_groups.is_empty() && self.knowledge.ungrouped_knowledge.is_empty();
        let add_who = entity.clone();
        let group_who = entity.clone();

        v_flex()
            .w_full()
            .gap_1p5()
            .when(empty, |el| {
                el.child(div().text_xs().text_color(muted).px_1().child("No knowledge recorded yet."))
            })
            .children(group_blocks)
            .children(ungrouped_rows)
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("sheet-add-knowledge")
                            .debug_selector(|| "sheet-add-knowledge".into())
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Plus)
                            .label("Add / update knowledge…")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::SetKnowledge { entity: add_who.clone(), fact: None });
                            })),
                    )
                    .child(
                        Button::new("sheet-new-fact-group-knowledge")
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .label("New fact group…")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::CreateFactGroupForEntity {
                                    entity: group_who.clone(),
                                    as_knowledge: true,
                                });
                            })),
                    ),
            )
            .into_any_element()
    }
}
