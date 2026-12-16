//! A project's calendars together: placing each on the tick line by its
//! epoch, and finding one by id.

use std::collections::BTreeMap;

use super::{Calendar, EpochAnchor, GREGORIAN, GREGORIAN_TOML};
use crate::Slug;
use crate::story::time::{Date, Span};

/// Every calendar of a project, placed on the tick line.
#[derive(Debug, Clone, PartialEq)]
pub struct Calendars {
    default: Slug,
    calendars: BTreeMap<Slug, Calendar>,
    /// The tick of each calendar's 1-01-01.
    offsets: BTreeMap<Slug, i64>,
}

impl Default for Calendars {
    /// Only the built-in Gregorian calendar, which is the default.
    fn default() -> Self {
        let id = Slug::new(GREGORIAN).expect("a valid id");
        let mut calendar: Calendar = toml::from_str(GREGORIAN_TOML).expect("the built-in calendar parses");
        calendar.id = Some(id.clone());
        Self {
            default: id.clone(),
            calendars: BTreeMap::from([(id.clone(), calendar)]),
            offsets: BTreeMap::from([(id, 0)]),
        }
    }
}

impl Calendars {
    /// The project's calendars (`gregorian` is added unless the project has
    /// its own), with `default` as the default calendar (`gregorian` if
    /// `None` or if it doesn't exist; that is a problem). Returns the
    /// problems found placing them on the tick line (a bad `epoch`, a
    /// cycle), as `(calendar, message)`; such a calendar starts at tick 0.
    pub fn new(default: Option<&Slug>, calendars: BTreeMap<Slug, Calendar>) -> (Self, Vec<(Slug, String)>) {
        let mut out = Self::default();
        let mut problems = Vec::new();
        for (id, mut calendar) in calendars {
            calendar.id = Some(id.clone());
            out.calendars.insert(id, calendar);
        }
        match default {
            Some(id) if out.calendars.contains_key(id) => out.default = id.clone(),
            Some(id) => problems.push((
                id.clone(),
                format!(
                    "The default calendar \"{id}\" (in longhand.toml) doesn't exist, so dates are in the \
                     Gregorian calendar. The calendars are: {}.",
                    out.list()
                ),
            )),
            None => {}
        }
        out.offsets = BTreeMap::from([(out.default.clone(), 0)]);
        out.place_by_default_epoch(&mut problems);
        let ids: Vec<Slug> = out.calendars.keys().cloned().collect();
        for id in &ids {
            out.place(id, &mut Vec::new(), &mut problems);
        }
        (out, problems)
    }

    /// The default calendar's `epoch` (where its 1-01-01 falls in another
    /// calendar) places that other calendar, if it has no epoch of its own:
    /// so a project in its own calendar can still say how it lines up with
    /// the Gregorian.
    fn place_by_default_epoch(&mut self, problems: &mut Vec<(Slug, String)>) {
        let default = self.default.clone();
        let Some(epoch) = self.calendars.get(&default).and_then(|c| c.epoch.clone()) else { return };
        let Some(other) = self.calendars.get(&epoch.calendar) else {
            problems.push((
                default,
                format!(
                    "Its epoch is in the calendar \"{}\", which doesn't exist (the calendars are: {}).",
                    epoch.calendar,
                    self.list()
                ),
            ));
            return;
        };
        if epoch.calendar == default || other.epoch.is_some() {
            return;
        }
        let span = Date::parse(&epoch.at).and_then(|date| other.local_span(&date));
        match span {
            Ok(span) => {
                self.offsets.insert(epoch.calendar.clone(), -span.start);
            }
            Err(e) => problems.push((default, format!("Its epoch \"{}\" isn't a date in {}: {e}", epoch.at, other.name))),
        }
    }

    /// Place a calendar on the tick line by its epoch, placing the calendar
    /// that refers to first. `stack` is the calendars being placed, to
    /// find a cycle.
    fn place(&mut self, id: &Slug, stack: &mut Vec<Slug>, problems: &mut Vec<(Slug, String)>) -> i64 {
        if let Some(&offset) = self.offsets.get(id) {
            return offset;
        }
        if let Some(cycle) = stack.iter().position(|s| s == id).and_then(|pos| stack.get(pos..)) {
            let path = cycle.iter().chain([id]).map(Slug::as_str).collect::<Vec<_>>().join(" → ");
            for calendar in cycle {
                self.offsets.insert(calendar.clone(), 0);
                problems.push((
                    calendar.clone(),
                    format!("Its epoch goes round in a circle ({path}), so it starts where the default calendar does."),
                ));
            }
            return 0;
        }
        let Some(epoch) = self.calendars.get(id).and_then(|c| c.epoch.clone()) else {
            self.offsets.insert(id.clone(), 0);
            return 0;
        };
        stack.push(id.clone());
        let placed = self.place_epoch(&epoch, stack, problems);
        stack.pop();
        if let Some(&offset) = self.offsets.get(id) {
            // Placed by the cycle it's in.
            return offset;
        }
        let offset = placed.unwrap_or_else(|e| {
            problems.push((id.clone(), format!("{e} So it starts where the default calendar does.")));
            0
        });
        self.offsets.insert(id.clone(), offset);
        offset
    }

    /// The tick an epoch names.
    fn place_epoch(
        &mut self,
        epoch: &EpochAnchor,
        stack: &mut Vec<Slug>,
        problems: &mut Vec<(Slug, String)>,
    ) -> Result<i64, String> {
        let Some(other) = self.calendars.get(&epoch.calendar) else {
            return Err(format!(
                "Its epoch is in the calendar \"{}\", which doesn't exist (the calendars are: {}).",
                epoch.calendar,
                self.list()
            ));
        };
        let date = Date::parse(&epoch.at).map_err(|e| format!("Its epoch: {e}"))?;
        let local = other.local_span(&date).map_err(|e| format!("Its epoch: {e}"))?;
        let base = self.place(&epoch.calendar, stack, problems);
        base.checked_add(local.start).ok_or_else(|| "Its epoch is too far away to place.".to_owned())
    }

    /// The calendars' ids, for messages.
    fn list(&self) -> String {
        self.calendars.keys().map(Slug::as_str).collect::<Vec<_>>().join(", ")
    }

    pub fn default_id(&self) -> &Slug {
        &self.default
    }

    pub fn default_calendar(&self) -> &Calendar {
        self.calendars.get(&self.default).expect("`new` and `default` only pick a calendar that's there")
    }

    pub fn get(&self, id: &Slug) -> Option<&Calendar> {
        self.calendars.get(id)
    }

    /// By id, the default first.
    pub fn iter(&self) -> impl Iterator<Item = (&Slug, &Calendar)> {
        let default = self.calendars.get_key_value(&self.default);
        default.into_iter().chain(self.calendars.iter().filter(|(id, _)| **id != self.default))
    }

    /// The tick of a calendar's 1-01-01.
    pub fn offset(&self, id: &Slug) -> Option<i64> {
        self.offsets.get(id).copied()
    }

    /// A calendar (the default if `None`) and its offset; an error naming
    /// the calendars if there's no such calendar.
    pub(in crate::story) fn lookup(&self, calendar: Option<&Slug>) -> Result<(&Calendar, i64), String> {
        let id = calendar.unwrap_or(&self.default);
        let found = self
            .calendars
            .get(id)
            .ok_or_else(|| format!("There is no calendar \"{id}\" (the calendars are: {}).", self.list()))?;
        Ok((found, self.offset(id).unwrap_or(0)))
    }

    /// A date in a calendar (the default if `None`) as a span of ticks.
    pub fn span(&self, date: &str, calendar: Option<&Slug>) -> Result<Span, String> {
        let (found, offset) = self.lookup(calendar)?;
        let local = found.local_span(&Date::parse(date)?)?;
        let tick = |t: i64| t.checked_add(offset).ok_or_else(|| format!("{date} is too far away to place."));
        Ok(Span { start: tick(local.start)?, end: tick(local.end)?, precision: local.precision })
    }
}
