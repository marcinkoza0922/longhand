//! Modal dialog for ending or transitioning a time-bounded fact at a story
//! point (e.g. moving from one location to another, or friends becoming
//! enemies — stored cleanly as two separate facts with complementary spans).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::Input;
use gpui_kit::component::input::InputState;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{Event, Fact, FactObject, FactSpan, FactStructure, SpanAnchor, TargetMode};

use super::Workspace;
use crate::sheet::{Choice, choice_state, form_row};

impl Workspace {
    /// Open a dialog to end `fact_id` at a story point and optionally start a
    /// replacement fact from that same point.
    pub(in crate::workspace) fn open_end_or_change_fact_dialog(
        &mut self,
        entity: Slug,
        fact_id: Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fact) = self.project.record::<Fact>(&fact_id).cloned() else { return };
        let Some(orig_struct) = fact.structure.clone() else { return };
        let cat = self
            .project
            .predicates()
            .get(&orig_struct.predicate)
            .map_or_else(|| longhand_core::story::CAT_RELATIONSHIPS.to_owned(), |p| p.category.clone());

        let anchor_kinds = vec![
            Choice::new("At a scene", Some("scene".into())),
            Choice::new("At an event", Some("event".into())),
            Choice::new("On a date", Some("date".into())),
        ];
        let kind_sel = choice_state(anchor_kinds, Some("scene".into()), window, cx);
        let scene_choices: Vec<Choice> = self
            .project
            .reading_order()
            .into_iter()
            .filter_map(|id| self.project.document(&id).map(|s| Choice::new(s.meta().title.clone(), Some(id.to_string()))))
            .collect();
        let default_scene = scene_choices.first().and_then(|c| c.value.clone());
        let scene_sel = choice_state(scene_choices, default_scene, window, cx);
        let mut event_choices: Vec<Choice> = self
            .project
            .records::<Event>()
            .values()
            .map(|e| Choice::new(e.title.clone(), Some(e.id.to_string())))
            .collect();
        event_choices.sort_by_key(|c| c.label.to_lowercase());
        let default_event = event_choices.first().and_then(|c| c.value.clone());
        let event_sel = choice_state(event_choices, default_event, window, cx);
        let date_input = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. 1420-03-15"));
        let cal_sel = self.project.calendars().show_calendar_choice(None).then(|| {
            let cal_choices: Vec<Choice> = self
                .project
                .calendars()
                .date_calendar_options(None)
                .into_iter()
                .map(|(id, cal)| Choice::new(cal.name.clone(), Some(id.to_string())))
                .collect();
            choice_state(cal_choices, Some(self.project.calendars().preferred_date_calendar().to_string()), window, cx)
        });

        let preds = self.project.predicates().in_category(&cat);
        let pred_choices: Vec<Choice> =
            preds.iter().map(|p| Choice::new(p.label.clone(), Some(p.id.to_string()))).collect();
        let pred_sel = choice_state(pred_choices, Some(orig_struct.predicate.to_string()), window, cx);

        let mut ent_choices: Vec<(String, String)> = self
            .project
            .entities()
            .filter(|(id, _)| *id != &entity)
            .map(|(id, e)| (id.to_string(), e.meta().name.clone()))
            .collect();
        ent_choices.sort_by_key(|(_, n)| n.to_lowercase());
        let target_entity_choices: Vec<Choice> = std::iter::once(Choice::new("Choose entry…", None))
            .chain(ent_choices.into_iter().map(|(id, name)| Choice::new(name, Some(id))))
            .collect();
        let init_target_ent = orig_struct.object.entity().map(Slug::to_string);
        let target_ent_sel = choice_state(target_entity_choices, init_target_ent, window, cx);
        let target_text = cx.new(|cx| InputState::new(window, cx).placeholder("New value"));
        let qualifier = cx.new(|cx| InputState::new(window, cx).placeholder("Qualifier (optional)"));

        let replace = Rc::new(RefCell::new(false));
        let error: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
        let this = cx.entity().downgrade();
        let statement = fact.statement.clone();
        let subject_id = orig_struct.subject.clone();

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let (muted, border, danger) = (theme.muted_foreground, theme.border, theme.danger);
            let kind = kind_sel.read(cx).selected_value().and_then(Option::as_deref).unwrap_or("scene");
            let is_replace = *replace.borrow();
            let sel_pred_id = pred_sel.read(cx).selected_value().cloned().flatten();
            let pred_mode = this
                .upgrade()
                .and_then(|ws| {
                    let id = sel_pred_id.as_deref().and_then(|s| Slug::new(s).ok())?;
                    ws.read(cx).project.predicates().get(&id).map(|p| p.target_mode)
                })
                .unwrap_or(TargetMode::EntityOrText);
            let use_entity_target =
                pred_mode == TargetMode::EntityOnly || matches!(orig_struct.object, FactObject::Entity(_));
            let err_msg = error.borrow().clone();

            let rep_click = replace.clone();
            let (this_ok, err_ok, rep_ok) = (this.clone(), error.clone(), replace.clone());
            let (kind_ok, scene_ok, event_ok, date_ok, cal_ok) =
                (kind_sel.clone(), scene_sel.clone(), event_sel.clone(), date_input.clone(), cal_sel.clone());
            let (pred_ok, tent_ok, ttext_ok, qual_ok) =
                (pred_sel.clone(), target_ent_sel.clone(), target_text.clone(), qualifier.clone());
            let (fid_ok, subj_ok) = (fact_id.clone(), subject_id.clone());

            dialog
                .title("End or change fact")
                .w(px(500.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .px_2()
                                .py_1p5()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(border)
                                .text_xs()
                                .child(statement.clone()),
                        )
                        .child(
                            form_row("Ends", cx).child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(div().w(px(140.)).flex_none().child(Select::new(&kind_sel).small()))
                                    .child(match kind {
                                        "event" => div().flex_1().min_w_0().child(Select::new(&event_sel).small()).into_any_element(),
                                        "date" => h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(div().flex_1().min_w_0().child(Input::new(&date_input).small()))
                                            .children(
                                                cal_sel
                                                    .as_ref()
                                                    .map(|sel| div().w(px(110.)).flex_none().child(Select::new(sel).small())),
                                            )
                                            .into_any_element(),
                                        _ => div().flex_1().min_w_0().child(Select::new(&scene_sel).small()).into_any_element(),
                                    }),
                            ),
                        )
                        .child(
                            Checkbox::new("transition-replace")
                                .checked(is_replace)
                                .label("Also create a replacement fact starting at this point")
                                .on_click(move |on: &bool, _, _| {
                                    *rep_click.borrow_mut() = *on;
                                }),
                        )
                        .when(is_replace, |el| {
                            el.child(
                                v_flex()
                                    .gap_2()
                                    .p_2()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(border)
                                    .child(div().text_xs().text_color(muted).child("New fact starting from this point:"))
                                    .child(form_row("Relation", cx).child(div().flex_1().min_w_0().child(Select::new(&pred_sel).small())))
                                    .child(form_row("Target", cx).child(if use_entity_target {
                                        div().flex_1().min_w_0().child(Select::new(&target_ent_sel).small()).into_any_element()
                                    } else {
                                        div().flex_1().min_w_0().child(Input::new(&target_text).small()).into_any_element()
                                    }))
                                    .child(form_row("Qualifier", cx).child(div().flex_1().min_w_0().child(Input::new(&qualifier).small()))),
                            )
                        })
                        .when_some(err_msg, |el, msg| el.child(div().text_xs().text_color(danger).child(msg))),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("transition-save").primary().label("Save"))),
                )
                .on_ok(move |_, window, cx| {
                    let result = this_ok.update(cx, |ws, cx| -> Result<(), String> {
                        let k = kind_ok.read(cx).selected_value().and_then(Option::as_deref).unwrap_or("scene");
                        let anchor = match k {
                            "event" => {
                                let id = event_ok
                                    .read(cx)
                                    .selected_value()
                                    .cloned()
                                    .flatten()
                                    .and_then(|s| Slug::new(s).ok())
                                    .ok_or_else(|| "Choose an event.".to_owned())?;
                                SpanAnchor::Event(id)
                            }
                            "date" => {
                                let at = date_ok.read(cx).value().trim().to_owned();
                                if at.is_empty() {
                                    return Err("Enter a date.".to_owned());
                                }
                                let chosen = cal_ok
                                    .as_ref()
                                    .and_then(|sel| sel.read(cx).selected_value().cloned().flatten())
                                    .and_then(|s| Slug::new(s).ok())
                                    .unwrap_or_else(|| ws.project.calendars().preferred_date_calendar().clone());
                                let cal = (chosen != *ws.project.calendars().default_id()).then_some(chosen);
                                ws.project.calendars().span(&at, cal.as_ref()).map_err(|e| format!("Invalid date: {e}"))?;
                                SpanAnchor::Date { at, calendar: cal }
                            }
                            _ => {
                                let id = scene_ok
                                    .read(cx)
                                    .selected_value()
                                    .cloned()
                                    .flatten()
                                    .and_then(|s| Slug::new(s).ok())
                                    .ok_or_else(|| "Choose a scene.".to_owned())?;
                                SpanAnchor::Scene(id)
                            }
                        };
                        ws.project.end_fact_at(&fid_ok, anchor.clone()).map_err(|e| e.to_string())?;
                        if *rep_ok.borrow() {
                            let pred_id = pred_ok
                                .read(cx)
                                .selected_value()
                                .cloned()
                                .flatten()
                                .and_then(|s| Slug::new(s).ok())
                                .ok_or_else(|| "Choose a relation.".to_owned())?;
                            let object = if use_entity_target {
                                let id = tent_ok
                                    .read(cx)
                                    .selected_value()
                                    .cloned()
                                    .flatten()
                                    .and_then(|s| Slug::new(s).ok())
                                    .ok_or_else(|| "Choose a target entry.".to_owned())?;
                                FactObject::Entity(id)
                            } else {
                                let txt = ttext_ok.read(cx).value().trim().to_owned();
                                if txt.is_empty() {
                                    return Err("Enter a target value.".to_owned());
                                }
                                FactObject::Text(txt)
                            };
                            let qual = {
                                let q = qual_ok.read(cx).value().trim().to_owned();
                                (!q.is_empty()).then_some(q)
                            };
                            let structure = FactStructure {
                                predicate: pred_id,
                                subject: subj_ok.clone(),
                                object,
                                qualifier: qual,
                                quantity: None,
                                custom_statement: false,
                            };
                            let span = FactSpan { from: Some(anchor), until: None };
                            ws.project
                                .create_structured_fact(structure, None, Some(span), true, &[])
                                .map_err(|e| e.to_string())?;
                        }
                        ws.story_changed(cx);
                        ws.schedule_commit(cx);
                        Ok(())
                    });
                    match result {
                        Ok(Ok(())) => {
                            window.close_dialog(cx);
                            false
                        }
                        Ok(Err(msg)) => {
                            *err_ok.borrow_mut() = Some(msg.into());
                            false
                        }
                        Err(_) => true,
                    }
                })
        });
    }
}
