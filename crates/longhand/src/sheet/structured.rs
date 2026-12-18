//! Viewpoint-projected structured fact sections (Relationships, Likes &
//! dislikes, Places & affiliations, etc.) and inline quick-add controls on
//! Codex entity sheets.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{FactObject, TargetMode, ValidityStatus};

use super::knowledge::QuickPredicate;
use super::{Choice, ChoiceState, EntitySheet, EntitySheetEvent, choice_state};

/// Inline quick-add form expanded inside one categorized `Facts` section.
pub(super) struct InlineFactDraft {
    pub(super) category: String,
    predicate: Entity<ChoiceState>,
    entity_target: Entity<ChoiceState>,
    text_target: Entity<InputState>,
    qualifier: Entity<InputState>,
    /// For `EntityOrText` predicates: whether the writer toggled entity-picker mode.
    pick_entity: bool,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EntitySheet {
    pub(super) fn open_inline_fact_add(&mut self, category: String, window: &mut Window, cx: &mut Context<Self>) {
        let preds = self.knowledge.predicates_by_category.get(&category).cloned().unwrap_or_default();
        if preds.is_empty() {
            cx.emit(EntitySheetEvent::OpenFactBuilder {
                entity: Some(self.meta.id.clone()),
                category: Some(category),
                as_knowledge: false,
            });
            return;
        }
        let pred_choices: Vec<Choice> =
            preds.iter().map(|p| Choice::new(p.label.clone(), Some(p.id.to_string()))).collect();
        let default_pred = preds.first().map(|p| p.id.to_string());
        let first_mode = preds.first().map_or(TargetMode::EntityOrText, |p| p.target_mode);
        let predicate = choice_state(pred_choices, default_pred, window, cx);

        let entity_choices = self.entity_choices_for_predicate(preds.first());
        let entity_target = choice_state(entity_choices, None, window, cx);

        let text_target = cx.new(|cx| InputState::new(window, cx).placeholder("Value (e.g. Burgers)"));
        let qualifier = cx.new(|cx| InputState::new(window, cx).placeholder("Qualifier (optional)"));

        let cat_for_sub = category.clone();
        let mut subscriptions = vec![
            cx.subscribe_in(&predicate, window, move |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
                this.inline_fact_predicate_changed(&cat_for_sub, window, cx);
            }),
            cx.subscribe(&entity_target, |this, _, _: &SelectEvent<Vec<Choice>>, cx| {
                if let Some(draft) = &mut this.quick_fact {
                    draft.error = None;
                    cx.notify();
                }
            }),
            cx.subscribe_in(&text_target, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if let Some(draft) = &mut this.quick_fact {
                        draft.error = None;
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => this.submit_inline_fact(window, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            }),
            cx.subscribe_in(&qualifier, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.submit_inline_fact(window, cx),
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {}
            }),
        ];
        // Clear any leftover subscriptions cleanly by moving into the draft.
        let pick_entity = first_mode == TargetMode::EntityOnly;
        if !pick_entity {
            text_target.update(cx, |input, cx| input.focus(window, cx));
        }
        subscriptions.shrink_to_fit();
        self.quick_fact = Some(InlineFactDraft {
            category,
            predicate,
            entity_target,
            text_target,
            qualifier,
            pick_entity,
            error: None,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn entity_choices_for_predicate(&self, pred: Option<&QuickPredicate>) -> Vec<Choice> {
        let mut out = vec![Choice::new("Choose entry…", None)];
        let self_id = &self.meta.id;
        let preferred = pred.map(|p| p.target_types.as_slice()).unwrap_or(&[]);
        // Preferred entity types first, then all other Codex entries.
        let mut primary = Vec::new();
        let mut secondary = Vec::new();
        for ent in &self.knowledge.target_entities {
            if &ent.id == self_id {
                continue;
            }
            let choice = Choice::new(format!("{} · {}", ent.name, ent.type_name), Some(ent.id.to_string()));
            if preferred.is_empty() || preferred.iter().any(|t| t == &ent.kind || ent.ancestors.contains(t)) {
                primary.push(choice);
            } else {
                secondary.push(choice);
            }
        }
        out.extend(primary);
        out.extend(secondary);
        out
    }

    fn inline_fact_predicate_changed(&mut self, category: &str, window: &mut Window, cx: &mut Context<Self>) {
        let selected_id = self
            .quick_fact
            .as_ref()
            .and_then(|d| d.predicate.read(cx).selected_value().cloned().flatten());
        let pred = selected_id.as_deref().and_then(|id| {
            self.knowledge
                .predicates_by_category
                .get(category)?
                .iter()
                .find(|p| p.id.as_str() == id)
                .cloned()
        });
        let choices = self.entity_choices_for_predicate(pred.as_ref());
        let new_entity_target = choice_state(choices, None, window, cx);
        let sub = cx.subscribe(&new_entity_target, |this, _, _: &SelectEvent<Vec<Choice>>, cx| {
            if let Some(draft) = &mut this.quick_fact {
                draft.error = None;
                cx.notify();
            }
        });
        if let Some(draft) = &mut self.quick_fact {
            let mode = pred.as_ref().map_or(TargetMode::EntityOrText, |p| p.target_mode);
            draft.pick_entity = match mode {
                TargetMode::EntityOnly => true,
                TargetMode::TextOnly => false,
                TargetMode::EntityOrText => draft.pick_entity,
            };
            draft.entity_target = new_entity_target;
            draft._subscriptions.push(sub);
            draft.error = None;
        }
        cx.notify();
    }

    fn submit_inline_fact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &self.quick_fact else { return };
        let Some(pred_str) = draft.predicate.read(cx).selected_value().cloned().flatten() else {
            return;
        };
        let Ok(predicate) = Slug::new(&pred_str) else { return };
        let mode = self
            .knowledge
            .predicates_by_category
            .get(&draft.category)
            .and_then(|list| list.iter().find(|p| p.id == predicate))
            .map_or(TargetMode::EntityOrText, |p| p.target_mode);
        let use_entity = mode == TargetMode::EntityOnly || (mode == TargetMode::EntityOrText && draft.pick_entity);
        let object = if use_entity {
            let picked = draft.entity_target.read(cx).selected_value().cloned().flatten();
            let Some(slug) = picked.and_then(|s| Slug::new(s).ok()) else {
                if let Some(d) = &mut self.quick_fact {
                    d.error = Some("Choose a Codex entry.".into());
                    cx.notify();
                }
                return;
            };
            FactObject::Entity(slug)
        } else {
            let text = draft.text_target.read(cx).value().trim().to_owned();
            if text.is_empty() {
                if let Some(d) = &mut self.quick_fact {
                    d.error = Some("Enter a value.".into());
                    cx.notify();
                }
                return;
            }
            FactObject::Text(text)
        };
        let qualifier = {
            let q = draft.qualifier.read(cx).value().trim().to_owned();
            (!q.is_empty()).then_some(q)
        };
        // Clear inputs so the writer can keep adding quickly without reopening.
        draft.text_target.update(cx, |input, cx| input.set_value("", window, cx));
        draft.qualifier.update(cx, |input, cx| input.set_value("", window, cx));
        if let Some(d) = &mut self.quick_fact {
            d.error = None;
        }
        cx.emit(EntitySheetEvent::QuickAddStructuredFact {
            subject: self.meta.id.clone(),
            predicate,
            object,
            qualifier,
        });
        cx.notify();
    }

    pub(super) fn render_structured_facts_field(&self, category: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, hover, secondary, accent) =
            (theme.muted_foreground, theme.border, theme.list_hover, theme.secondary, theme.accent_foreground);
        let entity = self.meta.id.clone();
        let items = self.knowledge.structured_sections.get(category).map(Vec::as_slice).unwrap_or(&[]);

        let rows = items.iter().enumerate().map(|(ix, view)| {
            let fid_open = view.fact_id.clone();
            let fid_end = view.fact_id.clone();
            let fid_del = view.fact_id.clone();
            let entity_end = entity.clone();
            let is_past = view.validity == ValidityStatus::Past;
            let cat_key = category.to_owned();

            let target_el: AnyElement = match &view.target {
                FactObject::Entity(target_id) => {
                    let tid = target_id.clone();
                    Button::new(SharedString::from(format!("sf-target-{cat_key}-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .label(view.target_display.clone())
                        .tooltip("Open Codex entry (Ctrl+click to open beside)")
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                            let to_side = event.modifiers().secondary(cx);
                            cx.emit(EntitySheetEvent::OpenEntity { id: tid.clone(), to_side });
                        }))
                        .into_any_element()
                }
                FactObject::Text(text) => div().text_xs().font_medium().truncate().child(text.clone()).into_any_element(),
            };

            h_flex()
                .id(SharedString::from(format!("sf-row-{cat_key}-{ix}")))
                .items_center()
                .gap_1p5()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .when(is_past, |el| el.opacity(0.65))
                .hover(move |s| s.bg(hover))
                .when(!view.truth, |el| {
                    el.child(div().text_size(px(10.)).text_color(theme.danger).child("FALSE"))
                })
                .child(
                    Button::new(SharedString::from(format!("sf-rel-{cat_key}-{ix}")))
                        .ghost()
                        .xsmall()
                        .tab_stop(false)
                        .text_color(muted)
                        .label(view.relation_label.clone())
                        .tooltip(format!("Open fact: {}", view.statement))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(EntitySheetEvent::OpenFact(fid_open.clone()));
                        })),
                )
                .child(target_el)
                .when_some(view.quantity.clone(), |el, qty| {
                    el.child(
                        div()
                            .px_1p5()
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
                            .px_1p5()
                            .rounded(px(3.))
                            .bg(secondary.opacity(0.6))
                            .text_size(px(10.))
                            .text_color(muted)
                            .child(q),
                    )
                })
                .when_some(view.span_label.clone(), |el, span| {
                    el.child(div().text_size(px(10.)).text_color(muted).child(span))
                })
                .when(view.tracked_for_entity, |el| {
                    el.child(
                        div()
                            .px_1()
                            .rounded(px(3.))
                            .bg(theme.warning.opacity(0.14))
                            .text_size(px(10.))
                            .text_color(accent)
                            .child("tracked"),
                    )
                })
                .child(div().flex_1())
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

        let inline_form = self.quick_fact.as_ref().filter(|d| d.category == category).map(|draft| {
            let selected_pred = draft.predicate.read(cx).selected_value().cloned().flatten();
            let mode = selected_pred
                .as_deref()
                .and_then(|id| {
                    self.knowledge.predicates_by_category.get(category)?.iter().find(|p| p.id.as_str() == id)
                })
                .map_or(TargetMode::EntityOrText, |p| p.target_mode);
            let show_entity = mode == TargetMode::EntityOnly || (mode == TargetMode::EntityOrText && draft.pick_entity);
            let can_toggle = mode == TargetMode::EntityOrText;
            let toggle_label = if draft.pick_entity { "Text" } else { "Entry" };

            v_flex()
                .gap_1()
                .p_1p5()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(secondary.opacity(0.25))
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(div().w(px(140.)).flex_none().child(Select::new(&draft.predicate).small()))
                        .child(if show_entity {
                            div().flex_1().min_w_0().child(Select::new(&draft.entity_target).small()).into_any_element()
                        } else {
                            div().flex_1().min_w_0().child(Input::new(&draft.text_target).small()).into_any_element()
                        })
                        .when(can_toggle, |el| {
                            el.child(
                                Button::new(SharedString::from(format!("sf-toggle-{category}")))
                                    .ghost()
                                    .xsmall()
                                    .tab_stop(false)
                                    .label(toggle_label)
                                    .tooltip("Switch between typing text and linking a Codex entry")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(d) = &mut this.quick_fact {
                                            d.pick_entity = !d.pick_entity;
                                            d.error = None;
                                            cx.notify();
                                        }
                                    })),
                            )
                        })
                        .child(div().w(px(130.)).flex_none().child(Input::new(&draft.qualifier).small()))
                        .child(
                            Button::new(SharedString::from(format!("sf-submit-{category}")))
                                .primary()
                                .xsmall()
                                .label("Add")
                                .on_click(cx.listener(|this, _, window, cx| this.submit_inline_fact(window, cx))),
                        )
                        .child(
                            Button::new(SharedString::from(format!("sf-cancel-{category}")))
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Close)
                                .tooltip("Close")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.quick_fact = None;
                                    cx.notify();
                                })),
                        ),
                )
                .when_some(draft.error.clone(), |el, err| {
                    el.child(div().text_xs().text_color(theme.danger).child(err))
                })
        });

        let cat_add = category.to_owned();
        let cat_builder = category.to_owned();
        let builder_entity = entity.clone();
        let empty_text = match category {
            "relationships" => "No relationships recorded yet.",
            "preferences" => "No likes or dislikes recorded yet.",
            "affiliations" => "No places or affiliations recorded yet.",
            "geography" => "No geographic containment or borders recorded yet.",
            "politics" => "No polity or rule links recorded yet.",
            "possessions" => "No carried or stored items recorded yet.",
            _ => "None recorded yet.",
        };
        let is_open = self.quick_fact.as_ref().is_some_and(|d| d.category == category);

        v_flex()
            .w_full()
            .gap_1()
            .when(items.is_empty() && !is_open, |el| {
                el.child(div().text_xs().text_color(muted).px_1().child(empty_text))
            })
            .children(rows)
            .children(inline_form)
            .child(
                h_flex()
                    .gap_1()
                    .when(!is_open, |el| {
                        el.child(
                            Button::new(SharedString::from(format!("sf-quick-add-{category}")))
                                .debug_selector(move || format!("sf-quick-add-{cat_add}"))
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Plus)
                                .label("Add…")
                                .on_click(cx.listener({
                                    let cat = category.to_owned();
                                    move |this, _, window, cx| this.open_inline_fact_add(cat.clone(), window, cx)
                                })),
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!("sf-detailed-{category}")))
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .label("Detailed…")
                            .tooltip("Open the full structured fact builder (with time spans and secrets)")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(EntitySheetEvent::OpenFactBuilder {
                                    entity: Some(builder_entity.clone()),
                                    category: Some(cat_builder.clone()),
                                    as_knowledge: false,
                                });
                            })),
                    ),
            )
            .into_any_element()
    }
}
