//! Modal dialog for adding or updating a character's knowledge state on a Codex sheet.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::records::{Anchor, Change, KnowledgeState, READER};
use longhand_core::story::{Event, Fact};

use super::Workspace;
use crate::sheet::{Choice, choice_state, form_row};
use crate::story::colors::state_icon;

impl Workspace {
    /// Open a modal to add or update a character's (or Reader's) knowledge state for `fact_id`.
    pub(super) fn open_knowledge_change_dialog(
        &mut self,
        who: String,
        fact_id: Slug,
        default_anchor: Option<Anchor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fact) = self.project.record::<Fact>(&fact_id).cloned() else { return };
        let entity_name = if who == READER {
            "Reader".to_owned()
        } else {
            Slug::new(&who)
                .ok()
                .and_then(|slug| self.project.entity(&slug))
                .map_or_else(|| who.clone(), |e| e.meta().name.clone())
        };
        let last_change = fact.states.iter().find(|s| s.who == who).and_then(|s| s.changes.last()).cloned();

        let state_choices: Vec<Choice> = KnowledgeState::ALL
            .iter()
            .map(|s| Choice::new(format!("{} {}", state_icon(*s), s.label()), Some(s.key().to_owned())))
            .collect();
        let init_state = last_change.as_ref().map_or(KnowledgeState::Knows, |c| c.state);
        let state_select = choice_state(state_choices, Some(init_state.key().to_owned()), window, cx);

        let anchor_choices = vec![
            Choice::new("From the start", Some("start".into())),
            Choice::new("At a scene", Some("scene".into())),
            Choice::new("At an event", Some("event".into())),
            Choice::new("On a date", Some("date".into())),
        ];
        let init_anchor = last_change.as_ref().and_then(Change::anchor).or(default_anchor);
        let (init_kind, init_scene, init_event, init_date, init_cal) = match init_anchor {
            Some(Anchor::Scene(id)) => ("scene", Some(id.to_string()), None, String::new(), None),
            Some(Anchor::Event(id)) => ("event", None, Some(id.to_string()), String::new(), None),
            Some(Anchor::Date { at, calendar }) => ("date", None, None, at, calendar.map(|c| c.to_string())),
            Some(Anchor::Start) | None => ("start", None, None, String::new(), None),
        };
        let anchor_select = choice_state(anchor_choices, Some(init_kind.to_owned()), window, cx);

        let scene_choices: Vec<Choice> = self
            .project
            .reading_order()
            .into_iter()
            .filter_map(|id| self.project.document(&id).map(|s| Choice::new(s.meta().title.clone(), Some(id.to_string()))))
            .collect();
        let default_scene = init_scene.or_else(|| scene_choices.first().and_then(|c| c.value.clone()));
        let scene_select = choice_state(scene_choices, default_scene, window, cx);

        let mut event_choices: Vec<Choice> = self
            .project
            .records::<Event>()
            .values()
            .map(|e| Choice::new(e.title.clone(), Some(e.id.to_string())))
            .collect();
        event_choices.sort_by_key(|c| c.label.to_lowercase());
        let default_event = init_event.or_else(|| event_choices.first().and_then(|c| c.value.clone()));
        let event_select = choice_state(event_choices, default_event, window, cx);

        let date_input = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. 1420-03-15").default_value(init_date));
        let init_cal_slug = init_cal.as_deref().and_then(|s| Slug::new(s).ok());
        let default_cal_id = self.project.calendars().default_id().clone();
        let preferred_cal_id = self.project.calendars().preferred_date_calendar().clone();
        let cal_select = self.project.calendars().show_calendar_choice(init_cal_slug.as_ref()).then(|| {
            let cal_choices: Vec<Choice> = self
                .project
                .calendars()
                .date_calendar_options(init_cal_slug.as_ref())
                .into_iter()
                .map(|(id, cal)| Choice::new(cal.name.clone(), Some(id.to_string())))
                .collect();
            let default_cal = init_cal.unwrap_or_else(|| preferred_cal_id.to_string());
            choice_state(cal_choices, Some(default_cal), window, cx)
        });

        let belief_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("None")
                .default_value(last_change.as_ref().and_then(|c| c.belief.clone()).unwrap_or_default())
        });
        let source_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("None")
                .default_value(last_change.as_ref().and_then(|c| c.source.clone()).unwrap_or_default())
        });
        let note_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("None")
                .default_value(last_change.as_ref().and_then(|c| c.note.clone()).unwrap_or_default())
        });

        // Re-render dialog when anchor kind changes.
        self._dialog_subscription = Some(cx.subscribe(&anchor_select, |_, _, _: &SelectEvent<Vec<Choice>>, cx| cx.notify()));

        let error: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
        let this = cx.entity().downgrade();
        let statement = fact.statement.clone();

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let (muted, danger) = (theme.muted_foreground, theme.danger);
            let kind = anchor_select.read(cx).selected_value().and_then(Option::as_deref).unwrap_or("start").to_owned();
            let err_msg = error.borrow().clone();

            let (st_ok, ak_ok, sc_ok, ev_ok, dt_ok, cl_ok) = (
                state_select.clone(),
                anchor_select.clone(),
                scene_select.clone(),
                event_select.clone(),
                date_input.clone(),
                cal_select.clone(),
            );
            let (bl_ok, sr_ok, nt_ok) = (belief_input.clone(), source_input.clone(), note_input.clone());
            let (this_ok, err_ok) = (this.clone(), error.clone());
            let (who_ok, fact_ok, default_cal_ok, pref_cal_ok) =
                (who.clone(), fact_id.clone(), default_cal_id.clone(), preferred_cal_id.clone());

            dialog
                .title(format!("Knowledge · {entity_name}"))
                .w(px(500.))
                .child(
                    v_flex()
                        .gap_2p5()
                        .child(div().text_xs().text_color(muted).child(statement.clone()))
                        .child(
                            form_row("State", cx).child(div().w(px(210.)).child(Select::new(&state_select).small())),
                        )
                        .child(
                            form_row("When", cx).child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(div().w(px(210.)).child(Select::new(&anchor_select).small()))
                                    .when(kind == "scene", |el| el.child(Select::new(&scene_select).small()))
                                    .when(kind == "event", |el| el.child(Select::new(&event_select).small()))
                                    .when(kind == "date", |el| {
                                        el.child(
                                            h_flex()
                                                .gap_1p5()
                                                .child(div().flex_1().min_w_0().child(Input::new(&date_input).small()))
                                                .children(
                                                    cal_select
                                                        .as_ref()
                                                        .map(|sel| div().w(px(150.)).child(Select::new(sel).small())),
                                                ),
                                        )
                                    }),
                            ),
                        )
                        .child(
                            form_row("Belief", cx)
                                .child(div().flex_1().min_w_0().child(Input::new(&belief_input).small())),
                        )
                        .child(
                            form_row("Source", cx)
                                .child(div().flex_1().min_w_0().child(Input::new(&source_input).small())),
                        )
                        .child(
                            form_row("Note", cx)
                                .child(div().flex_1().min_w_0().child(Input::new(&note_input).small())),
                        )
                        .when_some(err_msg, |el, msg| el.child(div().text_xs().text_color(danger).child(msg))),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("knowledge-save")
                                    .debug_selector(|| "knowledge-save".into())
                                    .primary()
                                    .label("Save"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let state = st_ok
                        .read(cx)
                        .selected_value()
                        .and_then(Option::as_deref)
                        .and_then(|k| KnowledgeState::ALL.into_iter().find(|s| s.key() == k))
                        .unwrap_or(KnowledgeState::Knows);
                    let kind = ak_ok.read(cx).selected_value().and_then(Option::as_deref).unwrap_or("start");
                    let anchor = match kind {
                        "scene" => match sc_ok.read(cx).selected_value().and_then(Option::as_deref).and_then(|s| Slug::new(s).ok()) {
                            Some(id) => Anchor::Scene(id),
                            None => {
                                *err_ok.borrow_mut() = Some("Choose a scene.".into());
                                return false;
                            }
                        },
                        "event" => match ev_ok.read(cx).selected_value().and_then(Option::as_deref).and_then(|s| Slug::new(s).ok()) {
                            Some(id) => Anchor::Event(id),
                            None => {
                                *err_ok.borrow_mut() = Some("Choose an event.".into());
                                return false;
                            }
                        },
                        "date" => {
                            let at = dt_ok.read(cx).value().trim().to_owned();
                            if at.is_empty() {
                                *err_ok.borrow_mut() = Some("Enter a date.".into());
                                return false;
                            }
                            let chosen = cl_ok
                                .as_ref()
                                .and_then(|sel| sel.read(cx).selected_value().and_then(Option::as_deref).and_then(|s| Slug::new(s).ok()))
                                .unwrap_or_else(|| pref_cal_ok.clone());
                            let cal = (chosen != default_cal_ok).then_some(chosen);
                            Anchor::Date { at, calendar: cal }
                        }
                        _ => Anchor::Start,
                    };
                    let mut change = Change::new(state, anchor);
                    change.belief = Some(bl_ok.read(cx).value().to_string()).filter(|s| !s.trim().is_empty());
                    change.source = Some(sr_ok.read(cx).value().to_string()).filter(|s| !s.trim().is_empty());
                    change.note = Some(nt_ok.read(cx).value().to_string()).filter(|s| !s.trim().is_empty());
                    let res = this_ok.update(cx, |ws, cx| {
                        ws.apply_knowledge_change(&who_ok, &fact_ok, change, cx)
                    });
                    match res {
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
