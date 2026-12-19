//! Viewpoint-projected structured fact sections (Relationships, Likes &
//! dislikes, Places, Affiliations, etc.) on Codex entity sheets.
//!
//! Each fact is drawn as a single compacted tag per row that opens the fact
//! modal for editing; **Add…** opens the same modal for creating a new fact.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::{FactObject, ValidityStatus};

use super::{EntitySheet, EntitySheetEvent};

impl EntitySheet {
    pub(super) fn render_structured_facts_field(&self, category: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, hover, secondary, accent, danger, warning) = (
            theme.muted_foreground,
            theme.border,
            theme.list_hover,
            theme.secondary,
            theme.accent_foreground,
            theme.danger,
            theme.warning,
        );
        let entity = self.meta.id.clone();
        let items = self.knowledge.structured_sections.get(category).map(Vec::as_slice).unwrap_or(&[]);

        let rows = items.iter().enumerate().map(|(ix, view)| {
            let fid_edit = view.fact_id.clone();
            let fid_end = view.fact_id.clone();
            let fid_del = view.fact_id.clone();
            let entity_end = entity.clone();
            let is_past = view.validity == ValidityStatus::Past;
            let cat_key = category.to_owned();

            // Compacted tag summary so narrow panes still stay legible.
            let mut summary = format!("{} {}", view.relation_label, view.target_display);
            if let Some(q) = &view.qualifier {
                summary.push_str(&format!(" ({q})"));
            }
            let tip = format!("{} — click to edit", view.statement);

            let tag_content = h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap_1p5()
                .when(!view.truth, |el| el.child(div().flex_none().text_size(px(10.)).text_color(danger).child("FALSE")))
                .child(div().flex_none().text_xs().text_color(muted).child(view.relation_label.clone()))
                .child(div().flex_1().min_w_0().text_xs().font_medium().truncate().child(view.target_display.clone()))
                .when_some(view.quantity.clone(), |el, qty| {
                    el.child(
                        div()
                            .flex_none()
                            .px_1()
                            .rounded(px(3.))
                            .bg(accent.opacity(0.14))
                            .text_size(px(10.))
                            .text_color(accent)
                            .child(qty),
                    )
                })
                .when_some(view.qualifier.clone(), |el, q| {
                    el.child(
                        div()
                            .flex_none()
                            .max_w(px(120.))
                            .truncate()
                            .px_1()
                            .rounded(px(3.))
                            .bg(secondary.opacity(0.6))
                            .text_size(px(10.))
                            .text_color(muted)
                            .child(q),
                    )
                })
                .when_some(view.span_label.clone(), |el, span| {
                    el.child(div().flex_none().text_size(px(10.)).text_color(muted).child(span))
                })
                .when(view.tracked_for_entity, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .px_1()
                            .rounded(px(3.))
                            .bg(warning.opacity(0.14))
                            .text_size(px(10.))
                            .text_color(accent)
                            .child("tracked"),
                    )
                });

            let tag_btn = Button::new(SharedString::from(format!("sf-tag-{cat_key}-{ix}")))
                .debug_selector({
                    let cat_key = cat_key.clone();
                    move || format!("sf-tag-{cat_key}-{ix}")
                })
                .ghost()
                .xsmall()
                .flex_1()
                .min_w_0()
                .px_1p5()
                .accessibility_label(summary)
                .tooltip(tip)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(EntitySheetEvent::EditFact(fid_edit.clone()));
                }))
                .child(tag_content);

            let open_target = match &view.target {
                FactObject::Entity(target_id) => {
                    let tid = target_id.clone();
                    Some(
                        Button::new(SharedString::from(format!("sf-target-{cat_key}-{ix}")))
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::ExternalLink)
                            .tooltip(format!("Open {} (Ctrl+click to open beside)", view.target_display))
                            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                                let to_side = event.modifiers().secondary(cx);
                                cx.emit(EntitySheetEvent::OpenEntity { id: tid.clone(), to_side });
                            })),
                    )
                }
                FactObject::Text(_) => None,
            };

            h_flex()
                .id(SharedString::from(format!("sf-row-{cat_key}-{ix}")))
                .w_full()
                .min_w_0()
                .items_center()
                .gap_0p5()
                .px_1()
                .py_0p5()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .bg(secondary.opacity(0.22))
                .when(is_past, |el| el.opacity(0.65))
                .hover(move |s| s.bg(hover))
                .child(tag_btn)
                .children(open_target)
                .child(
                    Button::new(SharedString::from(format!("sf-end-{cat_key}-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(assets::IconName::CalendarDays)
                        .tooltip("End or change this fact at a story point…")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::EndOrChangeFact {
                                entity: entity_end.clone(),
                                fact: fid_end.clone(),
                            });
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("sf-del-{cat_key}-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .icon(IconName::Close)
                        .tooltip("Delete this fact")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::DeleteFact(fid_del.clone()));
                        })),
                )
        });

        let cat_add = category.to_owned();
        let cat_click = category.to_owned();
        let add_entity = entity.clone();
        let empty_text = match category {
            "relationships" => "No relationships recorded yet.",
            "preferences" => "No likes or dislikes recorded yet.",
            "places" => "No places recorded yet.",
            "affiliations" => "No affiliations recorded yet.",
            "geography" => "No geographic containment or borders recorded yet.",
            "politics" => "No polity or rule links recorded yet.",
            "possessions" => "No carried or stored items recorded yet.",
            _ => "None recorded yet.",
        };

        v_flex()
            .w_full()
            .gap_1()
            .when(items.is_empty(), |el| el.child(div().text_xs().text_color(muted).px_1().child(empty_text)))
            .children(rows)
            .child(
                h_flex().gap_1().child(
                    Button::new(SharedString::from(format!("sf-add-{category}")))
                        .debug_selector(move || format!("sf-add-{cat_add}"))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .label("Add…")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::OpenFactBuilder {
                                entity: Some(add_entity.clone()),
                                category: Some(cat_click.clone()),
                                as_knowledge: false,
                            });
                        })),
                ),
            )
            .into_any_element()
    }
}
