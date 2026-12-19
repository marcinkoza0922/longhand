//! Rendering `Facts` (uncategorized / other facts) and `Knowledge` fields on
//! Codex entity sheets with borderless-at-rest rows and hover-revealed actions.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::FieldDef;

use super::KnowledgeEntry;
use crate::sheet::{EntitySheet, EntitySheetEvent};
use crate::story::colors::{state_color, state_icon};

/// Fixed width for the knowledge status column so fact statements align.
const KNOWLEDGE_STATUS_WIDTH: f32 = 96.;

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
        let entity = self.meta.id.clone();

        let rows = self.knowledge.subject_facts.iter().enumerate().map(|(ix, fact)| {
            let fid = fact.id.clone();
            let fid_remove = fact.id.clone();
            let entity_remove = entity.clone();
            let row_group = SharedString::from(format!("sheet-subject-fact-group-{ix}"));
            let tag = Button::new(("sheet-subject-fact-open", ix))
                .ghost()
                .xsmall()
                .flex_1()
                .min_w_0()
                .px_1()
                .accessibility_label(fact.statement.clone())
                .tooltip(format!("{} — click to edit", fact.statement))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(EntitySheetEvent::EditFact(fid.clone()));
                }))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap_1p5()
                        .items_center()
                        .when(!fact.truth, |el| {
                            el.child(div().flex_none().text_size(px(10.)).font_medium().text_color(danger).child("FALSE"))
                        })
                        .child(div().flex_1().min_w_0().text_sm().truncate().child(fact.statement.clone())),
                );
            h_flex()
                .id(("sheet-subject-fact", ix))
                .group(row_group.clone())
                .w_full()
                .min_w_0()
                .ml(px(-4.))
                .items_center()
                .gap_0p5()
                .px_1()
                .py_0p5()
                .rounded(px(4.))
                .hover(move |s| s.bg(hover.opacity(0.65)))
                .child(tag)
                .child(
                    div()
                        .flex_none()
                        .invisible()
                        .group_hover(row_group, |s| s.visible())
                        .child(
                            Button::new(("sheet-subject-fact-remove", ix))
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Close)
                                .tooltip("Remove fact")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(EntitySheetEvent::RemoveSubjectFact {
                                        entity: entity_remove.clone(),
                                        fact: fid_remove.clone(),
                                    });
                                })),
                        ),
                )
        });

        let add_entity = entity.clone();
        let label = div()
            .id(SharedString::from(format!("sheet-label-{}", def.key)))
            .text_xs()
            .font_medium()
            .text_color(muted)
            .when(!def.help.is_empty(), |d| d.tooltip(crate::keys::tip(def.help.clone())))
            .child(def.label());
        let add_btn = Button::new("sheet-add-other-fact")
            .debug_selector(|| "sheet-add-other-fact".into())
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .label("Add…")
            .text_color(muted)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(EntitySheetEvent::OpenFactBuilder {
                    entity: Some(add_entity.clone()),
                    category: None,
                    as_knowledge: false,
                });
            }));

        v_flex()
            .w_full()
            .gap_0p5()
            .child(h_flex().w_full().items_center().justify_between().gap_2().child(label).child(add_btn))
            .children(rows)
            .into_any_element()
    }

    pub(in crate::sheet) fn render_knowledge_field(&self, def: &FieldDef, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover) = (theme.muted_foreground, theme.list_hover);
        let entity = self.meta.id.clone();

        let render_entry = |id_prefix: &'static str, ix: usize, entry: &KnowledgeEntry, cx: &mut Context<Self>| {
            let color = state_color(entry.state, cx);
            let icon = state_icon(entry.state);
            let fid = entry.fact_id.clone();
            let fid_edit = entry.fact_id.clone();
            let who_edit = entity.clone();
            let row_group = SharedString::from(format!("{id_prefix}-group-{ix}"));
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
                .group(row_group.clone())
                .w_full()
                .min_w_0()
                .ml(px(-4.))
                .items_start()
                .gap_2()
                .px_1()
                .py_1()
                .rounded(px(4.))
                .hover(move |s| s.bg(hover.opacity(0.65)))
                .child(
                    h_flex()
                        .w(px(KNOWLEDGE_STATUS_WIDTH))
                        .flex_none()
                        .pt(px(1.))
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
                        .child(div().text_sm().truncate().child(entry.statement.clone()))
                        .when(!details.is_empty(), |el| {
                            el.child(div().text_xs().text_color(muted).truncate().child(details.join(" · ")))
                        }),
                )
                .child(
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
        };

        let rows: Vec<_> = self
            .knowledge
            .knowledge
            .iter()
            .enumerate()
            .map(|(ix, entry)| render_entry("sheet-k-entry", ix, entry, cx))
            .collect();

        let add_who = entity.clone();
        let label = div()
            .id(SharedString::from(format!("sheet-label-{}", def.key)))
            .text_xs()
            .font_medium()
            .text_color(muted)
            .when(!def.help.is_empty(), |d| d.tooltip(crate::keys::tip(def.help.clone())))
            .child(def.label());
        let add_btn = Button::new("sheet-add-knowledge")
            .debug_selector(|| "sheet-add-knowledge".into())
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .label("Add / update…")
            .text_color(muted)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(EntitySheetEvent::SetKnowledge { entity: add_who.clone(), fact: None });
            }));

        v_flex()
            .w_full()
            .gap_0p5()
            .child(h_flex().w_full().items_center().justify_between().gap_2().child(label).child(add_btn))
            .children(rows)
            .into_any_element()
    }
}
