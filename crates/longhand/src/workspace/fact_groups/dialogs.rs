//! Modal dialogs for creating a Fact Group (with multiple atomic facts) and
//! adding/updating a character's knowledge state on a Codex sheet.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::fact_groups::compound_fact_hint;
use longhand_core::story::records::{Anchor, Change, CharacterStates, KnowledgeState};
use longhand_core::story::{Event, Fact};

use super::Workspace;
use crate::binder::BinderRef;
use crate::sheet::{Choice, choice_state, form_row, form_row_required};
use crate::story::colors::state_icon;

impl Workspace {
    /// Open the batch **New Fact Group** dialog.
    ///
    /// - `entity_link`: if set, each newly created fact is linked to this Codex
    ///   entry either as `subjects` (`false`) or initial `Knows` state (`true`).
    /// - `assign_existing`: if set, moves this existing fact into the created group.
    pub(in crate::workspace) fn open_fact_group_dialog(
        &mut self,
        entity_link: Option<(Slug, bool)>,
        assign_existing: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_fact_group_dialog_with(entity_link, assign_existing, String::new(), String::new(), window, cx);
    }

    pub(super) fn open_fact_group_dialog_with(
        &mut self,
        entity_link: Option<(Slug, bool)>,
        assign_existing: Option<Slug>,
        initial_name: String,
        initial_facts: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("e.g. True nature of the villain")
                .default_value(initial_name)
        });
        let desc_input = cx.new(|cx| InputState::new(window, cx).placeholder("None"));
        let facts_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 10)
                .placeholder("One atomic fact per line (optional)")
                .default_value(initial_facts)
        });
        let error: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
        let focus_once = Rc::new(std::cell::Cell::new(true));
        let this = cx.entity().downgrade();

        window.open_dialog(cx, move |dialog, window, cx| {
            if focus_once.replace(false) {
                name_input.read(cx).focus_handle(cx).focus(window, cx);
            }
            let theme = cx.theme();
            let (muted, warning, danger) = (theme.muted_foreground, theme.warning, theme.danger);
            let lines_text = facts_input.read(cx).value().to_string();
            let compound_count = lines_text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && compound_fact_hint(l).is_some())
                .count();
            let err_msg = error.borrow().clone();

            let (name_ok, desc_ok, facts_ok) = (name_input.clone(), desc_input.clone(), facts_input.clone());
            let (this_ok, err_ok) = (this.clone(), error.clone());
            let (entity_link_ok, assign_ok) = (entity_link.clone(), assign_existing.clone());

            dialog
                .title("New fact group")
                .w(px(520.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            form_row_required("Name", cx)
                                .child(div().flex_1().min_w_0().child(Input::new(&name_input).small())),
                        )
                        .child(
                            form_row("Description", cx)
                                .child(div().flex_1().min_w_0().child(Input::new(&desc_input).small())),
                        )
                        .child(
                            form_row("Facts", cx).child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(Textarea::new(&facts_input).small())
                                    .child(
                                        div().text_xs().text_color(muted).child(
                                            "Enter one atomic fact per line. You can also add or move facts later.",
                                        ),
                                    )
                                    .when(compound_count > 0, |el| {
                                        let noun = if compound_count == 1 { "line looks" } else { "lines look" };
                                        el.child(div().text_xs().text_color(warning).child(format!(
                                            "{compound_count} {noun} compound — consider splitting into shorter single facts.",
                                        )))
                                    }),
                            ),
                        )
                        .when_some(err_msg, |el, msg| el.child(div().text_xs().text_color(danger).child(msg))),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("fact-group-create").primary().label("Create group"))),
                )
                .on_ok(move |_, window, cx| {
                    let name = name_ok.read(cx).value().trim().to_owned();
                    if name.is_empty() {
                        *err_ok.borrow_mut() = Some("Enter a name for the fact group.".into());
                        return false;
                    }
                    let desc = desc_ok.read(cx).value().trim().to_owned();
                    let lines: Vec<String> = facts_ok
                        .read(cx)
                        .value()
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(ToOwned::to_owned)
                        .collect();
                    let result = this_ok.update(cx, |ws, cx| -> Result<(), String> {
                        let group_subject = match (&entity_link_ok, &assign_ok) {
                            (Some((entity_id, false)), _) => Some(entity_id.clone()),
                            (_, Some(existing_id)) => ws
                                .project
                                .record::<Fact>(existing_id)
                                .and_then(|f| ws.project.fact_primary_entity(f).cloned()),
                            _ => None,
                        };
                        let gid = ws
                            .project
                            .create_fact_group_for(&name, &desc, group_subject)
                            .map_err(|e| e.to_string())?;
                        if let Some(existing_id) = &assign_ok {
                            ws.project.move_fact_to_group(existing_id, Some(gid.clone())).map_err(|e| e.to_string())?;
                        }
                        for line in lines {
                            let fid = ws.project.create_record::<Fact>(&line).map_err(|e| e.to_string())?;
                            if let Some(mut fact) = ws.project.record::<Fact>(&fid).cloned() {
                                fact.group = Some(gid.clone());
                                if let Some((entity_id, as_knowledge)) = &entity_link_ok {
                                    if *as_knowledge {
                                        fact.states.push(CharacterStates {
                                            who: entity_id.to_string(),
                                            changes: vec![Change::new(KnowledgeState::Knows, Anchor::Start)],
                                            extra: toml::Table::new(),
                                        });
                                    } else if !fact.subjects.contains(entity_id) {
                                        fact.subjects.push(entity_id.clone());
                                    }
                                }
                                ws.project.save_record(fact).map_err(|e| e.to_string())?;
                            }
                        }
                        ws.story_changed(cx);
                        ws.schedule_commit(cx);
                        if entity_link_ok.is_none() && assign_ok.is_none() {
                            ws.select_in_binder(&BinderRef::FactGroup(gid), cx);
                        }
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

    /// Open a modal to add or update a character's knowledge state for `fact_id`.
    pub(super) fn open_knowledge_change_dialog(
        &mut self,
        entity: Slug,
        fact_id: Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fact) = self.project.record::<Fact>(&fact_id).cloned() else { return };
        let entity_name = self.project.entity(&entity).map_or_else(|| entity.to_string(), |e| e.meta().name.clone());
        let last_change = fact.states.iter().find(|s| s.who == entity.as_str()).and_then(|s| s.changes.last()).cloned();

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
        let (init_kind, init_scene, init_event, init_date, init_cal) = match last_change.as_ref().and_then(Change::anchor) {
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
            .filter_map(|id| self.project.scene(&id).map(|s| Choice::new(s.meta().title.clone(), Some(id.to_string()))))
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
        let cal_choices: Vec<Choice> = self
            .project
            .calendars()
            .iter()
            .map(|(id, cal)| Choice::new(cal.name.clone(), Some(id.to_string())))
            .collect();
        let default_cal = init_cal.unwrap_or_else(|| self.project.calendars().default_id().to_string());
        let cal_select = choice_state(cal_choices, Some(default_cal), window, cx);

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
        let default_cal_id = self.project.calendars().default_id().clone();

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
            let (entity_ok, fact_ok, default_cal_ok) = (entity.clone(), fact_id.clone(), default_cal_id.clone());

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
                                                .child(div().w(px(150.)).child(Select::new(&cal_select).small())),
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
                        .child(DialogAction::new().child(Button::new("knowledge-save").primary().label("Save"))),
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
                            let cal = cl_ok
                                .read(cx)
                                .selected_value()
                                .and_then(Option::as_deref)
                                .and_then(|s| Slug::new(s).ok())
                                .filter(|c| *c != default_cal_ok);
                            Anchor::Date { at, calendar: cal }
                        }
                        _ => Anchor::Start,
                    };
                    let mut change = Change::new(state, anchor);
                    change.belief = Some(bl_ok.read(cx).value().to_string()).filter(|s| !s.trim().is_empty());
                    change.source = Some(sr_ok.read(cx).value().to_string()).filter(|s| !s.trim().is_empty());
                    change.note = Some(nt_ok.read(cx).value().to_string()).filter(|s| !s.trim().is_empty());
                    let res = this_ok.update(cx, |ws, cx| {
                        ws.apply_knowledge_change(&entity_ok, &fact_ok, change, cx)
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
