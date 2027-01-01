//! Date fields: what is typed read as a date, the calendar chosen for the
//! field, the date as the app shows it under the field, and one chosen in the
//! date panel (`crate::date_panel`).

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::FieldKind;
use longhand_core::story::Calendars;
use longhand_core::story::time::{Date, DateText, TimeSpec};
use serde_json::{Map, Value};

use super::{Choice, Control, EntitySheet, Field, fields};

impl EntitySheet {
    /// The value of a date field with `text` in it: the date it says, with
    /// its calendar if that isn't the novel's, or the text as it is, since a
    /// field can say "around the war" too.
    pub(super) fn read_date(
        &mut self,
        ix: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Value> {
        let text = text.trim();
        let calendars = self.cards.calendars.clone();
        let default_id = calendars.default_id().clone();
        let preferred_id = calendars.preferred_date_calendar().clone();
        let field = self.fields.get_mut(ix)?;
        if Date::parse(text).is_err() {
            let own = calendar(field.date_base.as_ref());
            let preferred = own.clone().or_else(|| (preferred_id != default_id).then_some(preferred_id.clone()));
            let written = preferred
                .as_ref()
                .and_then(|cal| calendars.read(text, Some(cal)).map(|date| (date, Some(cal.clone()))));
            let written = written.or_else(|| {
                let date = calendars.read(text, None)?;
                let calendar = date.calendar.clone();
                Some((date, calendar))
            });
            if let Some((date, cal)) = written.filter(|(date, _)| date.to.is_none()) {
                let stored = cal.filter(|c| *c != default_id);
                field.date_base = with_calendar(field.date_base.take(), stored.as_ref());
                let selected = stored.unwrap_or(default_id).to_string();
                if let Some(select) = &field.date_calendar {
                    select.update(cx, |s, cx| s.set_selected_value(&Some(selected), window, cx));
                }
                return fields::date_value(field.date_base.as_ref(), &date.from.to_string());
            }
        } else if calendar(field.date_base.as_ref()).is_none() && preferred_id != default_id {
            field.date_base = with_calendar(field.date_base.take(), Some(&preferred_id));
        }
        fields::date_value(field.date_base.as_ref(), text)
    }

    /// The writer picked a calendar from a date field's dropdown.
    pub(super) fn calendar_changed(&mut self, ix: usize, chosen: Option<String>, cx: &mut Context<Self>) {
        let Some(id) = chosen.and_then(|s| Slug::new(s).ok()) else { return };
        let default_id = self.cards.calendars.default_id().clone();
        let stored = (id != default_id).then_some(id);
        let (key, text, base) = {
            let Some(field) = self.fields.get_mut(ix) else { return };
            field.date_base = with_calendar(field.date_base.take(), stored.as_ref());
            let Control::Line(input) = &field.control else { return };
            let text = input.read(cx).value().to_string();
            (field.def.key.clone(), text, field.date_base.clone())
        };
        if !text.trim().is_empty() {
            let value = fields::date_value(base.as_ref(), &text);
            self.apply(&key, value, cx);
        } else {
            cx.notify();
        }
    }

    /// Refresh every date field's calendar dropdown after the project's
    /// calendars change, showing or hiding it based on whether the project has
    /// more than one calendar.
    pub(super) fn refresh_date_calendars(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::select::SelectEvent;

        let calendars = self.cards.calendars.clone();
        let preferred_id = calendars.preferred_date_calendar().clone();
        let mut new_subs = Vec::new();
        for (ix, field) in self.fields.iter_mut().enumerate() {
            if field.def.kind != FieldKind::Date {
                continue;
            }
            let current = calendar(field.date_base.as_ref());
            if !calendars.show_calendar_choice(current.as_ref()) {
                field.date_calendar = None;
                continue;
            }
            let choices = calendar_choices(&calendars, current.as_ref());
            let selected = Some(current.as_ref().unwrap_or(&preferred_id).to_string());
            if let Some(select) = &field.date_calendar {
                select.update(cx, |s, cx| {
                    s.set_items(choices, window, cx);
                    s.set_selected_value(&selected, window, cx);
                });
            } else {
                let select = super::choice_state(choices, selected, window, cx);
                let sub = cx.subscribe(&select, move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.calendar_changed(ix, value.clone().flatten(), cx);
                });
                field.date_calendar = Some(select);
                new_subs.push(sub);
            }
        }
        self.form_subscriptions.extend(new_subs);
    }

    /// Parse a `FieldKind::Time` value (story time: exact date, range, or relative).
    pub(super) fn read_time(&self, ix: usize, text: &str) -> Result<Option<Value>, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let existing = self
            .fields
            .get(ix)
            .and_then(|f| fields::get(&self.meta, &f.def.key))
            .and_then(|v| serde_json::from_value::<TimeSpec>(v).ok());
        let is_document = |id: &str| self.story.scenes.iter().any(|(s, _)| s == id);
        let mut spec = crate::story::time_text::parse(trimmed, &self.cards.calendars, is_document)?;
        if let Some(prev) = existing {
            spec.extra = prev.extra;
        }
        serde_json::to_value(spec).map(Some).map_err(|e| e.to_string())
    }

    /// A date or time field's spec, if present.
    fn date_in(&self, field: &Field) -> Option<TimeSpec> {
        if field.def.kind == FieldKind::Time {
            let value = fields::get(&self.meta, &field.def.key)?;
            return serde_json::from_value::<TimeSpec>(value).ok();
        }
        let text = fields::date_text(&fields::get(&self.meta, &field.def.key)?);
        Date::parse(&text).ok()?;
        let calendar = calendar(field.date_base.as_ref());
        Some(TimeSpec { at: Some(DateText(text)), calendar, ..TimeSpec::default() })
    }

    /// The date in a field as the app shows it, unless the field has it in
    /// those words, and whether it is one: the calendar may not have it.
    pub(super) fn date_shown(&self, field: &Field, cx: &App) -> Option<Result<String, String>> {
        let Control::Line(input) = &field.control else { return None };
        if !matches!(field.def.kind, FieldKind::Date | FieldKind::Time) {
            return None;
        }
        let date = self.date_in(field)?;
        let calendars = &self.cards.calendars;
        if date.reference().is_some() {
            return None;
        }
        let shown = date.resolve(calendars, None).map(|span| calendars.format(&span, date.calendar.as_ref()));
        Some(shown).filter(|shown| shown.as_deref() != Ok(input.read(cx).value().trim()))
    }

    /// A date or story-time field's name, spec, and whether it supports full story time.
    pub fn date_field(&self, ix: usize) -> Option<(String, Option<TimeSpec>)> {
        let field = self.fields.get(ix)?;
        let time = self.date_in(field).or_else(|| {
            let cal = calendar(field.date_base.as_ref())?;
            Some(TimeSpec { calendar: Some(cal), ..TimeSpec::default() })
        });
        Some((field.def.label(), time))
    }

    pub fn is_time_field(&self, ix: usize) -> bool {
        self.fields.get(ix).is_some_and(|f| f.def.kind == FieldKind::Time)
    }

    /// Put a date or story time in a field, as if it was typed there.
    pub fn set_date(&mut self, ix: usize, time: &TimeSpec, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_time_field(ix) {
            let Some(field) = self.fields.get(ix) else { return };
            let Control::Line(input) = &field.control else { return };
            let is_document = |id: &str| self.story.scenes.iter().any(|(s, _)| s == id);
            let (input, text) = (input.clone(), crate::story::time_text::format(time, is_document));
            input.update(cx, |input, cx| input.replace_all(text, window, cx));
            return;
        }
        let default_id = self.cards.calendars.default_id().clone();
        let (Some(field), Some(at)) = (self.fields.get_mut(ix), &time.at) else { return };
        field.date_base = with_calendar(field.date_base.take(), time.calendar.as_ref());
        if let Some(select) = &field.date_calendar {
            let selected = Some(time.calendar.as_ref().unwrap_or(&default_id).to_string());
            select.update(cx, |s, cx| s.set_selected_value(&selected, window, cx));
        }
        let Control::Line(input) = &field.control else { return };
        let (input, text) = (input.clone(), at.as_str().to_owned());
        input.update(cx, |input, cx| input.replace_all(text, window, cx));
    }
}

/// Choices for a date field's calendar dropdown: the project's calendars
/// (preferred first), plus a missing stored calendar so it isn't silently lost.
pub(super) fn calendar_choices(calendars: &Calendars, current: Option<&Slug>) -> Vec<Choice> {
    let mut choices: Vec<Choice> = calendars
        .date_calendar_options(current)
        .into_iter()
        .map(|(id, cal)| Choice::new(cal.name.clone(), Some(id.to_string())))
        .collect();
    if let Some(id) = current.filter(|id| calendars.get(id).is_none()) {
        choices.push(Choice::new(format!("{id} (missing)"), Some(id.to_string())));
    }
    choices
}

/// The calendar a date stored as a map names.
pub(super) fn calendar(base: Option<&Map<String, Value>>) -> Option<Slug> {
    base?.get("calendar")?.as_str().and_then(|id| Slug::new(id).ok())
}

/// The map to store a date in for a calendar: none is needed for the
/// novel's own, unless the map says something else too.
fn with_calendar(base: Option<Map<String, Value>>, calendar: Option<&Slug>) -> Option<Map<String, Value>> {
    let mut base = base.unwrap_or_default();
    match calendar {
        Some(id) => {
            base.insert("calendar".into(), Value::String(id.to_string()));
        }
        None => {
            base.remove("calendar");
        }
    }
    base.keys().any(|key| key != "at").then_some(base)
}
