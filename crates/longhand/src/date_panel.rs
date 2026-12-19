//! The panel that chooses a date instead of typing it
//! (`docs/design/ui/views/README.md#times-as-text`): **On a date**, with the
//! calendar's own years, months and days, **Between** two dates, or **After
//! or before** an event or a scene picked by name. It opens from the button
//! beside a date's field ([`field`]): in a scene's details, an event's
//! sheet, and a Codex entry's date fields, which hold one date and have only
//! the first way.
//!
//! The panel gives back a [`TimeSpec`], which is put in the field as text
//! ([`crate::story::time_text`]), so what is saved is as if it was typed.
//! The workspace opens it (`workspace/date_panel.rs`).

use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::Calendar;
use longhand_core::story::time::{Date, DateText, Relative, TimeRef, TimeSpec};

use crate::sheet::{Choice, ChoiceState, choice_state};
use crate::story::record_sheet::{Lookup, Target};

mod date;
mod offset;
mod render;
#[cfg(test)]
mod tests;

use date::DateFields;
use offset::OffsetFields;

pub const CONTEXT: &str = "DatePanel";
/// The manual's section about it, for F1.
const HELP: &str = "story.md#choosing-a-date";

/// A date's text field with the button beside it that opens the panel.
pub fn field(
    input: &Entity<InputState>,
    label: impl Into<SharedString>,
    button: impl Into<ElementId>,
    choose: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let button = button.into();
    let selector = button.to_string();
    h_flex().gap_1().child(div().flex_1().min_w_0().child(Input::new(input).small().aria_label(label))).child(
        div().flex_none().debug_selector(move || selector).child(
            Button::new(button)
                .ghost()
                .small()
                .icon(assets::IconName::CalendarDays)
                .tooltip("Choose a date…")
                .on_click(choose),
        ),
    )
}

/// The ways to say when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    On,
    Between,
    /// After or before something.
    Relative,
}

impl Way {
    const ALL: [Self; 3] = [Self::On, Self::Between, Self::Relative];

    fn label(self) -> &'static str {
        match self {
            Self::On => "On a date",
            Self::Between => "Between",
            Self::Relative => "After or before",
        }
    }
}

/// Why there is no time yet.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// Something required isn't filled in: shown as a validation error when
    /// the writer tries to save.
    Missing(&'static str),
    Wrong(String),
}

/// An event or a scene to be after or before.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    item: TimeRef,
    name: SharedString,
    /// "Event · 14 Thaw 1182 AC", "Scene · The Letter".
    detail: SharedString,
}

impl SelectItem for Place {
    type Value = TimeRef;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let detail = div().min_w_0().truncate().text_xs().text_color(cx.theme().muted_foreground);
        h_flex()
            .gap_2()
            .min_w_0()
            .child(div().flex_none().child(self.name.clone()))
            .child(detail.child(self.detail.clone()))
    }

    fn value(&self) -> &TimeRef {
        &self.item
    }

    fn matches(&self, query: &str) -> bool {
        let text = format!("{} {}", self.name, self.detail).to_lowercase();
        query.to_lowercase().split_whitespace().all(|word| text.contains(word))
    }
}

/// What the panel starts from.
pub struct DatePanelInit {
    /// The time as it stands.
    pub time: Option<TimeSpec>,
    /// Whose time it is, if it can be relative to other things.
    pub own: Option<TimeRef>,
    /// It can only be a date: a Codex entry's field.
    pub only_date: bool,
    pub lookup: Lookup,
}

/// Enter was pressed in a field: the same as the panel's button.
pub struct Confirmed;

pub struct DatePanel {
    lookup: Lookup,
    own: Option<TimeRef>,
    only_date: bool,
    way: Way,
    /// If there is more than one calendar.
    calendar: Option<Entity<ChoiceState>>,
    /// The date, or the start of the range.
    from: DateFields,
    to: DateFields,
    after: bool,
    place: Entity<SelectState<SearchableVec<Place>>>,
    offset: OffsetFields,
    /// What the panel doesn't show and keeps.
    label: Option<String>,
    extra: BTreeMap<String, serde_json::Value>,
    /// The time named its calendar, so it goes on doing so.
    names_calendar: bool,
    /// The writer tried to go on: what's missing is said in red.
    tried: bool,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for DatePanel {}

impl DatePanel {
    pub fn new(init: DatePanelInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let DatePanelInit { time, own, only_date, lookup } = init;
        let time = time.unwrap_or_default();
        let calendars = lookup.calendars();
        let stored_cal = time.calendar.clone().filter(|id| calendars.get(id).is_some());
        let chosen = stored_cal.clone().unwrap_or_else(|| calendars.preferred_date_calendar().clone());
        let mut subscriptions = Vec::new();

        let calendar = if calendars.show_calendar_choice(stored_cal.as_ref()) {
            let choices: Vec<Choice> = calendars
                .date_calendar_options(stored_cal.as_ref())
                .into_iter()
                .map(|(id, c)| Choice::new(c.name.clone(), Some(id.to_string())))
                .collect();
            let select = choice_state(choices, Some(chosen.to_string()), window, cx);
            subscriptions.push(cx.subscribe_in(&select, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
                let calendar = this.calendar(cx).clone();
                this.from.set_calendar(&calendar, window, cx);
                this.to.set_calendar(&calendar, window, cx);
                cx.notify();
            }));
            Some(select)
        } else {
            None
        };

        let read = |text: Option<&DateText>| text.and_then(|text| Date::parse(text.as_str()).ok());
        let calendar_shown = calendars.get(&chosen).unwrap_or_else(|| calendars.default_calendar()).clone();
        let from = read(time.at.as_ref().or(time.from.as_ref()));
        let from = DateFields::new(from, &calendar_shown, &mut subscriptions, window, cx);
        let to = DateFields::new(read(time.to.as_ref()), &calendar_shown, &mut subscriptions, window, cx);

        let relative = time.after.as_ref().or(time.before.as_ref());
        let places = SearchableVec::new(places(&lookup, own.as_ref()));
        let place = cx.new(|cx| {
            let mut select = SelectState::new(places, None, window, cx).searchable(true);
            if let Some(item) = time.reference() {
                select.set_selected_value(&item, window, cx);
            }
            select
        });
        subscriptions.push(cx.subscribe(&place, |_, _, _: &SelectEvent<SearchableVec<Place>>, cx| cx.notify()));
        let offset = relative.and_then(|relative| relative.offset.as_deref()).unwrap_or_default();
        let offset = OffsetFields::new(offset, &mut subscriptions, window, cx);

        let way = if relative.is_some() {
            Way::Relative
        } else if time.from.is_some() {
            Way::Between
        } else {
            Way::On
        };
        Self {
            own,
            only_date,
            way: if only_date { Way::On } else { way },
            calendar,
            from,
            to,
            after: time.before.is_none(),
            place,
            offset,
            names_calendar: time.calendar.is_some(),
            label: time.label,
            extra: time.extra,
            tried: false,
            lookup,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Put the keyboard in the first field.
    pub fn focus_first(&self, window: &mut Window, cx: &mut App) {
        match self.way {
            Way::On | Way::Between => self.from.focus(window, cx),
            Way::Relative => self.place.update(cx, |place, cx| place.focus(window, cx)),
        }
    }

    pub fn set_way(&mut self, way: Way, cx: &mut Context<Self>) {
        self.way = way;
        self.tried = false;
        cx.notify();
    }

    fn calendar_id(&self, cx: &App) -> Slug {
        let chosen = self.calendar.as_ref().and_then(|select| select.read(cx).selected_value().cloned().flatten());
        chosen
            .and_then(|id| Slug::new(id).ok())
            .unwrap_or_else(|| self.lookup.calendars().preferred_date_calendar().clone())
    }

    fn calendar(&self, cx: &App) -> &Calendar {
        let calendars = self.lookup.calendars();
        calendars.get(&self.calendar_id(cx)).unwrap_or_else(|| calendars.default_calendar())
    }

    /// The time as the fields say it.
    pub fn time(&self, cx: &App) -> Result<TimeSpec, Problem> {
        let calendar = self.calendar_id(cx);
        let named = self.names_calendar || calendar != *self.lookup.calendars().default_id();
        let mut time = TimeSpec {
            calendar: named.then_some(calendar),
            label: self.label.clone(),
            extra: self.extra.clone(),
            ..TimeSpec::default()
        };
        let text = |date: Date| Some(DateText(date.to_string()));
        match self.way {
            Way::On => time.at = text(self.from.date(cx)?),
            Way::Between => {
                time.from = text(self.from.date(cx)?);
                time.to = text(self.to.date(cx)?);
            }
            Way::Relative => {
                let place = self.place.read(cx).selected_value().cloned();
                let offset = self.offset.text(cx)?;
                let relative = match place.ok_or(Problem::Missing("Choose the event or the scene."))? {
                    TimeRef::Event(id) => Relative { event: Some(id), offset, ..Relative::default() },
                    TimeRef::Scene(id) => Relative { scene: Some(id), offset, ..Relative::default() },
                };
                if self.after {
                    time.after = Some(relative);
                } else {
                    time.before = Some(relative);
                }
            }
        }
        Ok(time)
    }

    /// The date the fields come to, as the app shows it, or what's wrong.
    pub fn shown(&self, cx: &App) -> Result<String, Problem> {
        self.lookup.describe(&self.time(cx)?, self.own.as_ref()).map_err(Problem::Wrong)
    }

    /// Quiet supplemental info for the chosen date: synced equivalent dates in
    /// other calendars, plus any holidays falling on that date.
    pub(super) fn context_notes(&self, cx: &App) -> Vec<String> {
        let Ok(time) = self.time(cx) else { return Vec::new() };
        let calendars = self.lookup.calendars();
        let chosen_id = self.calendar_id(cx);
        let Ok(span) = time.resolve(calendars, None) else { return Vec::new() };
        let mut notes = Vec::new();
        // Synced equivalents in other synced calendars (especially Gregorian when
        // editing in a historical/lunar/fictional calendar).
        let equivalents: Vec<String> = calendars
            .synced_with(&chosen_id)
            .into_iter()
            .filter(|(other_id, _)| *other_id != calendars.default_id() || chosen_id == *calendars.default_id())
            .map(|(other_id, other)| format!("{}: {}", other.name, calendars.format(&span, Some(other_id))))
            .collect();
        if !equivalents.is_empty() {
            notes.push(equivalents.join(" · "));
        }
        // Holidays falling on the start day (when a day is chosen).
        if matches!(
            span.precision,
            longhand_core::story::time::Precision::Day
                | longhand_core::story::time::Precision::Minute
                | longhand_core::story::time::Precision::Second
        ) {
            let holidays = calendars.holidays_at(span.start, Some(&chosen_id));
            for h in holidays {
                let mut line = format!("Holiday: {}", h.name);
                if h.days > 1 {
                    line.push_str(&format!(" ({} days)", h.days));
                }
                if !h.note.is_empty() {
                    line.push_str(&format!(" — {}", h.note));
                }
                notes.push(line);
            }
        }
        notes
    }

    /// The time to put in the field, if it can be: an event or a scene can
    /// get its date later, and a date that isn't in the calendar can't.
    pub fn confirm(&mut self, cx: &mut Context<Self>) -> Option<TimeSpec> {
        self.tried = true;
        cx.notify();
        let time = self.time(cx).ok()?;
        match self.way {
            Way::On | Way::Between => self.shown(cx).is_ok().then_some(time),
            Way::Relative => Some(time),
        }
    }

    /// F1: close the panel and open the manual at its section.
    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        crate::export::help(HELP, window, cx);
    }
}

impl Focusable for DatePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A field of the panel with this in it: typing shows what it comes to, and
/// Enter is the panel's button.
fn text_field(
    text: String,
    placeholder: &'static str,
    subscriptions: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<DatePanel>,
) -> Entity<InputState> {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text));
    subscriptions.push(cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
        InputEvent::Change => {
            let calendar = this.calendar(cx).clone();
            this.from.refresh_days(&calendar, window, cx);
            this.to.refresh_days(&calendar, window, cx);
            cx.notify();
        }
        InputEvent::PressEnter { .. } => cx.emit(Confirmed),
        InputEvent::Focus | InputEvent::Blur => {}
    }));
    input
}

/// What a time can be after or before: the events in story order, then the
/// scenes in reading order.
fn places(lookup: &Lookup, own: Option<&TimeRef>) -> Vec<Place> {
    let events = lookup.list(Target::Event).iter().map(|event| ("Event", TimeRef::Event(event.id.clone()), event));
    let scenes = lookup.list(Target::Scene).iter().map(|scene| ("Scene", TimeRef::Scene(scene.id.clone()), scene));
    events
        .chain(scenes)
        .filter(|(_, item, _)| Some(item) != own)
        .map(|(kind, item, named)| {
            let detail = if named.detail.is_empty() { kind.to_owned() } else { format!("{kind} · {}", named.detail) };
            Place { item, name: named.name.clone().into(), detail: detail.into() }
        })
        .collect()
}
