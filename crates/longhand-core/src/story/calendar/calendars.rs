//! A project's calendars together: placing each on the tick line by its
//! real-world alignment or date-mapping `epoch`, enforcing the same-day-length
//! rule for synced calendars, and converting dates across synced calendars.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{Calendar, DateTime, EpochAnchor, GREGORIAN, GREGORIAN_TOML, ResolvedHoliday};
use crate::Slug;
use crate::story::time::{Date, Span};

const DAY_SECONDS: i64 = 86_400;

/// Every calendar of a project, placed on the tick line.
#[derive(Debug, Clone, PartialEq)]
pub struct Calendars {
    default: Slug,
    /// IDs of calendars defined in the project (`codex/calendars/*.toml`).
    /// Empty when the project relies solely on the built-in Gregorian calendar.
    project_ids: BTreeSet<Slug>,
    calendars: BTreeMap<Slug, Calendar>,
    /// The tick of each calendar's 1-01-01.
    offsets: BTreeMap<Slug, i64>,
    /// Sync component ID for each calendar: two calendars are synced iff they
    /// share the same component (which requires equal `hours_per_day`).
    sync_groups: BTreeMap<Slug, usize>,
}

impl Default for Calendars {
    /// Only the built-in Gregorian calendar, which is the default.
    fn default() -> Self {
        let id = Slug::new(GREGORIAN).expect("a valid id");
        let mut calendar: Calendar = toml::from_str(GREGORIAN_TOML).expect("the built-in calendar parses");
        calendar.id = Some(id.clone());
        Self {
            default: id.clone(),
            project_ids: BTreeSet::new(),
            calendars: BTreeMap::from([(id.clone(), calendar)]),
            offsets: BTreeMap::from([(id.clone(), 0)]),
            sync_groups: BTreeMap::from([(id, 0)]),
        }
    }
}

impl Calendars {
    /// The project's calendars (`gregorian` is added unless the project has
    /// its own), with `default` as the default calendar (`gregorian` if
    /// `None` or if it doesn't exist; that is a problem). Returns the
    /// problems found placing them on the tick line (a bad `epoch`, a
    /// day-length mismatch, a cycle), as `(calendar, message)`.
    pub fn new(default: Option<&Slug>, calendars: BTreeMap<Slug, Calendar>) -> (Self, Vec<(Slug, String)>) {
        let mut out = Self::default();
        let mut problems = Vec::new();
        for (id, mut calendar) in calendars {
            out.project_ids.insert(id.clone());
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
        let mut edges: Vec<(Slug, Slug)> = Vec::new();

        out.place_by_default_epoch(&mut edges, &mut problems);
        out.propagate_real_world(&mut edges);

        let ids: Vec<Slug> = out.calendars.keys().cloned().collect();
        for id in &ids {
            out.place(id, &mut Vec::new(), &mut edges, &mut problems);
            out.propagate_real_world(&mut edges);
        }

        out.sync_groups = compute_sync_groups(&out.calendars, &edges);
        (out, problems)
    }

    /// The default calendar's `epoch` (mapping a date in the default calendar
    /// to `at` in another calendar) places that other calendar if it has no
    /// epoch of its own — provided both calendars have the same day length.
    fn place_by_default_epoch(&mut self, edges: &mut Vec<(Slug, Slug)>, problems: &mut Vec<(Slug, String)>) {
        let default = self.default.clone();
        let Some(default_cal) = self.calendars.get(&default).cloned() else { return };
        let Some(epoch) = default_cal.epoch.clone() else { return };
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
        if default_cal.hours_per_day != other.hours_per_day {
            problems.push((
                default,
                day_length_mismatch(&other.name, other.hours_per_day, default_cal.hours_per_day),
            ));
            return;
        }
        let self_local = match &epoch.date {
            Some(d) => match Date::parse(d).and_then(|date| default_cal.local_span(&date)) {
                Ok(span) => span.start,
                Err(e) => {
                    problems.push((default, format!("Its epoch date \"{d}\" isn't a date in {}: {e}", default_cal.name)));
                    return;
                }
            },
            None => 0,
        };
        let span = Date::parse(&epoch.at).and_then(|date| other.local_span(&date));
        match span {
            Ok(span) => {
                if let Some(offset) = self_local.checked_sub(span.start) {
                    self.offsets.insert(epoch.calendar.clone(), offset);
                    edges.push((default, epoch.calendar));
                } else {
                    problems.push((default, "Its epoch is too far away to place.".into()));
                }
            }
            Err(e) => problems.push((default, format!("Its epoch \"{}\" isn't a date in {}: {e}", epoch.at, other.name))),
        }
    }

    /// Place every unplaced real-world calendar that has no custom `epoch`
    /// relative to any already-placed real-world calendar (using universal Rata Die).
    fn propagate_real_world(&mut self, edges: &mut Vec<(Slug, Slug)>) {
        let anchor = self
            .offsets
            .iter()
            .find_map(|(id, &offset)| {
                let cal = self.calendars.get(id)?;
                let rd = cal.origin_rd()?;
                Some((id.clone(), offset, rd))
            });
        let Some((anchor_id, anchor_offset, anchor_rd)) = anchor else { return };
        let unplaced: Vec<(Slug, i64)> = self
            .calendars
            .iter()
            .filter(|(id, cal)| !self.offsets.contains_key(*id) && cal.epoch.is_none())
            .filter_map(|(id, cal)| Some((id.clone(), cal.origin_rd()?)))
            .collect();
        for (id, rd) in unplaced {
            let diff = i128::from(rd) - i128::from(anchor_rd);
            if let Ok(offset) = i64::try_from(i128::from(anchor_offset) + diff * i128::from(DAY_SECONDS)) {
                self.offsets.insert(id.clone(), offset);
                edges.push((anchor_id.clone(), id));
            }
        }
    }

    /// Place a calendar on the tick line by its epoch (or real-world alignment
    /// / default start), placing referenced calendars first.
    fn place(
        &mut self,
        id: &Slug,
        stack: &mut Vec<Slug>,
        edges: &mut Vec<(Slug, Slug)>,
        problems: &mut Vec<(Slug, String)>,
    ) -> i64 {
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
        let Some(cal) = self.calendars.get(id).cloned() else { return 0 };
        let Some(epoch) = cal.epoch.clone() else {
            self.offsets.insert(id.clone(), 0);
            if cal.origin_rd().is_some() {
                // Real-world calendar placed first (e.g. when default has a non-24h day):
                // link with default only if day lengths match.
                if self.default_calendar().hours_per_day == cal.hours_per_day && id != &self.default {
                    edges.push((self.default.clone(), id.clone()));
                }
                self.propagate_real_world(edges);
            } else if self.default_calendar().hours_per_day == cal.hours_per_day && id != &self.default {
                edges.push((self.default.clone(), id.clone()));
            }
            return 0;
        };
        stack.push(id.clone());
        let placed = self.place_epoch(&cal, &epoch, stack, edges, problems);
        stack.pop();
        if let Some(&offset) = self.offsets.get(id) {
            // Placed by the cycle it's in.
            return offset;
        }
        let offset = match placed {
            Ok(offset) => {
                edges.push((id.clone(), epoch.calendar));
                offset
            }
            Err(e) => {
                problems.push((id.clone(), format!("{e} So it starts where the default calendar does.")));
                0
            }
        };
        self.offsets.insert(id.clone(), offset);
        offset
    }

    /// The tick of `cal`'s `1-01-01` implied by its `epoch`.
    fn place_epoch(
        &mut self,
        cal: &Calendar,
        epoch: &EpochAnchor,
        stack: &mut Vec<Slug>,
        edges: &mut Vec<(Slug, Slug)>,
        problems: &mut Vec<(Slug, String)>,
    ) -> Result<i64, String> {
        let Some(other) = self.calendars.get(&epoch.calendar).cloned() else {
            return Err(format!(
                "Its epoch is in the calendar \"{}\", which doesn't exist (the calendars are: {}).",
                epoch.calendar,
                self.list()
            ));
        };
        if cal.hours_per_day != other.hours_per_day {
            return Err(day_length_mismatch(&other.name, other.hours_per_day, cal.hours_per_day));
        }
        let self_local = match &epoch.date {
            Some(d) => {
                let date = Date::parse(d).map_err(|e| format!("Its epoch date: {e}"))?;
                cal.local_span(&date).map_err(|e| format!("Its epoch date: {e}"))?.start
            }
            None => 0,
        };
        let date = Date::parse(&epoch.at).map_err(|e| format!("Its epoch: {e}"))?;
        let local = other.local_span(&date).map_err(|e| format!("Its epoch: {e}"))?;
        let base = self.place(&epoch.calendar, stack, edges, problems);
        let target_tick = base
            .checked_add(local.start)
            .ok_or_else(|| "Its epoch is too far away to place.".to_owned())?;
        target_tick
            .checked_sub(self_local)
            .ok_or_else(|| "Its epoch is too far away to place.".to_owned())
    }

    /// The calendars' ids, for messages.
    fn list(&self) -> String {
        self.calendars.keys().map(Slug::as_str).collect::<Vec<_>>().join(", ")
    }

    pub fn default_id(&self) -> &Slug {
        &self.default
    }

    /// IDs of calendars explicitly added to this project (`codex/calendars/`).
    pub fn project_ids(&self) -> &BTreeSet<Slug> {
        &self.project_ids
    }

    /// The calendar a date field should default to when the writer doesn't
    /// choose one explicitly: Gregorian when the project has no calendars of
    /// its own, the sole project calendar when there is only one, or the
    /// project's default calendar when there are several.
    pub fn preferred_date_calendar(&self) -> &Slug {
        match self.project_ids.len() {
            0 => &self.default,
            1 => self.project_ids.iter().next().unwrap_or(&self.default),
            _ if self.project_ids.contains(&self.default) => &self.default,
            _ => self.project_ids.iter().next().unwrap_or(&self.default),
        }
    }

    /// Whether date controls should show a calendar chooser: only when the
    /// project defines more than one calendar, or when an existing stored date
    /// already names a different calendar so it isn't silently hidden.
    pub fn show_calendar_choice(&self, existing: Option<&Slug>) -> bool {
        self.project_ids.len() > 1
            || existing.is_some_and(|id| id != self.preferred_date_calendar() && self.calendars.contains_key(id))
    }

    /// Calendars offered in a date field's calendar chooser, preferred first.
    pub fn date_calendar_options(&self, existing: Option<&Slug>) -> Vec<(&Slug, &Calendar)> {
        let preferred = self.preferred_date_calendar();
        let mut out = Vec::new();
        {
            let mut push = |id: &Slug| {
                if !out.iter().any(|(seen, _): &(&Slug, &Calendar)| *seen == id)
                    && let Some((k, v)) = self.calendars.get_key_value(id)
                {
                    out.push((k, v));
                }
            };
            push(preferred);
            for id in &self.project_ids {
                push(id);
            }
            if let Some(id) = existing {
                push(id);
            }
        }
        if out.is_empty()
            && let Some((k, v)) = self.calendars.get_key_value(&self.default)
        {
            out.push((k, v));
        }
        out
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

    /// Whether two distinct calendars are synchronized with each other
    /// (requires equal day length and a valid alignment path).
    pub fn are_synced(&self, a: &Slug, b: &Slug) -> bool {
        if a == b {
            return false;
        }
        let (Some(ca), Some(cb)) = (self.calendars.get(a), self.calendars.get(b)) else {
            return false;
        };
        ca.hours_per_day == cb.hours_per_day
            && self.sync_groups.contains_key(a)
            && self.sync_groups.get(a) == self.sync_groups.get(b)
    }

    /// All other calendars synchronized with `id`, default first.
    pub fn synced_with(&self, id: &Slug) -> Vec<(&Slug, &Calendar)> {
        self.iter().filter(|(other, _)| self.are_synced(id, other)).collect()
    }

    /// Convert a date in `from` to the corresponding date in `to` (if synced).
    pub fn convert_date(&self, date: &Date, from: &Slug, to: &Slug) -> Result<DateTime, String> {
        let (from_cal, from_off) = self.lookup(Some(from))?;
        let (to_cal, to_off) = self.lookup(Some(to))?;
        if from != to && !self.are_synced(from, to) {
            return Err(format!(
                "{} ({}-hour days) isn't synced with {} ({}-hour days).",
                from_cal.name, from_cal.hours_per_day, to_cal.name, to_cal.hours_per_day
            ));
        }
        let local = from_cal.local_span(date)?;
        let tick = local.start.checked_add(from_off).ok_or_else(|| format!("{date} is too far away to place."))?;
        Ok(to_cal.local_date(tick.saturating_sub(to_off)))
    }

    /// Holidays occurring at `tick` in `calendar` (or the default calendar).
    pub fn holidays_at(&self, tick: i64, calendar: Option<&Slug>) -> Vec<ResolvedHoliday> {
        let Ok((cal, offset)) = self.lookup(calendar) else { return Vec::new() };
        cal.holidays_on(tick.saturating_sub(offset))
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

fn day_length_mismatch(other_name: &str, other_hours: u32, own_hours: u32) -> String {
    format!(
        "Cannot sync with {other_name} ({other_hours}-hour days): both calendars must have the same day length \
         (this calendar has {own_hours}-hour days)."
    )
}

/// Partition calendars into connected sync components (only along edges whose
/// endpoints have the same `hours_per_day`).
fn compute_sync_groups(calendars: &BTreeMap<Slug, Calendar>, edges: &[(Slug, Slug)]) -> BTreeMap<Slug, usize> {
    let mut adj: BTreeMap<Slug, BTreeSet<Slug>> = BTreeMap::new();
    for (a, b) in edges {
        if let (Some(ca), Some(cb)) = (calendars.get(a), calendars.get(b))
            && ca.hours_per_day == cb.hours_per_day
        {
            adj.entry(a.clone()).or_default().insert(b.clone());
            adj.entry(b.clone()).or_default().insert(a.clone());
        }
    }
    let mut groups = BTreeMap::new();
    let mut next_group = 0usize;
    for id in calendars.keys() {
        if groups.contains_key(id) {
            continue;
        }
        let mut queue = VecDeque::from([id.clone()]);
        groups.insert(id.clone(), next_group);
        while let Some(cur) = queue.pop_front() {
            if let Some(neighbors) = adj.get(&cur) {
                for next in neighbors {
                    if !groups.contains_key(next) {
                        groups.insert(next.clone(), next_group);
                        queue.push_back(next.clone());
                    }
                }
            }
        }
        next_group += 1;
    }
    groups
}
