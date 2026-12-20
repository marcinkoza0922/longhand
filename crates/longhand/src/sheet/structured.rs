//! Viewpoint-projected structured fact section cards (Relationships, Likes &
//! dislikes, Places, Affiliations, etc.) on Codex entity dossiers.
//!
//! Each category renders as a crisp bordered section card with aligned
//! relation-and-target columns, hairline row dividers, and hover-revealed
//! actions.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::FieldDef;
use longhand_core::story::{FactObject, ValidityStatus};

use super::{EntitySheet, EntitySheetEvent, card};

impl EntitySheet {
    pub(super) fn render_structured_facts_field(
        &self,
        def: &FieldDef,
        category: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover, muted_bg, accent, danger, warning, border, link) = (
            theme.muted_foreground,
            theme.list_hover,
            theme.muted,
            theme.accent_foreground,
            theme.danger,
            theme.warning,
            theme.border,
            theme.link,
        );
        let view_mode = self.is_view_mode();
        let entity = self.meta.id.clone();
        let items = self.knowledge.structured_sections.get(category).map(Vec::as_slice).unwrap_or(&[]);

        let rows = items.iter().enumerate().map(|(ix, view)| {
            let fid_edit = view.fact_id.clone();
            let fid_end = view.fact_id.clone();
            let fid_del = view.fact_id.clone();
            let entity_end = entity.clone();
            let is_past = view.validity == ValidityStatus::Past;
            let cat_key = category.to_owned();
            let row_group = SharedString::from(format!("sf-row-group-{cat_key}-{ix}"));

            let mut summary = format!("{} {}", view.relation_label, view.target_display);
            if let Some(q) = &view.qualifier {
                summary.push_str(&format!(" ({q})"));
            }
            let tip = format!("{} — click to edit", view.statement);

            let relation_col = h_flex()
                .w(card::zpx(card::KEY_COL_WIDTH, cx))
                .flex_none()
                .pr_3()
                .items_center()
                .gap_1()
                .when(!view.truth, |el| {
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
                .child(div().min_w_0().text_size(card::text_xs(cx)).font_medium().text_color(muted).truncate().child(view.relation_label.clone()));

            let target_content = h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .min_w_0()
                        .text_size(card::text_sm(cx))
                        .font_medium()
                        .when(view_mode && matches!(view.target, FactObject::Entity(_)), |el| el.text_color(link))
                        .truncate()
                        .child(view.target_display.clone()),
                )
                .when_some(view.quantity.clone(), |el, qty| {
                    el.child(
                        div()
                            .flex_none()
                            .px_1p5()
                            .py(px(1.))
                            .rounded(px(3.))
                            .bg(accent.opacity(0.12))
                            .border_1()
                            .border_color(border.opacity(0.6))
                            .text_size(card::text_micro(cx))
                            .font_medium()
                            .text_color(accent)
                            .child(qty),
                    )
                })
                .when_some(view.qualifier.clone(), |el, q| {
                    el.child(
                        div()
                            .flex_none()
                            .max_w(card::zpx(140., cx))
                            .truncate()
                            .px_1p5()
                            .py(px(1.))
                            .rounded(px(3.))
                            .bg(muted_bg)
                            .border_1()
                            .border_color(border.opacity(0.6))
                            .text_size(card::text_micro(cx))
                            .text_color(muted)
                            .child(q),
                    )
                })
                .when(view.tracked_for_entity, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .px_1p5()
                            .py(px(1.))
                            .rounded(px(3.))
                            .bg(warning.opacity(0.14))
                            .text_size(card::text_micro(cx))
                            .font_medium()
                            .text_color(warning)
                            .child("tracked"),
                    )
                });

            let target_el: AnyElement = if view_mode {
                match &view.target {
                    FactObject::Entity(target_id) => {
                        let tid = target_id.clone();
                        Button::new(SharedString::from(format!("sf-tag-{cat_key}-{ix}")))
                            .debug_selector({
                                let cat_key = cat_key.clone();
                                move || format!("sf-tag-{cat_key}-{ix}")
                            })
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .flex_1()
                            .min_w_0()
                            .px_1()
                            .accessibility_label(summary)
                            .tooltip(format!("Open {} (Ctrl+click to open beside)", view.target_display))
                            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                                let to_side = event.modifiers().secondary(cx) || event.modifiers().shift;
                                cx.emit(EntitySheetEvent::OpenEntity { id: tid.clone(), to_side });
                            }))
                            .child(target_content)
                            .into_any_element()
                    }
                    FactObject::Text(_) => {
                        div().flex_1().min_w_0().px_1().py_0p5().child(target_content).into_any_element()
                    }
                }
            } else {
                Button::new(SharedString::from(format!("sf-tag-{cat_key}-{ix}")))
                    .debug_selector({
                        let cat_key = cat_key.clone();
                        move || format!("sf-tag-{cat_key}-{ix}")
                    })
                    .ghost()
                    .xsmall()
                    .tab_stop(false)
                    .flex_1()
                    .min_w_0()
                    .px_1()
                    .accessibility_label(summary)
                    .tooltip(tip)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(EntitySheetEvent::EditFact(fid_edit.clone()));
                    }))
                    .child(target_content)
                    .into_any_element()
            };

            let open_target = (!view_mode).then(|| match &view.target {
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
            }).flatten();

            let actions = (!view_mode).then(|| {
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap_0p5()
                    .invisible()
                    .group_hover(row_group.clone(), |s| s.visible())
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

            h_flex()
                .id(SharedString::from(format!("sf-row-{cat_key}-{ix}")))
                .group(row_group)
                .w_full()
                .min_w_0()
                .items_center()
                .px_3()
                .py_1()
                .when(ix > 0, |el| el.border_t_1().border_color(card::row_divider(cx)))
                .when(is_past, |el| el.opacity(0.65))
                .when(!view_mode, move |el| el.hover(move |s| s.bg(hover.opacity(0.4))))
                .child(relation_col)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_1()
                        .child(target_el)
                        .when_some(view.span_label.clone(), |el, span| {
                            el.child(div().flex_none().text_size(card::text_xs(cx)).text_color(muted).child(span))
                        })
                        .children(actions),
                )
        });

        let add_btn = (!view_mode).then(|| {
            let cat_add = category.to_owned();
            let cat_click = category.to_owned();
            let add_entity = entity.clone();
            Button::new(SharedString::from(format!("sf-add-{category}")))
                .debug_selector(move || format!("sf-add-{cat_add}"))
                .ghost()
                .xsmall()
                .tab_stop(false)
                .icon(IconName::Plus)
                .label("Add…")
                .text_color(muted)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(EntitySheetEvent::OpenFactBuilder {
                        entity: Some(add_entity.clone()),
                        category: Some(cat_click.clone()),
                        as_knowledge: false,
                    });
                }))
                .into_any_element()
        });

        let header = card::section_header(def.label(), Some(items.len()), add_btn, !items.is_empty(), cx);
        let header = div()
            .id(SharedString::from(format!("sheet-label-{}", def.key)))
            .w_full()
            .when(!def.help.is_empty(), |d| d.tooltip(crate::keys::tip(def.help.clone())))
            .child(header);

        card::section_card(cx)
            .child(header)
            .child(v_flex().w_full().children(rows))
            .into_any_element()
    }
}
