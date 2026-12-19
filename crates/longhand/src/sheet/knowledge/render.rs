//! Rendering `Facts` (uncategorized / other facts) and `Knowledge` fields on
//! Codex entity sheets.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::KnowledgeEntry;
use crate::sheet::{EntitySheet, EntitySheetEvent};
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

    fn open_other_fact_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Add a fact that doesn't fit the structured fields…")
        });
        let sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_other_fact_draft(window, cx);
            }
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        self.other_fact_draft = Some((input, sub));
        cx.notify();
    }

    fn submit_other_fact_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((input, _)) = &self.other_fact_draft else { return };
        let statement = input.read(cx).value().trim().to_owned();
        if statement.is_empty() {
            return;
        }
        let entity = self.meta.id.clone();
        input.update(cx, |i, cx| i.replace_all(String::new(), window, cx));
        cx.emit(EntitySheetEvent::QuickAddOtherFact { entity, statement });
    }

    fn close_other_fact_draft(&mut self, cx: &mut Context<Self>) {
        self.other_fact_draft = None;
        cx.notify();
    }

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
                        .child(div().flex_1().min_w_0().text_xs().truncate().child(fact.statement.clone())),
                )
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
                )
        });

        let builder_entity = entity.clone();
        let footer = if let Some((input, _)) = &self.other_fact_draft {
            h_flex()
                .gap_1()
                .items_center()
                .p_1p5()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(theme.secondary.opacity(0.4))
                .child(div().flex_1().min_w_0().child(Input::new(input).xsmall()))
                .child(
                    Button::new("sheet-other-fact-submit")
                        .debug_selector(|| "sheet-other-fact-submit".into())
                        .primary()
                        .xsmall()
                        .label("Add")
                        .on_click(cx.listener(|this, _, window, cx| this.submit_other_fact_draft(window, cx))),
                )
                .child(
                    Button::new("sheet-other-fact-cancel")
                        .ghost()
                        .xsmall()
                        .label("Close")
                        .on_click(cx.listener(|this, _, _, cx| this.close_other_fact_draft(cx))),
                )
                .into_any_element()
        } else {
            h_flex()
                .gap_1()
                .child(
                    Button::new("sheet-add-other-fact")
                        .debug_selector(|| "sheet-add-other-fact".into())
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(IconName::Plus)
                        .label("Add fact…")
                        .on_click(cx.listener(|this, _, window, cx| this.open_other_fact_draft(window, cx))),
                )
                .child(
                    Button::new("sheet-new-fact-builder")
                        .debug_selector(|| "sheet-new-fact-builder".into())
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .label("Detailed…")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::OpenFactBuilder {
                                entity: Some(builder_entity.clone()),
                                category: None,
                                as_knowledge: false,
                            });
                        })),
                )
                .into_any_element()
        };

        v_flex()
            .w_full()
            .gap_1()
            .when(self.knowledge.subject_facts.is_empty() && self.other_fact_draft.is_none(), |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .px_1()
                        .child("No other facts yet. Add details that don't fit the structured fields above."),
                )
            })
            .children(rows)
            .child(footer)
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

        let rows: Vec<_> = self
            .knowledge
            .knowledge
            .iter()
            .enumerate()
            .map(|(ix, entry)| render_entry("sheet-k-entry", ix, entry, cx))
            .collect();

        let empty = self.knowledge.knowledge.is_empty();
        let add_who = entity.clone();

        v_flex()
            .w_full()
            .gap_1p5()
            .when(empty, |el| {
                el.child(div().text_xs().text_color(muted).px_1().child("No knowledge recorded yet."))
            })
            .children(rows)
            .child(
                h_flex().gap_1().child(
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
                ),
            )
            .into_any_element()
    }
}
