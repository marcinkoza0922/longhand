//! Validation and display formatting for time-spanned field changes on an
//! entity sheet or typed note.

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{ChangeAnchor, FieldChange, FieldDef, FieldKind};
use serde_json::{Map, Value};

use super::ChangeDraft;
use crate::sheet::{ChoiceState, EntitySheet, dates, fields};

impl EntitySheet {
    pub(super) fn validate_change_draft(&self, draft: &ChangeDraft, cx: &App) -> Result<FieldChange, String> {
        let from = self.read_anchor(
            "From",
            &draft.from_kind,
            &draft.from_date,
            draft.from_cal.as_ref(),
            &draft.from_event,
            &draft.from_scene,
            cx,
        )?;
        let until_kind = draft.until_kind.read(cx).selected_value().cloned().flatten();
        let until = match until_kind {
            None => None,
            Some(_) => Some(self.read_anchor(
                "Until",
                &draft.until_kind,
                &draft.until_date,
                draft.until_cal.as_ref(),
                &draft.until_event,
                &draft.until_scene,
                cx,
            )?),
        };
        let value = self.read_change_value(draft, cx)?;
        let note = draft.note.read(cx).value().trim().to_owned();
        Ok(FieldChange { field: draft.field.clone(), from, until, value, note })
    }

    #[expect(clippy::too_many_arguments, reason = "anchor editor splits date/calendar/event/scene controls")]
    fn read_anchor(
        &self,
        label: &str,
        kind_select: &Entity<ChoiceState>,
        date_input: &Entity<InputState>,
        cal_select: Option<&Entity<ChoiceState>>,
        event_select: &Entity<ChoiceState>,
        scene_select: &Entity<ChoiceState>,
        cx: &App,
    ) -> Result<ChangeAnchor, String> {
        let kind = kind_select.read(cx).selected_value().cloned().flatten().unwrap_or_else(|| "date".into());
        match kind.as_str() {
            "event" => {
                let id = event_select
                    .read(cx)
                    .selected_value()
                    .cloned()
                    .flatten()
                    .ok_or_else(|| format!("{label} event is required."))?;
                let slug = Slug::new(&id).map_err(|e| format!("{label} event: {e}"))?;
                Ok(ChangeAnchor::Event { event: slug })
            }
            "scene" => {
                let id = scene_select
                    .read(cx)
                    .selected_value()
                    .cloned()
                    .flatten()
                    .ok_or_else(|| format!("{label} scene is required."))?;
                let slug = Slug::new(&id).map_err(|e| format!("{label} scene: {e}"))?;
                Ok(ChangeAnchor::Scene { scene: slug })
            }
            _ => {
                let at = date_input.read(cx).value().trim().to_owned();
                if at.is_empty() {
                    return Err(format!("{label} date is required."));
                }
                let chosen = cal_select
                    .and_then(|sel| sel.read(cx).selected_value().cloned().flatten())
                    .and_then(|s| Slug::new(&s).ok())
                    .unwrap_or_else(|| self.cards.calendars.preferred_date_calendar().clone());
                let cal = (chosen != *self.cards.calendars.default_id()).then_some(chosen);
                self.cards.calendars.span(&at, cal.as_ref()).map_err(|e| format!("{label} date: {e}"))?;
                Ok(ChangeAnchor::Date { at, calendar: cal })
            }
        }
    }

    fn read_change_value(&self, draft: &ChangeDraft, cx: &App) -> Result<Value, String> {
        let def = self.field_def(&draft.field);
        let kind = def.map(|d| d.kind).unwrap_or(FieldKind::Text);
        let multiple = def.is_some_and(|d| d.multiple);

        if let Some(choice) = &draft.value_choice {
            let selected = choice.read(cx).selected_value().cloned().flatten();
            return Ok(match (kind, selected) {
                (_, None) => Value::Null,
                (FieldKind::Bool, Some(s)) => Value::Bool(s == "true"),
                (_, Some(s)) => Value::String(s),
            });
        }
        let text = draft.value_input.as_ref().map(|i| i.read(cx).value().to_string()).unwrap_or_default();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(Value::Null);
        }
        match kind {
            FieldKind::Number => match def {
                Some(def) => Ok(fields::number(def, trimmed)?.unwrap_or(Value::Null)),
                None => Ok(fields::parse_number(trimmed)?.unwrap_or(Value::Null)),
            },
            FieldKind::Quantity => Ok(fields::parse_quantity(trimmed)?.unwrap_or(Value::Null)),
            FieldKind::List => {
                let items: Vec<&str> = trimmed.split(',').collect();
                Ok(fields::list_value(items).unwrap_or(Value::Null))
            }
            FieldKind::Enum | FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread if multiple => {
                let items: Vec<&str> = trimmed.split(',').collect();
                Ok(fields::list_value(items).unwrap_or(Value::Null))
            }
            FieldKind::Date => {
                let chosen = draft
                    .value_cal
                    .as_ref()
                    .and_then(|s| s.read(cx).selected_value().cloned().flatten())
                    .and_then(|s| Slug::new(&s).ok())
                    .unwrap_or_else(|| self.cards.calendars.preferred_date_calendar().clone());
                let cal = (chosen != *self.cards.calendars.default_id()).then_some(chosen);
                Ok(match cal {
                    Some(cal) => {
                        let mut map = Map::new();
                        map.insert("at".into(), Value::String(trimmed.to_owned()));
                        map.insert("calendar".into(), Value::String(cal.to_string()));
                        Value::Object(map)
                    }
                    None => Value::String(trimmed.to_owned()),
                })
            }
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Bool
            | FieldKind::Enum
            | FieldKind::Ref
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Time
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => Ok(Value::String(trimmed.to_owned())),
        }
    }

    pub(super) fn field_def(&self, key: &str) -> Option<&FieldDef> {
        self.fields.iter().find(|f| f.def.key == key).map(|f| &f.def)
    }

    pub(in crate::sheet) fn format_anchor(&self, anchor: &ChangeAnchor) -> String {
        match anchor {
            ChangeAnchor::Date { at, calendar } => match self.cards.calendars.span(at, calendar.as_ref()) {
                Ok(span) => self.cards.calendars.format(&span, calendar.as_ref()),
                Err(_) => match calendar {
                    Some(cal) => format!("{at} ({cal})"),
                    None => at.clone(),
                },
            },
            ChangeAnchor::Event { event } => self
                .story
                .events
                .iter()
                .find(|(id, _)| id == event.as_str())
                .map_or_else(|| format!("{event} (missing)"), |(_, title)| title.clone()),
            ChangeAnchor::Scene { scene } => self
                .story
                .scenes
                .iter()
                .find(|(id, _)| id == scene.as_str())
                .map_or_else(|| format!("{scene} (missing)"), |(_, title)| title.clone()),
        }
    }

    pub(in crate::sheet) fn format_change_value(&self, field_key: &str, value: &Value) -> String {
        if value.is_null() {
            return "(cleared)".into();
        }
        let def = self.field_def(field_key);
        let kind = def.map(|d| d.kind).unwrap_or(FieldKind::Text);
        match kind {
            FieldKind::Bool => match value.as_bool() {
                Some(true) => "Yes".into(),
                Some(false) => "No".into(),
                None => fields::scalar_text(value),
            },
            FieldKind::Ref => {
                let ids = fields::ref_ids(Some(value));
                if ids.is_empty() {
                    return "(cleared)".into();
                }
                ids.into_iter()
                    .map(|id| {
                        Slug::new(&id)
                            .ok()
                            .and_then(|s| self.cards.get(&s))
                            .map_or(id, |c| c.name.clone())
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            FieldKind::Scene | FieldKind::Section | FieldKind::Thread => {
                let ids = fields::ref_ids(Some(value));
                let targets = self.fields.iter().find(|f| f.def.key == field_key).map(|f| f.targets.as_slice());
                ids.into_iter()
                    .map(|id| {
                        targets
                            .and_then(|t| t.iter().find(|(k, _)| k == &id))
                            .map_or(id, |(_, title)| title.clone())
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            FieldKind::Date => {
                let at = fields::date_text(value);
                let cal = dates::calendar(fields::date_base(Some(value)).as_ref());
                self.cards.calendars.span(&at, cal.as_ref()).map_or(at, |span| {
                    self.cards.calendars.format(&span, cal.as_ref())
                })
            }
            FieldKind::Time => serde_json::from_value::<longhand_core::story::time::TimeSpec>(value.clone())
                .map_or_else(|_| fields::scalar_text(value), |spec| {
                    crate::story::time_text::format(&spec, |_| false)
                }),
            FieldKind::Quantity => fields::quantity_text(value),
            FieldKind::List => fields::list_text(value),
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Enum
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => {
                if value.is_array() {
                    fields::list_text(value)
                } else {
                    fields::scalar_text(value)
                }
            }
        }
    }

    pub(in crate::sheet) fn changes_for_field(&self, key: &str) -> Vec<(usize, &FieldChange)> {
        self.meta.changes.iter().enumerate().filter(|(_, c)| c.field == key).collect()
    }
}
