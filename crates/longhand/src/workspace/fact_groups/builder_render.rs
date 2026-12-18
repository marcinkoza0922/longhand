//! Visual rendering for [`super::FactBuilderView`]: shape tabs, Subject–
//! Predicate–Target slot card, custom predicate mini-form, live viewpoint
//! preview, and optional active time span.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::{FactObject, TargetMode, category_label, compound_fact_hint};

use super::{AnchorControls, FactBuilderView};
use crate::sheet::{form_row, tab_moves_focus};

impl Render for FactBuilderView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, secondary, accent, warning, danger) = (
            theme.muted_foreground,
            theme.border,
            theme.secondary,
            theme.accent_foreground,
            theme.warning,
            theme.danger,
        );

        // Shape mode tabs: categories + Freeform.
        let mut tab_row = h_flex().flex_wrap().gap_1();
        for (cat_key, cat_label) in &self.categories {
            let active = self.mode.as_deref() == Some(cat_key.as_str());
            let key_click = cat_key.clone();
            let mut btn = Button::new(SharedString::from(format!("fb-tab-{cat_key}")))
                .xsmall()
                .label(cat_label.clone())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_mode(Some(key_click.clone()), window, cx);
                }));
            btn = if active { btn.primary() } else { btn.outline() };
            tab_row = tab_row.child(btn);
        }
        let freeform_active = self.mode.is_none();
        let mut freeform_btn = Button::new("fb-tab-freeform")
            .debug_selector(|| "fb-tab-freeform".into())
            .xsmall()
            .label("Freeform")
            .on_click(cx.listener(|this, _, window, cx| this.set_mode(None, window, cx)));
        freeform_btn = if freeform_active { freeform_btn.primary() } else { freeform_btn.outline() };
        tab_row = tab_row.child(freeform_btn);

        let body: AnyElement = if self.mode.is_some() {
            self.render_structured_body(muted, border, secondary, accent, cx)
        } else {
            let text = self.freeform.read(cx).value().to_string();
            let hint = compound_fact_hint(&text);
            v_flex()
                .gap_2()
                .child(
                    form_row("Statement", cx)
                        .child(div().flex_1().min_w_0().child(Input::new(&self.freeform).small())),
                )
                .when_some(hint, |el, msg| el.child(div().text_xs().text_color(warning).child(msg)))
                .into_any_element()
        };

        let span_section = v_flex()
            .gap_1p5()
            .child(
                h_flex().items_center().gap_2().child(
                    Checkbox::new("fb-show-span")
                        .checked(self.show_span)
                        .label("Limit when this fact is true in the story (active span)")
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            this.show_span = *on;
                            cx.notify();
                        })),
                ),
            )
            .when(self.show_span, |el| {
                el.child(
                    v_flex()
                        .gap_1p5()
                        .p_2()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(border)
                        .bg(secondary.opacity(0.2))
                        .child(render_anchor_row("Active from", &self.from_anchor, cx))
                        .child(render_anchor_row("Active until", &self.until_anchor, cx)),
                )
            });

        let truth_row = Checkbox::new("fb-truth")
            .checked(self.truth)
            .label("True in the story (uncheck for false rumours or lies)")
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.truth = *on;
                cx.notify();
            }));

        let form = v_flex()
            .w_full()
            .gap_3()
            .child(tab_row)
            .child(body)
            .child(span_section)
            .child(truth_row)
            .when_some(self.error.clone(), |el, err| {
                el.child(
                    div()
                        .px_2p5()
                        .py_1p5()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(danger)
                        .text_xs()
                        .text_color(danger)
                        .child(err),
                )
            });

        tab_moves_focus(div().id("fact-builder-view").child(form))
    }
}

impl FactBuilderView {
    fn render_structured_body(
        &self,
        muted: Hsla,
        border: Hsla,
        secondary: Hsla,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pred = self.selected_predicate(cx);
        let mode = pred.as_ref().map_or(TargetMode::EntityOrText, |p| p.target_mode);
        let show_entity = mode == TargetMode::EntityOnly || (mode == TargetMode::EntityOrText && self.pick_entity);
        let can_toggle = mode == TargetMode::EntityOrText;
        let toggle_label = if self.pick_entity { "Use text" } else { "Link entry" };

        // Visual triple slot card: [ Subject ] → [ Relation ] → [ Target ]
        let triple_card = v_flex()
            .gap_2()
            .p_2p5()
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .bg(secondary.opacity(0.22))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(div().text_size(px(10.)).text_color(muted).child("Subject"))
                            .child(Select::new(&self.subject).small()),
                    )
                    .child(div().pt_3().text_xs().text_color(muted).child("→"))
                    .child(
                        v_flex()
                            .w(px(155.))
                            .flex_none()
                            .gap_0p5()
                            .child(div().text_size(px(10.)).text_color(muted).child("Relation"))
                            .child(Select::new(&self.predicate).small()),
                    )
                    .child(div().pt_3().text_xs().text_color(muted).child("→"))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(10.)).text_color(muted).child("Target"))
                                    .when(can_toggle, |el| {
                                        el.child(
                                            Button::new("fb-toggle-target")
                                                .ghost()
                                                .xsmall()
                                                .tab_stop(false)
                                                .label(toggle_label)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.pick_entity = !this.pick_entity;
                                                    this.error = None;
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            )
                            .child(if show_entity {
                                Select::new(&self.target_entity).small().into_any_element()
                            } else {
                                Input::new(&self.target_text).small().into_any_element()
                            }),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(muted).child("Qualifier"))
                    .child(div().flex_1().min_w_0().child(Input::new(&self.qualifier).small()))
                    .child(
                        Button::new("fb-new-custom-pred")
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Plus)
                            .label("Custom relation…")
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.custom_pred.is_some() {
                                    this.custom_pred = None;
                                    cx.notify();
                                } else {
                                    this.open_custom_pred_form(window, cx);
                                }
                            })),
                    ),
            );

        let custom_pred_form = self.custom_pred.as_ref().map(|draft| {
            v_flex()
                .gap_1p5()
                .p_2()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .child(div().text_xs().font_semibold().child("New project relation"))
                .child(form_row("Label", cx).child(div().flex_1().min_w_0().child(Input::new(&draft.label).small())))
                .when(!draft.symmetric, |el| {
                    el.child(
                        form_row("Inverse label", cx)
                            .child(div().flex_1().min_w_0().child(Input::new(&draft.inverse).small())),
                    )
                })
                .child(
                    form_row("Third-person", cx)
                        .child(div().flex_1().min_w_0().child(Input::new(&draft.third_person).small())),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .child(
                            Checkbox::new("fb-cpred-sym")
                                .checked(draft.symmetric)
                                .label("Mutual / symmetric")
                                .on_click(cx.listener(|this, on: &bool, _, cx| {
                                    if let Some(d) = &mut this.custom_pred {
                                        d.symmetric = *on;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            Checkbox::new("fb-cpred-ent")
                                .checked(draft.entity_only)
                                .label("Codex entries only")
                                .on_click(cx.listener(|this, on: &bool, _, cx| {
                                    if let Some(d) = &mut this.custom_pred {
                                        d.entity_only = *on;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new("fb-cpred-save")
                                .primary()
                                .xsmall()
                                .label("Save relation")
                                .on_click(cx.listener(|this, _, window, cx| this.save_custom_pred(window, cx))),
                        ),
                )
        });

        // Live viewpoint preview box.
        let preview = self.render_viewpoint_preview(muted, border, secondary, accent, cx);

        // Participant awareness checkboxes (for secrets like secret parentage).
        let structure = self.current_structure(cx);
        let subj_name = structure
            .as_ref()
            .and_then(|s| self.entities.iter().find(|e| e.id == s.subject))
            .map(|e| e.name.clone());
        let obj_name = structure
            .as_ref()
            .and_then(|s| s.object.entity())
            .and_then(|id| self.entities.iter().find(|e| &e.id == id))
            .map(|e| e.name.clone());
        let awareness_row = (subj_name.is_some() || obj_name.is_some()).then(|| {
            h_flex()
                .flex_wrap()
                .gap_3()
                .when_some(subj_name, |el, name| {
                    el.child(
                        Checkbox::new("fb-track-subj")
                            .checked(self.track_subject)
                            .label(format!("Secret from {name} (starts unaware)"))
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.track_subject = *on;
                                cx.notify();
                            })),
                    )
                })
                .when_some(obj_name, |el, name| {
                    el.child(
                        Checkbox::new("fb-track-obj")
                            .checked(self.track_object)
                            .label(format!("Secret from {name} (starts unaware)"))
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.track_object = *on;
                                cx.notify();
                            })),
                    )
                })
        });

        v_flex()
            .gap_2()
            .child(triple_card)
            .children(custom_pred_form)
            .child(preview)
            .child(
                form_row("Custom phrasing", cx)
                    .child(div().flex_1().min_w_0().child(Input::new(&self.custom_phrasing).small())),
            )
            .children(awareness_row)
            .into_any_element()
    }

    fn render_viewpoint_preview(
        &self,
        muted: Hsla,
        border: Hsla,
        secondary: Hsla,
        accent: Hsla,
        cx: &App,
    ) -> AnyElement {
        let Some(structure) = self.current_structure(cx) else {
            return div()
                .px_2p5()
                .py_1p5()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child("Fill in Subject, Relation, and Target above to preview how this fact reads from each viewpoint.")
                .into_any_element();
        };
        let pred = self.selected_predicate(cx);
        let subj_name = self
            .entities
            .iter()
            .find(|e| e.id == structure.subject)
            .map_or_else(|| structure.subject.to_string(), |e| e.name.clone());
        let obj_display = match &structure.object {
            FactObject::Entity(id) => {
                self.entities.iter().find(|e| &e.id == id).map_or_else(|| id.to_string(), |e| e.name.clone())
            }
            FactObject::Text(t) => t.clone(),
        };
        let cat_name = pred.as_ref().map_or_else(|| "Facts".to_owned(), |p| category_label(&p.category));
        let subj_rel = pred.as_ref().map_or_else(|| structure.predicate.to_string(), |p| p.label.clone());
        let obj_rel = pred.as_ref().map_or_else(|| structure.predicate.to_string(), |p| p.object_label().to_owned());
        let qual_suffix = structure.qualifier.as_deref().map_or_else(String::new, |q| format!(" ({q})"));
        let custom = self.custom_phrasing.read(cx).value().trim().to_owned();
        let third_person = if !custom.is_empty() {
            custom
        } else {
            self.auto_statement(cx).unwrap_or_default()
        };

        let mut card = v_flex()
            .gap_1()
            .px_2p5()
            .py_2()
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .bg(secondary.opacity(0.14))
            .child(div().text_size(px(10.)).font_semibold().text_color(muted).child("HOW THIS READS BY VIEWPOINT"))
            .child(
                h_flex()
                    .gap_1p5()
                    .text_xs()
                    .child(div().text_color(muted).child(format!("On {subj_name} ({cat_name}):")))
                    .child(div().font_medium().child(format!("{subj_rel} {obj_display}{qual_suffix}"))),
            );
        if matches!(structure.object, FactObject::Entity(_)) {
            card = card.child(
                h_flex()
                    .gap_1p5()
                    .text_xs()
                    .child(div().text_color(muted).child(format!("On {obj_display} ({cat_name}):")))
                    .child(div().font_medium().child(format!("{obj_rel} {subj_name}{qual_suffix}"))),
            );
        }
        card.child(
            h_flex()
                .gap_1p5()
                .text_xs()
                .child(div().text_color(muted).child("Elsewhere / Knowledge:"))
                .child(div().font_medium().text_color(accent).child(format!("“{third_person}”"))),
        )
        .into_any_element()
    }
}

fn render_anchor_row(label: &'static str, controls: &AnchorControls, cx: &App) -> AnyElement {
    let kind = controls.kind.read(cx).selected_value().and_then(Option::as_deref).unwrap_or("none");
    let mut row = h_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_1p5()
        .child(div().w(px(155.)).flex_none().child(Select::new(&controls.kind).small()));
    match kind {
        "scene" => row = row.child(div().flex_1().min_w_0().child(Select::new(&controls.scene).small())),
        "event" => row = row.child(div().flex_1().min_w_0().child(Select::new(&controls.event).small())),
        "date" => {
            row = row
                .child(div().flex_1().min_w_0().child(Input::new(&controls.date).small()))
                .child(div().w(px(130.)).flex_none().child(Select::new(&controls.calendar).small()));
        }
        _ => {}
    }
    form_row(label, cx).child(row).into_any_element()
}
