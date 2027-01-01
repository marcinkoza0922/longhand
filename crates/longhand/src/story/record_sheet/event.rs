//! An event's form: title (in the header), time, summary, participants,
//! location, threads, depicted in, leads to.

use std::collections::BTreeMap;

use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::*;
use longhand_core::story::time::{TimeRef, TimeSpec};
use longhand_core::story::Event;

use super::{Form, ListField, Lookup, RecordSheet};
use crate::date_panel;
use crate::sheet::form_row;
use crate::story::{StoryEvent, time_text};

pub struct EventForm {
    pub record: Event,
    pub time: Entity<InputState>,
    /// Why the time's text isn't applied: it doesn't parse.
    pub time_error: Option<String>,
    /// The time as resolved (the date to show), or why it doesn't resolve;
    /// `None` without a time.
    pub resolved: Option<Result<String, String>>,
    pub summary: Entity<TextareaState>,
    /// The keys of the time the text can't say, as loaded: kept through
    /// edits, even after the field was emptied on the way to a new time.
    time_extra: BTreeMap<String, serde_json::Value>,
}

impl EventForm {
    pub fn new(
        record: Event,
        lookup: &Lookup,
        subscriptions: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<RecordSheet>,
    ) -> Self {
        let text = record.time.as_ref().map(|time| time_text::format(time, |id| lookup.is_document(id))).unwrap_or_default();
        let time = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("1182-03-14T18:00, 1157-05 to 1157-07, after an-event + 2d")
                .default_value(text)
        });
        subscriptions.push(cx.subscribe(&time, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.time_edited(cx);
            }
        }));
        let summary = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 12)
                .placeholder("What happens")
                .default_value(record.summary.clone())
        });
        subscriptions.push(cx.subscribe(&summary, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.event_summary_edited(cx);
            }
        }));
        let time_extra = record.time.as_ref().map(|t| t.extra.clone()).unwrap_or_default();
        let mut form = Self { record, time, time_error: None, resolved: None, summary, time_extra };
        form.refresh_time(lookup);
        form
    }

    /// Resolve the record's time again (after the project changed).
    pub fn refresh_time(&mut self, lookup: &Lookup) {
        let own = TimeRef::Event(self.record.id.clone());
        self.resolved = self.record.time.as_ref().map(|time| lookup.describe(time, Some(&own)));
    }
}

impl RecordSheet {
    fn event_form(&mut self) -> Option<&mut EventForm> {
        match &mut self.form {
            Form::Event(f) => Some(f),
            Form::Fact(_) | Form::Thread(_) => None,
        }
    }

    fn time_edited(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.event_form() else { return };
        let text = form.time.read(cx).value().to_string();
        let parsed = match text.trim() {
            "" => Ok(None),
            text => time_text::parse(text, self.lookup.calendars(), |id| self.lookup.is_document(id)).map(Some),
        };
        let Form::Event(form) = &mut self.form else { return };
        match parsed {
            Ok(mut time) => {
                // Keys the text can't say stay as they were.
                if let Some(time) = &mut time {
                    time.extra = form.time_extra.clone();
                }
                form.time_error = None;
                self.modify(cx, |form| {
                    if let Form::Event(f) = form {
                        f.record.time = time;
                    }
                });
                if let Self { form: Form::Event(form), lookup, .. } = self {
                    form.refresh_time(lookup);
                }
            }
            Err(message) => form.time_error = Some(message),
        }
        cx.notify();
    }

    /// The event's time as it stands, for the panel that chooses one.
    pub fn time(&self) -> Option<(TimeRef, Option<TimeSpec>)> {
        match &self.form {
            Form::Event(form) => Some((TimeRef::Event(form.record.id.clone()), form.record.time.clone())),
            Form::Fact(_) | Form::Thread(_) => None,
        }
    }

    /// Put a time in the event's field, as if it was typed there.
    pub fn set_time(&mut self, time: &TimeSpec, window: &mut Window, cx: &mut Context<Self>) {
        let text = time_text::format(time, |id| self.lookup.is_document(id));
        let Some(input) = self.event_form().map(|form| form.time.clone()) else { return };
        input.update(cx, |input, cx| input.replace_all(text, window, cx));
    }

    fn event_summary_edited(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.event_form() else { return };
        let text = form.summary.read(cx).value().trim().to_owned();
        self.modify(cx, |form| {
            if let Form::Event(f) = form {
                f.record.summary = text;
            }
        });
    }
}

pub(super) fn render(sheet: &mut RecordSheet, cx: &mut Context<RecordSheet>) -> AnyElement {
    let Form::Event(form) = &sheet.form else { unreachable!("an event's sheet") };
    let theme = cx.theme();
    let (muted, danger) = (theme.muted_foreground, theme.danger);
    let status = match (&form.time_error, &form.resolved) {
        (Some(error), _) => div().text_color(danger).child(error.clone()),
        (None, Some(Ok(shown))) => div().text_color(theme.foreground).child(shown.clone()),
        (None, Some(Err(error))) => div().text_color(danger).child(error.clone()),
        (None, None) => div().text_color(muted).child("Undated: it comes after the dated events."),
    };
    let time = form_row("Time", cx).child(
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_0p5()
            .child(date_panel::field(&form.time, "Time", "event-time-choose", cx.listener(|_, _, _, cx| cx.emit(StoryEvent::ChooseTime))))
            .child(status.text_xs())
            .child(div().text_xs().text_color(muted).child(format!(
                "A date ({}, 1182-03-14T18:00, 1182), a range (1157-05 to 1157-07) or after/before an event \
                 (after the-wedding + 2d; scene:<id> for a scene); then optionally in <calendar> and a \"label\".",
                time_text::example(sheet.lookup.calendars()),
            ))),
    );
    let summary = form_row("Summary", cx).child(div().flex_1().min_w_0().child(Textarea::new(&form.summary).small()));
    v_flex()
        .gap_2()
        .child(time)
        .child(summary)
        .child(sheet.refs_row(ListField::Participants, cx))
        .child(sheet.refs_row(ListField::Location, cx))
        .child(sheet.refs_row(ListField::Threads, cx))
        .child(sheet.refs_row(ListField::DepictedIn, cx))
        .child(sheet.refs_row(ListField::LeadsTo, cx))
        .into_any_element()
}
