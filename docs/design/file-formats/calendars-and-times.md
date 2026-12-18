# Calendars and times in the app (milestone 6)

Part of [Story records in the app](story-records.md).

**Calendars.**

```toml
# codex/calendars/calder.toml
name = "Calder Reckoning"
system = "custom"          # or: gregorian, julian, chinese, hebrew, islamic, persian, french_republican
epoch_label = "AC"         # written after the year: "14 Thaw 1182 AC"
hours_per_day = 24         # default 24; an hour is always 60 minutes of 60 seconds
weekdays = ["Firstday", "Tideday", "Midweek", "Marketday", "Restday"]   # optional
first_weekday = "Tideday"  # the weekday of 1-01-01; default the first
epoch = { date = "1-01-01", at = "803-03-21", calendar = "gregorian" }  # optional, see below

[[month]]
name = "Thaw"
days = 30

[leap]                     # optional
every = 4                  # years divisible by 4…
except_every = 100         # …except those divisible by 100…
but_every = 400            # …but including those divisible by 400
month = "Thaw"
extra_days = 1

[[holiday]]                # optional important dates and multi-day festivals
name = "Festival of Tides"
month = 1
day = 14
days = 7                   # default 1; multi-day festivals span across month/year boundaries
note = "Seven days of harbour bonfires."
```

- **Real-world and historical calendar systems.** Setting `system` to
  `gregorian`, `julian`, `chinese`, `hebrew`, `islamic`, `persian` or
  `french_republican` uses that calendar's exact solar, lunar or lunisolar
  rules (including variable month counts and leap months for Chinese and
  Hebrew), curated built-in holidays (hideable via `hide_builtin_holidays = true`),
  and automatic synchronization via universal Rata Die day counts. All
  real-world calendars have 24-hour days and stay synced with Gregorian and
  with one another automatically.
- **The tick line and syncing.** A tick is a second. Tick 0 is the start of year 1,
  month 1, day 1 in the **default calendar**: `[timeline] calendar = "<id>"`
  in `longhand.toml`, or the built-in `gregorian` if none is set. Another
  calendar's `epoch` aligns `date` in this calendar (defaulting to `1-01-01`
  when omitted) with `at` in `calendar` (resolved through it, so chains work;
  a cycle is a problem). **Both synced calendars must have the same
  `hours_per_day`**; attempting to sync calendars with different day lengths
  is reported as a problem and leaves them unsynced. The default calendar's
  `epoch` places the calendar it names instead (if that one has no epoch of
  its own), so a project in its own calendar can say how it lines up with the
  Gregorian or another alternate calendar.
- **Gregorian** (proleptic, with the 100/400 leap rule, weekdays from
  Monday on 1-01-01) is built in (`defaults/calendars/gregorian.toml`), so
  a novel set in our world needs no calendar file; a project file named
  `gregorian.toml` replaces it. New projects get no calendar files.
- Years are integers and may be 0 or negative (year 0 is the year before
  year 1). Months and days count from 1.

**Times.** Scenes (`time:` in the scene details), events (`time`) and
entity `date` fields share one format, a table with:

- `at = "<date>"`, where a date is `Y`, `Y-MM`, `Y-MM-DD`, `Y-MM-DDTHH:MM`
  or `Y-MM-DDTHH:MM:SS` (`Y` is one or more digits, with an optional `-`).
  It means the whole unit given: a year, a month, a day, or an instant
  for a time of day. That unit is the time's **precision**.
- or `from` and `to`, two dates: from the start of `from` to the end of
  `to` (a fuzzy time, such as "spring of 1182" = `from = "1182-03", to =
  "1182-05"`).
- or `after` / `before = { event = "<id>", offset = "2d" }` (or `scene =`
  instead of `event =`): the referenced time moved later or earlier by
  the offset, keeping its length and precision ("two days after the
  wedding" is a day if the wedding is a day). An offset is one or more
  `<n><unit>` with units `w` (7 days), `d`, `h`, `m`, `s`, such as `1d 6h`;
  a day is the time's calendar's `hours_per_day`. A missing reference or
  a cycle leaves the time unresolved, reported as a problem.
- `calendar = "<id>"`: the calendar the dates are in; default calendar if
  absent. Ignored for `after`/`before` except to size days.
- `label = "spring of 1182"`: optional text shown instead of the dates.

Every time resolves to a **span** of ticks, `[start, end)` (an instant
has `start == end`), with its precision. Dates are displayed in the
default calendar ("14 Thaw 1182 AC", "Thaw 1182 AC", "14 Thaw 1182 AC,
18:00"; a range as "Thaw – Seedfall 1182 AC"; a `label` as written), and
with the record's own calendar in brackets when that is a different one.

Settled while building it:

- **Dates.** Month, day, hour, minute and second may be one or two
  digits (`1182-3-4T6:05`; shown as `1182-03-04T06:05`). The shape check
  refuses month or day 0 and minutes or seconds of 60 or more; whether
  month 13 or hour 30 exists is the calendar's to say. An offset's
  amounts may be spaced or not (`1d 6h`, `1d6h`); an empty or negative
  offset is refused (use `before`).
- **Calendars.** Besides the checks listed in `Calendar::validate`, month
  and weekday names must be there and differ, and `but_every` needs
  `except_every`. Leap years before a year are counted in closed form
  (inclusion–exclusion over the rule's divisors), so any year costs the
  same. A calendar whose epoch names a missing calendar or a date that
  doesn't exist, or whose epoch chain loops, is a problem and starts at
  tick 0; calendars placed through it are placed from there, with no
  problem of their own.
- **Display.** A span is shown in the coarsest whole units both its ends
  fall on, never coarser than its precision: a month written in one
  calendar shows as the days it covers in another; a range covering a
  whole year shows as the year ("1182 AC"); a span that doesn't start and
  end at midnight shows times of day ("14 Thaw 1182 AC, 18:00 – 16 Thaw
  1182 AC, 10:00", or "…, 18:00 – 21:00" within a day). Seconds show only
  if not zero or the precision is seconds. The epoch label follows only
  the last year ("Harvest 1181 – Thaw 1182 AC"); negative years show as
  "-12".
- **Gaps.** No gap is "the same day"; under a minute "moments later";
  then whole minutes, hours and days (rounded down); under a year "about
  N months" (rounded); then "N years" (rounded). A month is the default
  calendar's average year over its number of months.
