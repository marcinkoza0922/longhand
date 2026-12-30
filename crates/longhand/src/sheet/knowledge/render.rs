//! Rendering `Facts` (uncategorized / other facts) and `Knowledge` section
//! cards on Codex entity dossiers with pill status badges, right-aligned story
//! anchors, and hairline row dividers.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::FieldDef;

use super::KnowledgeEntry;
use crate::sheet::{EntitySheet, EntitySheetEvent, card};
use crate::story::colors::{state_color, state_icon};

impl EntitySheet {
    /// Subtle "Track knowledge" button shown beside populated canonical Codex
    /// fields (and `Name`) to lazily promote or open the field's tracked fact.
    pub(in crate::sheet) fn render_track_fact_button(
        &self,
        key: &str,
        change_from: Option<longhand_core::story::SpanAnchor>,
        has_value: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.note.is_some() {
            return None;
        }
        let lookup_key = (key.to_owned(), change_from.clone());
        let existing = self.knowledge.tracked_fields.get(&lookup_key).cloned();
        if !has_value && existing.is_none() {
            return None;
        }
        let theme = cx.theme();
        let entity = self.meta.id.clone();
        let field_key = key.to_owned();
        let btn_id = SharedString::from(format!("sheet-track-fact-{key}-{}", change_from.is_some()));
        let (color, tip) = match &existing {
            Some((_, 0)) => (theme.primary, "Tracked in Knowledge Matrix — click to set who knows".to_owned()),
            Some((_, n)) => {
                let noun = if *n == 1 { "character" } else { "characters" };
                (theme.primary, format!("Tracked in Knowledge Matrix ({n} {noun}) — click to open"))
            }
            None => (theme.muted_foreground, "Track who knows this in Knowledge Matrix".to_owned()),
        };
        let btn = Button::new(btn_id)
            .ghost()
            .xsmall()
            .tab_stop(false)
            .icon(IconName::Eye)
            .text_color(color)
            .tooltip(tip)
            .on_click(cx.listener(move |_, _, _, cx| match &existing {
                Some((fact_id, _)) => cx.emit(EntitySheetEvent::OpenFact(fact_id.clone())),
                None => cx.emit(EntitySheetEvent::TrackFieldFact {
                    entity: entity.clone(),
                    key: field_key.clone(),
                    change_from: change_from.clone(),
                }),
            }));
        Some(btn.into_any_element())
    }

    pub(in crate::sheet) fn render_facts_field(&self, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover, danger) = (theme.muted_foreground, theme.list_hover, theme.danger);
        let view_mode = self.is_view_mode();
        let entity = self.meta.id.clone();
        let count = self.knowledge.subject_facts.len();

        let rows = self.knowledge.subject_facts.iter().enumerate().map(|(ix, fact)| {
            let fid = fact.id.clone();
            let fid_remove = fact.id.clone();
            let entity_remove = entity.clone();
            let row_group = SharedString::from(format!("sheet-subject-fact-group-{ix}"));
            let tip = if view_mode {
                format!("{} — click to open", fact.statement)
            } else {
                format!("{} — click to edit", fact.statement)
            };
            let tag = Button::new(("sheet-subject-fact-open", ix))
                .ghost()
                .xsmall()
                .tab_stop(false)
                .flex_1()
                .min_w_0()
                .px_1()
                .accessibility_label(fact.statement.clone())
                .tooltip(tip)
                .on_click(cx.listener(move |_, _, _, cx| {
                    if view_mode {
                        cx.emit(EntitySheetEvent::OpenFact(fid.clone()));
                    } else {
                        cx.emit(EntitySheetEvent::EditFact(fid.clone()));
                    }
                }))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap_1p5()
                        .items_center()
                        .when(!fact.truth, |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .px_1()
                                    .rounded(px(3.))
                                    .bg(danger.opacity(0.14))
                                    .text_size(card::text_micro(cx))
                                    .font_semibold()
                                    .text_color(danger)
                                    .child("FALSE"),
                            )
                        })
                        .child(div().flex_1().min_w_0().text_size(card::text_sm(cx)).truncate().child(fact.statement.clone())),
                );
            let remove_btn = (!view_mode).then(|| {
                div()
                    .flex_none()
                    .invisible()
                    .group_hover(row_group.clone(), |s| s.visible())
                    .child(
                        Button::new(("sheet-subject-fact-remove", ix))
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Close)
                            .tooltip("Delete fact")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::RemoveSubjectFact {
                                    entity: entity_remove.clone(),
                                    fact: fid_remove.clone(),
                                });
                            })),
                    )
            });
            h_flex()
                .id(("sheet-subject-fact", ix))
                .group(row_group)
                .w_full()
                .min_w_0()
                .items_center()
                .gap_1()
                .px_3()
                .py_1p5()
                .when(ix > 0, |el| el.border_t_1().border_color(card::row_divider(cx)))
                .hover(move |s| s.bg(hover.opacity(0.4)))
                .child(tag)
                .children(remove_btn)
        });

        let add_btn = (!view_mode).then(|| {
            let add_entity = entity.clone();
            Button::new("sheet-add-other-fact")
                .debug_selector(|| "sheet-add-other-fact".into())
                .ghost()
                .xsmall()
                .tab_stop(false)
                .icon(IconName::Plus)
                .label("Add…")
                .text_color(muted)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(EntitySheetEvent::OpenFactBuilder {
                        entity: Some(add_entity.clone()),
                        category: None,
                        as_knowledge: false,
                    });
                }))
                .into_any_element()
        });

        let header = div()
            .id(SharedString::from(format!("sheet-label-{}", def.key)))
            .w_full()
            .when(!def.help.is_empty(), |d| d.tooltip(crate::keys::tip(def.help.clone())))
            .child(card::section_header(def.label(), Some(count), add_btn, count > 0, cx));

        card::section_card(cx)
            .child(header)
            .child(v_flex().w_full().children(rows))
            .into_any_element()
    }

    pub(in crate::sheet) fn render_knowledge_field(&self, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover) = (theme.muted_foreground, theme.list_hover);
        let view_mode = self.is_view_mode();
        let entity = self.meta.id.clone();
        let count = self.knowledge.knowledge.len();

        let render_entry = |id_prefix: &'static str, ix: usize, entry: &KnowledgeEntry, cx: &mut Context<Self>| {
            let color = state_color(entry.state, cx);
            let icon = state_icon(entry.state);
            let fid = entry.fact_id.clone();
            let fid_edit = entry.fact_id.clone();
            let who_edit = entity.clone();
            let row_group = SharedString::from(format!("{id_prefix}-group-{ix}"));
            let mut sub_notes = Vec::new();
            if let Some(belief) = entry.belief.as_deref().filter(|s| !s.is_empty()) {
                sub_notes.push(format!("believes: {belief}"));
            }
            if let Some(note) = entry.note.as_deref().filter(|s| !s.is_empty()) {
                sub_notes.push(note.to_owned());
            }
            let status_pill = h_flex()
                .flex_none()
                .px_2()
                .py(px(1.))
                .rounded(px(999.))
                .bg(color.opacity(0.13))
                .border_1()
                .border_color(color.opacity(0.32))
                .gap_1()
                .items_center()
                .text_size(card::text_xs(cx))
                .font_medium()
                .text_color(color)
                .child(icon)
                .child(entry.state.label());

            let anchor = (!entry.anchor_label.is_empty()).then(|| {
                div()
                    .flex_none()
                    .max_w(card::zpx(180., cx))
                    .truncate()
                    .text_size(card::text_xs(cx))
                    .text_color(muted)
                    .child(entry.anchor_label.clone())
            });

            h_flex()
                .id((id_prefix, ix))
                .group(row_group.clone())
                .w_full()
                .min_w_0()
                .items_center()
                .px_3()
                .py_1p5()
                .when(ix > 0, |el| el.border_t_1().border_color(card::row_divider(cx)))
                .hover(move |s| s.bg(hover.opacity(0.4)))
                .child(
                    h_flex()
                        .min_w(card::zpx(card::KEY_COL_WIDTH, cx))
                        .flex_none()
                        .pr_3()
                        .items_center()
                        .child(status_pill),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(
                            v_flex()
                                .id(SharedString::from(format!("{id_prefix}-open-{ix}")))
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .cursor_pointer()
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(EntitySheetEvent::OpenFact(fid.clone()));
                                }))
                                .child(div().text_size(card::text_sm(cx)).truncate().child(entry.statement.clone()))
                                .when(!sub_notes.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_size(card::text_xs(cx))
                                            .text_color(muted)
                                            .truncate()
                                            .child(sub_notes.join(" · ")),
                                    )
                                }),
                        )
                        .children(anchor)
                        .when(!view_mode, |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .invisible()
                                    .group_hover(row_group, |s| s.visible())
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
                                    ),
                            )
                        }),
                )
        };

        let rows: Vec<_> = self
            .knowledge
            .knowledge
            .iter()
            .enumerate()
            .map(|(ix, entry)| render_entry("sheet-k-entry", ix, entry, cx))
            .collect();

        let add_btn = (!view_mode).then(|| {
            let add_who = entity.clone();
            Button::new("sheet-add-knowledge")
                .debug_selector(|| "sheet-add-knowledge".into())
                .ghost()
                .xsmall()
                .tab_stop(false)
                .icon(IconName::Plus)
                .label("Add / update…")
                .text_color(muted)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(EntitySheetEvent::SetKnowledge { entity: add_who.clone(), fact: None });
                }))
                .into_any_element()
        });

        let header = div()
            .id(SharedString::from(format!("sheet-label-{}", def.key)))
            .w_full()
            .when(!def.help.is_empty(), |d| d.tooltip(crate::keys::tip(def.help.clone())))
            .child(card::section_header(def.label(), Some(count), add_btn, count > 0, cx));

        card::section_card(cx)
            .child(header)
            .child(v_flex().w_full().children(rows))
            .into_any_element()
    }
}
