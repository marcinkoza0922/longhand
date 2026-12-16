//! Date fields: what is typed read as a date, the date as the app shows it
//! under the field, and one chosen in the date panel (`crate::date_panel`).

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::FieldKind;
use longhand_core::story::time::{Date, DateText, TimeSpec};
use serde_json::{Map, Value};

use super::{Control, EntitySheet, Field, fields};

impl EntitySheet {
    /// The value of a date field with `text` in it: the date it says, with
    /// its calendar if that isn't the novel's, or the text as it is, since a
    /// field can say "around the war" too.
    pub(super) fn read_date(&mut self, ix: usize, text: &str) -> Option<Value> {
        let field = self.fields.get_mut(ix)?;
        let text = text.trim();
        let calendars = &self.cards.calendars;
        if Date::parse(text).is_err() {
            let own = calendar(field.date_base.as_ref());
            let written = own.and_then(|own| calendars.read(text, Some(&own)).map(|date| (date, Some(own))));
            let written = written.or_else(|| {
                let date = calendars.read(text, None)?;
                let calendar = date.calendar.clone();
                Some((date, calendar))
            });
            if let Some((date, calendar)) = written.filter(|(date, _)| date.to.is_none()) {
                field.date_base = with_calendar(field.date_base.take(), calendar.as_ref());
                return fields::date_value(field.date_base.as_ref(), &date.from.to_string());
            }
        }
        fields::date_value(field.date_base.as_ref(), text)
    }

    /// A date field's date, if what it says is one.
    fn date_in(&self, field: &Field) -> Option<TimeSpec> {
        let text = fields::date_text(&fields::get(&self.meta, &field.def.key)?);
        Date::parse(&text).ok()?;
        let calendar = calendar(field.date_base.as_ref());
        Some(TimeSpec { at: Some(DateText(text)), calendar, ..TimeSpec::default() })
    }

    /// The date in a field as the app shows it, unless the field has it in
    /// those words, and whether it is one: the calendar may not have it.
    pub(super) fn date_shown(&self, field: &Field, cx: &App) -> Option<Result<String, String>> {
        let (FieldKind::Date, Control::Line(input)) = (field.def.kind, &field.control) else { return None };
        let date = self.date_in(field)?;
        let calendars = &self.cards.calendars;
        let shown = date.resolve(calendars, None).map(|span| calendars.format(&span, date.calendar.as_ref()));
        Some(shown).filter(|shown| shown.as_deref() != Ok(input.read(cx).value().trim()))
    }

    /// A date field's name and date, for the panel.
    pub fn date_field(&self, ix: usize) -> Option<(String, Option<TimeSpec>)> {
        let field = self.fields.get(ix)?;
        Some((fields::humanize(&field.def.key), self.date_in(field)))
    }

    /// Put a date in a field, as if it was typed there.
    pub fn set_date(&mut self, ix: usize, time: &TimeSpec, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(field), Some(at)) = (self.fields.get_mut(ix), &time.at) else { return };
        field.date_base = with_calendar(field.date_base.take(), time.calendar.as_ref());
        let Control::Line(input) = &field.control else { return };
        let (input, text) = (input.clone(), at.as_str().to_owned());
        input.update(cx, |input, cx| input.replace_all(text, window, cx));
    }
}

/// The calendar a date stored as a map names.
fn calendar(base: Option<&Map<String, Value>>) -> Option<Slug> {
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
