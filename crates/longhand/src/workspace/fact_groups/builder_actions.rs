//! Interaction handlers, live preview helpers, custom predicate creation,
//! and form submission for [`super::FactBuilderView`].

use gpui_kit::component::input::InputState;
use gpui_kit::component::select::SelectEvent;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{
    Fact, FactObject, FactSpan, FactStructure, PredicateDef, RecordKind, SelfAwareness, SpanAnchor, TargetMode,
    render_third_person, sync_fact_structure,
};

use super::{AnchorControls, CustomPredDraft, FactBuilderView};
use crate::sheet::{Choice, choice_state};

impl FactBuilderView {
    pub(super) fn set_mode(&mut self, mode: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode.clone();
        self.error = None;
        self.custom_pred = None;
        if let Some(cat) = mode {
            let Some(ws) = self.workspace.upgrade() else { return };
            let (choices, first) = Self::predicate_choices(&ws.read(cx).project, &cat);
            let new_pred = choice_state(choices, first.as_ref().map(|p| p.id.to_string()), window, cx);
            let sub = cx.subscribe_in(&new_pred, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
                this.on_predicate_changed(window, cx);
            });
            self.predicate = new_pred;
            self._subscriptions.push(sub);
            self.pick_entity = first.as_ref().is_none_or(|p| p.target_mode == TargetMode::EntityOnly);
            self.refresh_target_choices(window, cx);
        } else {
            self.freeform.update(cx, |i, cx| i.focus(window, cx));
        }
        cx.notify();
    }

    pub(super) fn selected_predicate(&self, cx: &App) -> Option<PredicateDef> {
        let id = self.predicate.read(cx).selected_value().cloned().flatten()?;
        let slug = Slug::new(id).ok()?;
        let ws = self.workspace.upgrade()?;
        ws.read(cx).project.predicates().get(&slug).cloned()
    }

    pub(super) fn on_predicate_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pred) = self.selected_predicate(cx) {
            self.pick_entity = match pred.target_mode {
                TargetMode::EntityOnly => true,
                TargetMode::TextOnly => false,
                TargetMode::EntityOrText => self.pick_entity,
            };
        }
        self.refresh_target_choices(window, cx);
    }

    pub(super) fn refresh_target_choices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let subject = self.selected_subject(cx);
        let pred = self.selected_predicate(cx);
        let current = self.target_entity.read(cx).selected_value().cloned().flatten();
        let choices = Self::target_choices_for(&self.entities, subject.as_ref(), pred.as_ref());
        let keep = current.filter(|id| choices.iter().any(|c| c.value.as_deref() == Some(id.as_str())));
        let new_target = choice_state(choices, keep, window, cx);
        let sub = cx.subscribe(&new_target, |this, _, _: &SelectEvent<Vec<Choice>>, cx| {
            this.error = None;
            cx.notify();
        });
        self.target_entity = new_target;
        self._subscriptions.push(sub);
        self.error = None;
        cx.notify();
    }

    pub(super) fn selected_subject(&self, cx: &App) -> Option<Slug> {
        self.subject.read(cx).selected_value().cloned().flatten().and_then(|s| Slug::new(s).ok())
    }

    pub(super) fn current_structure(&self, cx: &App) -> Option<FactStructure> {
        let pred = self.selected_predicate(cx)?;
        let subject = self.selected_subject(cx)?;
        let use_entity = pred.target_mode == TargetMode::EntityOnly
            || (pred.target_mode == TargetMode::EntityOrText && self.pick_entity);
        let object = if use_entity {
            let obj = self.target_entity.read(cx).selected_value().cloned().flatten().and_then(|s| Slug::new(s).ok())?;
            FactObject::Entity(obj)
        } else {
            let text = self.target_text.read(cx).value().trim().to_owned();
            if text.is_empty() {
                return None;
            }
            FactObject::Text(text)
        };
        let qualifier = {
            let q = self.qualifier.read(cx).value().trim().to_owned();
            (!q.is_empty()).then_some(q)
        };
        Some(FactStructure { predicate: pred.id, subject, object, qualifier, quantity: None, custom_statement: false })
    }

    pub(super) fn auto_statement(&self, cx: &App) -> Option<String> {
        let structure = self.current_structure(cx)?;
        let ws = self.workspace.upgrade()?;
        let project = &ws.read(cx).project;
        Some(render_third_person(&structure, project.predicates(), |id| {
            project.entity(id).map_or_else(|| id.to_string(), |e| e.meta().name.clone())
        }))
    }

    pub(super) fn open_custom_pred_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let label = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. Sworn to, Allergic to"));
        let inverse = cx.new(|cx| InputState::new(window, cx).placeholder("Optional inverse (e.g. Sworn by)"));
        let third_person =
            cx.new(|cx| InputState::new(window, cx).placeholder("Optional: {subject} is sworn to {object}"));
        self.custom_pred = Some(CustomPredDraft { label, inverse, third_person, symmetric: false, entity_only: false });
        cx.notify();
    }

    pub(super) fn save_custom_pred(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &self.custom_pred else { return };
        let Some(category) = self.mode.clone() else { return };
        let label = draft.label.read(cx).value().trim().to_owned();
        if label.is_empty() {
            self.error = Some("Enter a label for the custom relation.".into());
            cx.notify();
            return;
        }
        let Some(id) = Slug::from_title(&label) else {
            self.error = Some("Use letters or digits in the relation label.".into());
            cx.notify();
            return;
        };
        let inverse = draft.inverse.read(cx).value().trim().to_owned();
        let third = draft.third_person.read(cx).value().trim().to_owned();
        let third_person = if third.is_empty() {
            format!("{{subject}} {} {{object}}", label.to_lowercase())
        } else {
            third
        };
        let def = PredicateDef {
            id: id.clone(),
            category: category.clone(),
            label,
            inverse_label: (!draft.symmetric && !inverse.is_empty()).then_some(inverse),
            symmetric: draft.symmetric,
            self_awareness: if draft.symmetric { SelfAwareness::Both } else { SelfAwareness::SubjectOnly },
            target_mode: if draft.entity_only { TargetMode::EntityOnly } else { TargetMode::EntityOrText },
            target_types: Vec::new(),
            third_person,
        };
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            ws.project.save_custom_predicate(def).map_err(|e| e.to_string())?;
            ws.story_changed(cx);
            ws.schedule_commit(cx);
            Ok::<(), String>(())
        });
        if let Err(msg) = res {
            self.error = Some(msg);
            cx.notify();
            return;
        }
        self.custom_pred = None;
        let (choices, _) = Self::predicate_choices(&ws.read(cx).project, &category);
        let new_pred = choice_state(choices, Some(id.to_string()), window, cx);
        let sub = cx.subscribe_in(&new_pred, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
            this.on_predicate_changed(window, cx);
        });
        self.predicate = new_pred;
        self._subscriptions.push(sub);
        self.on_predicate_changed(window, cx);
    }

    fn read_span(&self, project: &longhand_core::Project, cx: &App) -> Result<Option<FactSpan>, String> {
        if !self.show_span {
            return Ok(None);
        }
        let read_one = |controls: &AnchorControls, which: &str| -> Result<Option<SpanAnchor>, String> {
            let kind = controls.kind.read(cx).selected_value().and_then(Option::as_deref).unwrap_or("none");
            match kind {
                "none" => Ok(None),
                "scene" => controls
                    .scene
                    .read(cx)
                    .selected_value()
                    .cloned()
                    .flatten()
                    .and_then(|s| Slug::new(s).ok())
                    .map(|id| Some(SpanAnchor::Scene(id)))
                    .ok_or_else(|| format!("Choose a scene for {which}.")),
                "event" => controls
                    .event
                    .read(cx)
                    .selected_value()
                    .cloned()
                    .flatten()
                    .and_then(|s| Slug::new(s).ok())
                    .map(|id| Some(SpanAnchor::Event(id)))
                    .ok_or_else(|| format!("Choose an event for {which}.")),
                "date" => {
                    let at = controls.date.read(cx).value().trim().to_owned();
                    if at.is_empty() {
                        return Err(format!("Enter a date for {which}."));
                    }
                    let chosen = controls
                        .calendar
                        .as_ref()
                        .and_then(|sel| sel.read(cx).selected_value().cloned().flatten())
                        .and_then(|s| Slug::new(s).ok())
                        .unwrap_or_else(|| project.calendars().preferred_date_calendar().clone());
                    let cal = (chosen != *project.calendars().default_id()).then_some(chosen);
                    project.calendars().span(&at, cal.as_ref()).map_err(|e| format!("Invalid {which} date: {e}"))?;
                    Ok(Some(SpanAnchor::Date { at, calendar: cal }))
                }
                _ => Ok(None),
            }
        };
        let span = FactSpan {
            from: read_one(&self.from_anchor, "start")?,
            until: read_one(&self.until_anchor, "end")?,
        };
        Ok((!span.is_empty()).then_some(span))
    }

    pub(super) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ws) = self.workspace.upgrade() else { return true };
        let valid = match self.read_span(&ws.read(cx).project, cx) {
            Ok(v) => v,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return false;
            }
        };
        let saved = if let Some(edit_id) = self.init.edit_fact.clone() {
            self.submit_edit(&ws, edit_id, valid, cx)
        } else if self.mode.is_some() {
            let Some(structure) = self.current_structure(cx) else {
                self.error = Some("Choose a subject, relation, and target.".into());
                cx.notify();
                return false;
            };
            let custom = {
                let text = self.custom_phrasing.read(cx).value().trim().to_owned();
                (!text.is_empty()).then_some(text)
            };
            let mut unaware = Vec::new();
            if self.track_subject {
                unaware.push(structure.subject.clone());
            }
            if self.track_object
                && let FactObject::Entity(obj) = &structure.object
            {
                unaware.push(obj.clone());
            }
            ws.update(cx, |ws, cx| {
                let id = ws
                    .project
                    .create_structured_fact(structure, custom, valid, self.truth, &unaware)
                    .map_err(|e| e.to_string())?;
                ws.story_changed(cx);
                ws.schedule_commit(cx);
                Ok::<Slug, String>(id)
            })
        } else {
            let statement = self.freeform.read(cx).value().trim().to_owned();
            if statement.is_empty() {
                self.error = Some("Enter a statement for this fact.".into());
                cx.notify();
                return false;
            }
            ws.update(cx, |ws, cx| {
                let id = ws.project.create_record::<Fact>(&statement).map_err(|e| e.to_string())?;
                if let Some(mut fact) = ws.project.record::<Fact>(&id).cloned() {
                    fact.truth = self.truth;
                    fact.valid = valid;
                    if let Some(subject) = &self.init.subject
                        && !fact.subjects.contains(subject)
                    {
                        fact.subjects.push(subject.clone());
                    }
                    ws.project.save_record(fact).map_err(|e| e.to_string())?;
                }
                ws.story_changed(cx);
                ws.schedule_commit(cx);
                Ok::<Slug, String>(id)
            })
        };
        match saved {
            Ok(fact_id) => {
                if self.init.edit_fact.is_some() {
                    return true;
                }
                let for_k = self.init.for_knowledge_of.clone();
                let open = self.init.open_after_create;
                let ws_defer = self.workspace.clone();
                window.defer(cx, move |window, cx| {
                    ws_defer
                        .update(cx, |ws, cx| {
                            if let Some(who) = for_k {
                                ws.open_knowledge_change_dialog(who.to_string(), fact_id, None, window, cx);
                            } else if open {
                                ws.open_record(RecordKind::Fact, fact_id, true, window, cx);
                            }
                        })
                        .ok();
                });
                true
            }
            Err(msg) => {
                self.error = Some(msg);
                cx.notify();
                false
            }
        }
    }

    fn submit_edit(
        &mut self,
        ws: &Entity<super::Workspace>,
        fact_id: Slug,
        valid: Option<FactSpan>,
        cx: &mut Context<Self>,
    ) -> Result<Slug, String> {
        let Some(mut fact) = ws.read(cx).project.record::<Fact>(&fact_id).cloned() else {
            return Err(format!("There's no fact {fact_id}."));
        };
        let old_structure = fact.structure.clone();
        if self.mode.is_some() {
            let Some(mut structure) = self.current_structure(cx) else {
                return Err("Choose a subject, relation, and target.".into());
            };
            let custom = {
                let text = self.custom_phrasing.read(cx).value().trim().to_owned();
                (!text.is_empty()).then_some(text)
            };
            if let Some(old) = &old_structure {
                structure.quantity.clone_from(&old.quantity);
                fact.subjects.retain(|s| s != &old.subject && old.object.entity() != Some(s));
            }
            if let Some(custom_stmt) = custom {
                structure.custom_statement = true;
                fact.statement = custom_stmt;
            } else {
                structure.custom_statement = false;
            }
            fact.structure = Some(structure);
            let project = &ws.read(cx).project;
            sync_fact_structure(&mut fact, project.predicates(), |id| {
                project.entity(id).map_or_else(|| id.to_string(), |e| e.meta().name.clone())
            });
        } else {
            let statement = self.freeform.read(cx).value().trim().to_owned();
            if statement.is_empty() {
                return Err("Enter a statement for this fact.".into());
            }
            fact.structure = None;
            fact.statement = statement;
        }
        fact.truth = self.truth;
        fact.valid = valid;
        ws.update(cx, |ws, cx| {
            ws.project.save_record(fact).map_err(|e| e.to_string())?;
            ws.story_changed(cx);
            ws.schedule_commit(cx);
            Ok(fact_id)
        })
    }
}
