//! Visual Structured Fact Builder modal dialog (`FactBuilderView`): lets the
//! writer compose a structured Subject–Predicate–Target fact (with optional
//! qualifier, temporal span, participant-awareness tracking, and custom
//! predicates) or a freeform statement, with live viewpoint previews.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::SelectEvent;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{CAT_RELATIONSHIPS, Event, Fact, FactObject, PredicateDef, SpanAnchor, TargetMode};

use super::Workspace;
use crate::sheet::{Choice, ChoiceState, choice_state};

#[path = "builder_actions.rs"]
mod actions;
#[path = "builder_render.rs"]
mod render;

/// Initial context when launching the visual fact builder.
#[derive(Debug, Clone, Default)]
pub(in crate::workspace) struct FactBuilderInit {
    /// When set, edit this existing fact instead of creating a new one.
    pub edit_fact: Option<Slug>,
    pub subject: Option<Slug>,
    pub category: Option<String>,
    pub initial_text: String,
    pub for_knowledge_of: Option<Slug>,
    pub open_after_create: bool,
}

#[derive(Clone)]
pub(super) struct EntityOpt {
    pub id: Slug,
    pub name: String,
    pub kind: Slug,
    pub ancestors: Vec<Slug>,
    pub type_name: String,
}

pub(super) struct AnchorControls {
    pub kind: Entity<ChoiceState>,
    pub scene: Entity<ChoiceState>,
    pub event: Entity<ChoiceState>,
    pub date: Entity<InputState>,
    pub calendar: Option<Entity<ChoiceState>>,
}

pub(super) struct CustomPredDraft {
    pub label: Entity<InputState>,
    pub inverse: Entity<InputState>,
    pub third_person: Entity<InputState>,
    pub symmetric: bool,
    pub entity_only: bool,
}

pub(super) struct FactBuilderView {
    pub(super) workspace: WeakEntity<Workspace>,
    pub(super) init: FactBuilderInit,
    /// `None` = Freeform statement; `Some(cat)` = structured category key.
    pub(super) mode: Option<String>,
    pub(super) categories: Vec<(String, String)>,
    pub(super) entities: Vec<EntityOpt>,
    pub(super) subject: Entity<ChoiceState>,
    pub(super) predicate: Entity<ChoiceState>,
    pub(super) target_entity: Entity<ChoiceState>,
    pub(super) target_text: Entity<InputState>,
    pub(super) pick_entity: bool,
    pub(super) qualifier: Entity<InputState>,
    pub(super) custom_phrasing: Entity<InputState>,
    pub(super) freeform: Entity<InputState>,
    pub(super) truth: bool,
    pub(super) track_subject: bool,
    pub(super) track_object: bool,
    pub(super) show_span: bool,
    pub(super) from_anchor: AnchorControls,
    pub(super) until_anchor: AnchorControls,
    pub(super) custom_pred: Option<CustomPredDraft>,
    pub(super) error: Option<String>,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub(in crate::workspace) fn open_fact_builder(
        &mut self,
        init: FactBuilderInit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_edit = init.edit_fact.is_some();
        let edit_id = init.edit_fact.clone();
        let ws_weak = cx.entity().downgrade();
        let ws_open = ws_weak.clone();
        let view = cx.new(|cx| FactBuilderView::new(ws_weak, &self.project, init, window, cx));
        let view_for_dialog = view.clone();
        let first = Cell::new(true);

        window.open_dialog(cx, move |dialog, window, cx| {
            let view = view_for_dialog.clone();
            if first.replace(false) {
                view.update(cx, |v, cx| v.focus_initial(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.78).min(px(640.));
            let width = (window.viewport_size().width - px(32.)).clamp(px(320.), px(640.));
            let view_ok = view.clone();
            let open_sheet = edit_id.clone().map(|fid| {
                let ws_open = ws_open.clone();
                Button::new("fact-builder-open-sheet")
                    .ghost()
                    .label("Open fact")
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        let ws_open = ws_open.clone();
                        let fid = fid.clone();
                        window.defer(cx, move |window, cx| {
                            ws_open
                                .update(cx, |ws, cx| {
                                    ws.open_record(longhand_core::story::RecordKind::Fact, fid, true, window, cx);
                                })
                                .ok();
                        });
                    })
            });
            dialog
                .title(if is_edit { "Edit fact" } else { "New fact" })
                .w(width)
                .child(
                    div()
                        .debug_selector(|| "fact-builder-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(view.clone())
                        .overflow_y_scrollbar()
                        .id("fact-builder-scroll"),
                )
                .footer(
                    DialogFooter::new()
                        .children(open_sheet)
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("fact-builder-create")
                                    .debug_selector(|| "fact-builder-create".into())
                                    .primary()
                                    .label(if is_edit { "Save" } else { "Create fact" }),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let ok = view_ok.update(cx, |v, cx| v.submit(window, cx));
                    if ok {
                        window.close_dialog(cx);
                    }
                    false
                })
        });
    }
}

impl FactBuilderView {
    fn new(
        workspace: WeakEntity<Workspace>,
        project: &longhand_core::Project,
        init: FactBuilderInit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let categories = project.predicates().categories();
        let mut entities: Vec<EntityOpt> = project
            .entities()
            .map(|(id, e)| {
                let meta = e.meta();
                let type_name =
                    project.entity_type(&meta.kind).map_or_else(|| meta.kind.to_string(), |t| t.name.clone());
                let mut ancestors = Vec::new();
                let mut cur = meta.kind.clone();
                while let Some(parent) = project.entity_type(&cur).and_then(|t| t.parent.clone()) {
                    if ancestors.contains(&parent) {
                        break;
                    }
                    ancestors.push(parent.clone());
                    cur = parent;
                }
                EntityOpt { id: id.clone(), name: meta.name.clone(), kind: meta.kind.clone(), ancestors, type_name }
            })
            .collect();
        entities.sort_by_key(|e| e.name.to_lowercase());

        let existing = init.edit_fact.as_ref().and_then(|id| project.record::<Fact>(id));
        let existing_structure = existing.and_then(|f| f.structure.as_ref());

        let mode = if let Some(s) = existing_structure {
            let cat = project
                .predicates()
                .get(&s.predicate)
                .map_or_else(|| CAT_RELATIONSHIPS.to_owned(), |p| p.category.clone());
            Some(cat)
        } else if existing.is_some() || !init.initial_text.trim().is_empty() {
            None
        } else if let Some(cat) = init.category.clone() {
            Some(cat)
        } else if init.subject.is_some() {
            None
        } else if !entities.is_empty() {
            Some(CAT_RELATIONSHIPS.to_owned())
        } else {
            None
        };

        let subject_choices: Vec<Choice> = std::iter::once(Choice::new("Choose entry…", None))
            .chain(entities.iter().map(|e| Choice::new(format!("{} · {}", e.name, e.type_name), Some(e.id.to_string()))))
            .collect();
        let init_subject_slug = existing_structure.map(|s| &s.subject).or(init.subject.as_ref());
        let init_subject = init_subject_slug
            .map(Slug::to_string)
            .or_else(|| entities.first().map(|e| e.id.to_string()));
        let subject = choice_state(subject_choices, init_subject, window, cx);

        let initial_cat = mode.as_deref().unwrap_or(CAT_RELATIONSHIPS);
        let (pred_choices, first_pred) = Self::predicate_choices(project, initial_cat);
        let chosen_pred_def = existing_structure
            .and_then(|s| project.predicates().get(&s.predicate).cloned())
            .or(first_pred);
        let predicate = choice_state(pred_choices, chosen_pred_def.as_ref().map(|p| p.id.to_string()), window, cx);

        let target_choices = Self::target_choices_for(&entities, init_subject_slug, chosen_pred_def.as_ref());
        let init_target_entity = existing_structure.and_then(|s| s.object.entity()).map(Slug::to_string);
        let init_target_text = existing_structure
            .and_then(|s| match &s.object {
                FactObject::Text(t) => Some(t.clone()),
                FactObject::Entity(_) => None,
            })
            .unwrap_or_default();
        let target_entity = choice_state(target_choices, init_target_entity, window, cx);
        let target_text = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("e.g. Burgers, Harbour Watch…")
                .default_value(init_target_text)
        });
        let pick_entity = match existing_structure.map(|s| &s.object) {
            Some(FactObject::Entity(_)) => true,
            Some(FactObject::Text(_)) => false,
            None => chosen_pred_def.as_ref().is_none_or(|p| p.target_mode == TargetMode::EntityOnly),
        };

        let init_qualifier = existing_structure.and_then(|s| s.qualifier.clone()).unwrap_or_default();
        let qualifier = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("e.g. father, older sister, secretly")
                .default_value(init_qualifier)
        });
        let init_custom_phrasing = existing
            .filter(|_| existing_structure.is_some_and(|s| s.custom_statement))
            .map(|f| f.statement.clone())
            .unwrap_or_default();
        let custom_phrasing = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Leave blank to generate automatically from live names")
                .default_value(init_custom_phrasing)
        });
        let init_freeform = if existing.is_some() && existing_structure.is_none() {
            existing.map(|f| f.statement.clone()).unwrap_or_default()
        } else {
            init.initial_text.clone()
        };
        let freeform = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("One atomic statement (e.g. “The lighthouse lamp was smashed.”)")
                .default_value(init_freeform)
        });

        let existing_span = existing.and_then(|f| f.valid.as_ref());
        let from_anchor = Self::build_anchor_controls(project, true, existing_span.and_then(|v| v.from.as_ref()), window, cx);
        let until_anchor =
            Self::build_anchor_controls(project, false, existing_span.and_then(|v| v.until.as_ref()), window, cx);

        let mut subscriptions = vec![
            cx.subscribe_in(&subject, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
                this.refresh_target_choices(window, cx);
            }),
            cx.subscribe_in(&predicate, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
                this.on_predicate_changed(window, cx);
            }),
            cx.subscribe(&target_entity, |this, _, _: &SelectEvent<Vec<Choice>>, cx| {
                this.error = None;
                cx.notify();
            }),
        ];
        for input in [&target_text, &qualifier, &custom_phrasing, &freeform, &from_anchor.date, &until_anchor.date] {
            subscriptions.push(cx.subscribe(input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.error = None;
                    cx.notify();
                }
            }));
        }
        for sel in [
            Some(&from_anchor.kind),
            Some(&from_anchor.scene),
            Some(&from_anchor.event),
            from_anchor.calendar.as_ref(),
            Some(&until_anchor.kind),
            Some(&until_anchor.scene),
            Some(&until_anchor.event),
            until_anchor.calendar.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            subscriptions.push(cx.subscribe(sel, |this, _, _: &SelectEvent<Vec<Choice>>, cx| {
                this.error = None;
                cx.notify();
            }));
        }

        Self {
            workspace,
            init,
            mode,
            categories,
            entities,
            subject,
            predicate,
            target_entity,
            target_text,
            pick_entity,
            qualifier,
            custom_phrasing,
            freeform,
            truth: existing.is_none_or(|f| f.truth),
            track_subject: false,
            track_object: false,
            show_span: existing_span.is_some_and(|v| !v.is_empty()),
            from_anchor,
            until_anchor,
            custom_pred: None,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    fn build_anchor_controls(
        project: &longhand_core::Project,
        is_from: bool,
        existing: Option<&SpanAnchor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnchorControls {
        let kind_choices = if is_from {
            vec![
                Choice::new("From the start", Some("none".into())),
                Choice::new("At a scene", Some("scene".into())),
                Choice::new("At an event", Some("event".into())),
                Choice::new("On a date", Some("date".into())),
            ]
        } else {
            vec![
                Choice::new("Ongoing (no end)", Some("none".into())),
                Choice::new("At a scene", Some("scene".into())),
                Choice::new("At an event", Some("event".into())),
                Choice::new("On a date", Some("date".into())),
            ]
        };
        let (init_kind, init_scene, init_event, init_date, init_cal) = match existing {
            Some(SpanAnchor::Scene(id)) => ("scene", Some(id.to_string()), None, String::new(), None),
            Some(SpanAnchor::Event(id)) => ("event", None, Some(id.to_string()), String::new(), None),
            Some(SpanAnchor::Date { at, calendar }) => {
                ("date", None, None, at.clone(), calendar.as_ref().map(Slug::to_string))
            }
            Some(SpanAnchor::Start) | None => ("none", None, None, String::new(), None),
        };
        let kind = choice_state(kind_choices, Some(init_kind.into()), window, cx);
        let scene_choices: Vec<Choice> = project
            .reading_order()
            .into_iter()
            .filter_map(|id| project.document(&id).map(|s| Choice::new(s.meta().title.clone(), Some(id.to_string()))))
            .collect();
        let default_scene = init_scene.or_else(|| scene_choices.first().and_then(|c| c.value.clone()));
        let scene = choice_state(scene_choices, default_scene, window, cx);
        let mut event_choices: Vec<Choice> = project
            .records::<Event>()
            .values()
            .map(|e| Choice::new(e.title.clone(), Some(e.id.to_string())))
            .collect();
        event_choices.sort_by_key(|c| c.label.to_lowercase());
        let default_event = init_event.or_else(|| event_choices.first().and_then(|c| c.value.clone()));
        let event = choice_state(event_choices, default_event, window, cx);
        let date = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. 1420-03-15").default_value(init_date));
        let init_cal_slug = init_cal.as_deref().and_then(|s| Slug::new(s).ok());
        let calendar = project.calendars().show_calendar_choice(init_cal_slug.as_ref()).then(|| {
            let cal_choices: Vec<Choice> = project
                .calendars()
                .date_calendar_options(init_cal_slug.as_ref())
                .into_iter()
                .map(|(id, cal)| Choice::new(cal.name.clone(), Some(id.to_string())))
                .collect();
            let default_cal = init_cal.unwrap_or_else(|| project.calendars().preferred_date_calendar().to_string());
            choice_state(cal_choices, Some(default_cal), window, cx)
        });
        AnchorControls { kind, scene, event, date, calendar }
    }

    pub(super) fn predicate_choices(project: &longhand_core::Project, category: &str) -> (Vec<Choice>, Option<PredicateDef>) {
        let preds = project.predicates().in_category(category);
        let first = preds.first().map(|p| (*p).clone());
        let choices = preds.into_iter().map(|p| Choice::new(p.label.clone(), Some(p.id.to_string()))).collect();
        (choices, first)
    }

    pub(super) fn target_choices_for(
        entities: &[EntityOpt],
        subject: Option<&Slug>,
        pred: Option<&PredicateDef>,
    ) -> Vec<Choice> {
        let mut out = vec![Choice::new("Choose entry…", None)];
        let preferred = pred.map(|p| p.target_types.as_slice()).unwrap_or(&[]);
        let (mut primary, mut secondary) = (Vec::new(), Vec::new());
        for ent in entities {
            if subject == Some(&ent.id) {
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

    pub(super) fn focus_initial(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode.is_none() {
            self.freeform.update(cx, |i, cx| i.focus(window, cx));
        } else if !self.pick_entity {
            self.target_text.update(cx, |i, cx| i.focus(window, cx));
        }
    }
}
