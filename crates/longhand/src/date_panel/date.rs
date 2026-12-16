//! One date in the panel: a year, then as much more of it as is known: the
//! month and the day from the calendar's own, and the hour.

use gpui_kit::component::input::InputState;
use gpui_kit::component::select::SelectEvent;
use gpui_kit::*;
use longhand_core::story::Calendar;
use longhand_core::story::time::Date;

use super::{DatePanel, Problem, text_field};
use crate::sheet::{Choice, ChoiceState, choice_state};

pub(super) struct DateFields {
    pub year: Entity<InputState>,
    pub month: Entity<ChoiceState>,
    pub day: Entity<ChoiceState>,
    pub hour: Entity<InputState>,
    /// How many days are offered.
    days: u32,
}

impl DateFields {
    pub fn new(
        date: Option<Date>,
        calendar: &Calendar,
        subscriptions: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<DatePanel>,
    ) -> Self {
        let year = date.map(|date| date.year.to_string()).unwrap_or_default();
        let hour = date.and_then(|date| date.time).map(|(hour, minute, second)| match second {
            Some(second) => format!("{hour:02}:{minute:02}:{second:02}"),
            None => format!("{hour:02}:{minute:02}"),
        });
        let month = date.and_then(|date| date.month).filter(|month| calendar.months.len() >= index(*month));
        let day = date.and_then(|date| date.day);
        let days = days(calendar, date.map(|date| date.year), month, day);
        let year = text_field(year, "Year", subscriptions, window, cx);
        let month = choice_state(month_choices(calendar), month.map(|month| month.to_string()), window, cx);
        let day = choice_state(day_choices(days), day.map(|day| day.to_string()), window, cx);
        let hour = text_field(hour.unwrap_or_default(), "18:00", subscriptions, window, cx);
        for select in [&month, &day] {
            subscriptions.push(cx.subscribe_in(select, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
                let calendar = this.calendar(cx).clone();
                this.from.refresh_days(&calendar, window, cx);
                this.to.refresh_days(&calendar, window, cx);
                cx.notify();
            }));
        }
        Self { year, month, day, hour, days }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.year.update(cx, |year, cx| year.focus(window, cx));
    }

    /// Offer another calendar's months and days, with the same ones chosen
    /// by number if it has them.
    pub fn set_calendar(&mut self, calendar: &Calendar, window: &mut Window, cx: &mut App) {
        let month = chosen(&self.month, cx).filter(|month| calendar.months.len() >= index(*month));
        set_choices(&self.month, month_choices(calendar), month, window, cx);
        self.refresh_days(calendar, window, cx);
    }

    /// Offer the days the month has in that year. One chosen already stays,
    /// since a year is wrong while it's typed.
    pub fn refresh_days(&mut self, calendar: &Calendar, window: &mut Window, cx: &mut App) {
        let day = chosen(&self.day, cx);
        let month = chosen(&self.month, cx);
        let day = day.filter(|_| month.is_some());
        let days = days(calendar, self.year.read(cx).value().trim().parse().ok(), month, day);
        if self.days != days {
            self.days = days;
            set_choices(&self.day, day_choices(days), day, window, cx);
        }
    }

    pub fn date(&self, cx: &App) -> Result<Date, Problem> {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let (year, hour) = (text(&self.year), text(&self.hour));
        if year.is_empty() {
            return Err(Problem::Missing("Write the year. The rest can be left out."));
        }
        let year: i64 = year.parse().map_err(|_| Problem::Wrong(format!("“{year}” isn't a year: write a number.")))?;
        let date = Date { year, month: chosen(&self.month, cx), day: chosen(&self.day, cx), time: None };
        if hour.is_empty() {
            return Ok(date);
        }
        if date.day.is_none() {
            return Err(Problem::Missing("An hour needs a month and a day."));
        }
        let minutes = if hour.contains(':') { "" } else { ":00" };
        Date::parse(&format!("{date}T{hour}{minutes}"))
            .map_err(|_| Problem::Wrong(format!("“{hour}” isn't an hour: write it as 18:00.")))
    }
}

/// The number chosen in a select of months or days.
fn chosen(select: &Entity<ChoiceState>, cx: &App) -> Option<u32> {
    select.read(cx).selected_value().cloned().flatten()?.parse().ok()
}

fn set_choices(
    select: &Entity<ChoiceState>,
    choices: Vec<Choice>,
    value: Option<u32>,
    window: &mut Window,
    cx: &mut App,
) {
    select.update(cx, |select, cx| {
        select.set_items(choices, window, cx);
        select.set_selected_value(&value.map(|value| value.to_string()), window, cx);
    });
}

fn month_choices(calendar: &Calendar) -> Vec<Choice> {
    let months =
        (1u32..).zip(&calendar.months).map(|(number, month)| Choice::new(month.name.clone(), Some(number.to_string())));
    std::iter::once(Choice::new("No month", None)).chain(months).collect()
}

fn day_choices(days: u32) -> Vec<Choice> {
    let days = (1..=days).map(|day| Choice::new(day.to_string(), Some(day.to_string())));
    std::iter::once(Choice::new("No day", None)).chain(days).collect()
}

/// How many days to offer: none without a month.
fn days(calendar: &Calendar, year: Option<i64>, month: Option<u32>, chosen: Option<u32>) -> u32 {
    let Some(month) = month else { return 0 };
    calendar.days_in_month(year.unwrap_or(1), month).max(chosen.unwrap_or(0))
}

fn index(month: u32) -> usize {
    usize::try_from(month).unwrap_or(usize::MAX)
}
