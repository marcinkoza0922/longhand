# Timeline

**Time model.** Internally every point in story time is an absolute signed
64-bit tick count (seconds from a project epoch). Calendars only affect how
ticks are displayed and entered.

A date can be:
- **exact**: `at = "1182-03-14T18:00"`
- **fuzzy**: a range plus a precision, such as "spring of 1182" or "sometime in year 3"
- **relative**: `after = { event = "the-wedding", offset = "2d" }`, resolved
  when the timeline loads

```toml
# timeline/calendars/calder.toml
name = "Calder Reckoning"
epoch_label = "AC"
hours_per_day = 24
weekdays = ["Firstday", "Tideday", "Midweek", "Marketday", "Restday"]

[[month]]
name = "Thaw"
days = 30
# …

[leap]
every = 4
month = "Thaw"
extra_days = 1
```

A project has a **default calendar**. More calendars can be added and all of
them map to the same tick line, so conversion between them is automatic.
Astronomical cycles (moons, etc.) are a possible later extension.

```toml
# timeline/events/the-wedding.toml
id = "the-wedding"
title = "Lira and Tobin marry"
time = { at = "1181-09-01", calendar = "calder" }
participants = ["lira", "tobin"]
location = "saint-aldric"
threads = ["the-inheritance"]
depicted_in = ["the-wedding-scene"]     # scenes that show this event on the page
leads_to = ["tobin-leaves"]             # causal links, which may cross threads
provenance = "agent"
source_hashes = { the-wedding-scene = "b3:9f2c…" }
```

**Two orders.**
- *Story order* is the event time.
- *Reading order* is the scene's position in `structure.toml`.

Scenes have a story time too, either their own `time` field or the times of
the events they depict. The timeline view can lay items out on either axis and
draw the mapping between them, which shows flashbacks and non-linear
structure. **Parallel POVs** appear as swimlanes, grouped by POV character
or by thread.
