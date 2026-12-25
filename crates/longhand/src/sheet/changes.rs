//! Time-spanned field changes on an entity sheet (or typed note): inline
//! draft editing, mutations, and "View as of…" story-point preview.

use gpui_kit::component::input::InputState;
use gpui_kit::component::select::SelectEvent;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{ChangeAnchor, FieldKind, ResolvedEntity, StoryPoint, is_name_field};
use serde_json::Value;

use super::{Choice, ChoiceState, EntitySheet, EntitySheetEvent, choice_state, dates, fields};
use crate::picker::{Picker, PickerItem};

mod render;
mod validate;

/// Lightweight lists of project events and scenes for anchor pickers.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct StoryChoices {
    pub events: Vec<(String, String)>,
    pub scenes: Vec<(String, String)>,
}

/// Active "View as of…" preview state on the sheet.
pub(super) struct PreviewState {
    pub label: String,
    pub point: StoryPoint,
    pub resolved: ResolvedEntity,
}

/// In-progress inline editor for adding or editing one timed change.
pub(super) struct ChangeDraft {
    pub field: String,
    pub index: Option<usize>,
    pub from_kind: Entity<ChoiceState>,
    pub from_date: Entity<InputState>,
    pub from_cal: Option<Entity<ChoiceState>>,
    pub from_event: Entity<ChoiceState>,
    pub from_scene: Entity<ChoiceState>,
    pub until_kind: Entity<ChoiceState>,
    pub until_date: Entity<InputState>,
    pub until_cal: Option<Entity<ChoiceState>>,
    pub until_event: Entity<ChoiceState>,
    pub until_scene: Entity<ChoiceState>,
    pub value_input: Option<Entity<InputState>>,
    pub value_choice: Option<Entity<ChoiceState>>,
    pub value_cal: Option<Entity<ChoiceState>>,
    pub note: Entity<InputState>,
    pub error: Option<SharedString>,
    _subs: Vec<Subscription>,
}

type ChangeValueControls = (Option<Entity<InputState>>, Option<Entity<ChoiceState>>, Option<Entity<ChoiceState>>);

impl EntitySheet {
    /// Active "View as of…" story point, if any.
    pub fn preview_point(&self) -> Option<&StoryPoint> {
        self.preview.as_ref().map(|p| &p.point)
    }

    /// Set or clear the "View as of…" preview resolved by the workspace.
    pub fn set_preview(&mut self, preview: Option<(String, StoryPoint, ResolvedEntity)>, cx: &mut Context<Self>) {
        self.preview = preview.map(|(label, point, resolved)| PreviewState { label, point, resolved });
        cx.notify();
    }

    /// Open a picker to preview this sheet as of any event or scene (or reset
    /// to base values).
    pub(super) fn pick_preview_point(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut points: Vec<Option<StoryPoint>> = vec![None];
        let mut items = vec![PickerItem::new("Base values (all)").detail("Clear preview")];
        for (id, title) in &self.story.events {
            if let Ok(slug) = Slug::new(id) {
                points.push(Some(StoryPoint::Event(slug)));
                items.push(PickerItem::new(title.clone()).detail("Event"));
            }
        }
        for (id, title) in &self.story.scenes {
            if let Ok(slug) = Slug::new(id) {
                points.push(Some(StoryPoint::Scene(slug)));
                items.push(PickerItem::new(title.clone()).detail("Scene"));
            }
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "View entry as of…",
            items,
            move |ix, _, cx| {
                if let Some(point) = points.get(ix).cloned() {
                    this.update(cx, |_, cx| cx.emit(EntitySheetEvent::PreviewAt(point))).ok();
                }
            },
            window,
            cx,
        );
    }

    /// Open the inline editor to add a new timed change on `field_key`, or
    /// edit `meta.changes[index]`.
    pub(super) fn open_change_editor(
        &mut self,
        field_key: String,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = index.and_then(|i| self.meta.changes.get(i)).cloned();
        let default_cal = self.cards.calendars.preferred_date_calendar().to_string();
        let mut subs = Vec::new();
        let sub_select = |select: &Entity<ChoiceState>, subs: &mut Vec<Subscription>, cx: &mut Context<Self>| {
            subs.push(cx.subscribe(select, |_, _, _: &SelectEvent<Vec<Choice>>, cx| cx.notify()));
        };

        let from_kinds = vec![
            Choice::new("Event", Some("event".into())),
            Choice::new("Scene", Some("scene".into())),
            Choice::new("Date", Some("date".into())),
        ];
        let until_kinds = vec![
            Choice::new("None (onward)", None),
            Choice::new("Event", Some("event".into())),
            Choice::new("Scene", Some("scene".into())),
            Choice::new("Date", Some("date".into())),
        ];

        let default_from_kind = if !self.story.events.is_empty() {
            "event"
        } else if !self.story.scenes.is_empty() {
            "scene"
        } else {
            "date"
        };
        let (f_kind, f_date_v, f_cal_v, f_ev_v, f_sc_v) = match existing.as_ref().map(|c| &c.from) {
            Some(ChangeAnchor::Date { at, calendar }) => (
                "date",
                at.clone(),
                calendar.as_ref().map_or_else(|| default_cal.clone(), ToString::to_string),
                self.story.events.first().map(|(id, _)| id.clone()),
                self.story.scenes.first().map(|(id, _)| id.clone()),
            ),
            Some(ChangeAnchor::Event { event }) => (
                "event",
                String::new(),
                default_cal.clone(),
                Some(event.to_string()),
                self.story.scenes.first().map(|(id, _)| id.clone()),
            ),
            Some(ChangeAnchor::Scene { scene }) => (
                "scene",
                String::new(),
                default_cal.clone(),
                self.story.events.first().map(|(id, _)| id.clone()),
                Some(scene.to_string()),
            ),
            None => (
                default_from_kind,
                String::new(),
                default_cal.clone(),
                self.story.events.first().map(|(id, _)| id.clone()),
                self.story.scenes.first().map(|(id, _)| id.clone()),
            ),
        };
        let (u_kind, u_date_v, u_cal_v, u_ev_v, u_sc_v) = match existing.as_ref().and_then(|c| c.until.as_ref()) {
            Some(ChangeAnchor::Date { at, calendar }) => (
                Some("date".to_owned()),
                at.clone(),
                calendar.as_ref().map_or_else(|| default_cal.clone(), ToString::to_string),
                self.story.events.first().map(|(id, _)| id.clone()),
                self.story.scenes.first().map(|(id, _)| id.clone()),
            ),
            Some(ChangeAnchor::Event { event }) => (
                Some("event".to_owned()),
                String::new(),
                default_cal.clone(),
                Some(event.to_string()),
                self.story.scenes.first().map(|(id, _)| id.clone()),
            ),
            Some(ChangeAnchor::Scene { scene }) => (
                Some("scene".to_owned()),
                String::new(),
                default_cal.clone(),
                self.story.events.first().map(|(id, _)| id.clone()),
                Some(scene.to_string()),
            ),
            None => (
                None,
                String::new(),
                default_cal.clone(),
                self.story.events.first().map(|(id, _)| id.clone()),
                self.story.scenes.first().map(|(id, _)| id.clone()),
            ),
        };

        let build_cal = |selected: &str, window: &mut Window, cx: &mut Context<Self>| {
            let stored = Slug::new(selected).ok();
            self.cards.calendars.show_calendar_choice(stored.as_ref()).then(|| {
                let choices = dates::calendar_choices(&self.cards.calendars, stored.as_ref());
                choice_state(choices, Some(selected.to_owned()), window, cx)
            })
        };
        let event_choices = |selected: Option<&str>| make_story_choices(&self.story.events, selected, "No events");
        let scene_choices = |selected: Option<&str>| make_story_choices(&self.story.scenes, selected, "No scenes");

        let from_kind = choice_state(from_kinds, Some(f_kind.into()), window, cx);
        sub_select(&from_kind, &mut subs, cx);
        let from_date = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD").default_value(f_date_v));
        let from_cal = build_cal(&f_cal_v, window, cx);
        let from_event = choice_state(event_choices(f_ev_v.as_deref()), f_ev_v, window, cx);
        let from_scene = choice_state(scene_choices(f_sc_v.as_deref()), f_sc_v, window, cx);

        let until_kind = choice_state(until_kinds, u_kind, window, cx);
        sub_select(&until_kind, &mut subs, cx);
        let until_date = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD").default_value(u_date_v));
        let until_cal = build_cal(&u_cal_v, window, cx);
        let until_event = choice_state(event_choices(u_ev_v.as_deref()), u_ev_v, window, cx);
        let until_scene = choice_state(scene_choices(u_sc_v.as_deref()), u_sc_v, window, cx);

        let existing_val = existing.as_ref().map(|c| &c.value);
        let (value_input, value_choice, value_cal) =
            self.build_change_value_controls(&field_key, existing_val, window, cx);
        let note_text = existing.as_ref().map(|c| c.note.clone()).unwrap_or_default();
        let note =
            cx.new(|cx| InputState::new(window, cx).placeholder("Optional reason (e.g. Married)").default_value(note_text));

        self.editing_change = Some(ChangeDraft {
            field: field_key,
            index,
            from_kind,
            from_date,
            from_cal,
            from_event,
            from_scene,
            until_kind,
            until_date,
            until_cal,
            until_event,
            until_scene,
            value_input,
            value_choice,
            value_cal,
            note,
            error: None,
            _subs: subs,
        });
        cx.notify();
    }

    fn build_change_value_controls(
        &self,
        field_key: &str,
        existing: Option<&Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ChangeValueControls {
        let def = self.field_def(field_key);
        let kind = def.map(|d| d.kind).unwrap_or(FieldKind::Text);
        let multiple = def.is_some_and(|d| d.multiple);

        match kind {
            FieldKind::Enum if !multiple && !def.is_some_and(|d| d.allow_custom) => {
                let mut choices = vec![Choice::new("Clear (none)", None)];
                if let Some(def) = def {
                    choices.extend(def.options.iter().map(|o| Choice::new(o.clone(), Some(o.clone()))));
                }
                let selected = existing.and_then(Value::as_str).map(str::to_owned);
                (None, Some(choice_state(choices, selected, window, cx)), None)
            }
            FieldKind::Bool => {
                let choices = vec![
                    Choice::new("Clear (none)", None),
                    Choice::new("Yes", Some("true".into())),
                    Choice::new("No", Some("false".into())),
                ];
                let selected = existing.and_then(Value::as_bool).map(|b| b.to_string());
                (None, Some(choice_state(choices, selected, window, cx)), None)
            }
            FieldKind::Ref if !multiple => {
                let to = def.and_then(|d| d.to.as_ref());
                let mut choices = vec![Choice::new("Clear (none)", None)];
                let mut cards: Vec<_> = self
                    .cards
                    .values()
                    .filter(|c| to.is_none_or(|t| c.matches_type(t)))
                    .filter(|c| c.id != self.meta.id)
                    .collect();
                cards.sort_by_key(|c| c.name.to_lowercase());
                choices.extend(cards.into_iter().map(|c| Choice::new(c.name.clone(), Some(c.id.to_string()))));
                let selected = existing.and_then(Value::as_str).map(str::to_owned);
                (None, Some(choice_state(choices, selected, window, cx)), None)
            }
            FieldKind::Scene | FieldKind::Section | FieldKind::Thread if !multiple => {
                let mut choices = vec![Choice::new("Clear (none)", None)];
                if let Some(field) = self.fields.iter().find(|f| f.def.key == field_key) {
                    choices.extend(field.targets.iter().map(|(id, title)| Choice::new(title.clone(), Some(id.clone()))));
                }
                let selected = existing.and_then(Value::as_str).map(str::to_owned);
                (None, Some(choice_state(choices, selected, window, cx)), None)
            }
            FieldKind::Date => {
                let text = existing.filter(|v| !v.is_null()).map(fields::date_text).unwrap_or_default();
                let stored_cal = dates::calendar(fields::date_base(existing).as_ref());
                let input =
                    cx.new(|cx| InputState::new(window, cx).placeholder("Date (blank to clear)").default_value(text));
                let cal = self.cards.calendars.show_calendar_choice(stored_cal.as_ref()).then(|| {
                    let cal_choices = dates::calendar_choices(&self.cards.calendars, stored_cal.as_ref());
                    let selected_cal = stored_cal
                        .unwrap_or_else(|| self.cards.calendars.preferred_date_calendar().clone())
                        .to_string();
                    choice_state(cal_choices, Some(selected_cal), window, cx)
                });
                (Some(input), None, cal)
            }
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Time
            | FieldKind::List
            | FieldKind::Enum
            | FieldKind::Ref
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => {
                let text = match existing {
                    None | Some(Value::Null) => String::new(),
                    Some(v) if kind == FieldKind::Quantity => fields::quantity_text(v),
                    Some(v @ Value::Array(_)) => fields::list_text(v),
                    Some(v) => fields::scalar_text(v),
                };
                let placeholder = if kind == FieldKind::List || multiple {
                    "Comma-separated values (blank to clear)"
                } else {
                    "New value (leave blank to clear)"
                };
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text));
                (Some(input), None, None)
            }
        }
    }

    pub(super) fn cancel_change_editor(&mut self, cx: &mut Context<Self>) {
        self.editing_change = None;
        cx.notify();
    }

    pub(super) fn save_change_editor(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.editing_change.as_ref() else { return };
        let built = self.validate_change_draft(draft, cx);
        match built {
            Ok(change) => {
                let field = change.field.clone();
                let index = draft.index;
                match index {
                    Some(ix) if ix < self.meta.changes.len() => {
                        if let Some(slot) = self.meta.changes.get_mut(ix) {
                            *slot = change;
                        }
                    }
                    _ => self.meta.changes.push(change),
                }
                self.editing_change = None;
                self.notify_change_mutated(&field, cx);
            }
            Err(msg) => {
                if let Some(draft) = &mut self.editing_change {
                    draft.error = Some(msg.into());
                }
                cx.notify();
            }
        }
    }

    pub(super) fn remove_change(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.meta.changes.len() {
            return;
        }
        let removed = self.meta.changes.remove(index);
        if self.editing_change.as_ref().and_then(|d| d.index) == Some(index) {
            self.editing_change = None;
        }
        if self.meta.changes.is_empty() {
            self.preview = None;
        }
        self.notify_change_mutated(&removed.field, cx);
    }

    fn notify_change_mutated(&mut self, field: &str, cx: &mut Context<Self>) {
        let name_field = is_name_field(field) && self.note.is_none();
        if name_field {
            self.editing_names = true;
        }
        cx.emit(EntitySheetEvent::Changed);
        if name_field {
            self.editing_names = false;
            cx.emit(EntitySheetEvent::NamesFinished);
        }
        if let Some(point) = self.preview.as_ref().map(|p| p.point.clone()) {
            cx.emit(EntitySheetEvent::PreviewAt(Some(point)));
        }
        cx.notify();
    }
}

fn make_story_choices(items: &[(String, String)], selected: Option<&str>, empty_label: &str) -> Vec<Choice> {
    let mut choices: Vec<Choice> =
        items.iter().map(|(id, title)| Choice::new(title.clone(), Some(id.clone()))).collect();
    if let Some(sel) = selected
        && !items.iter().any(|(id, _)| id == sel)
    {
        choices.push(Choice::new(format!("{sel} (missing)"), Some(sel.to_owned())));
    }
    if choices.is_empty() {
        choices.push(Choice::new(empty_label.to_owned(), None));
    }
    choices
}
