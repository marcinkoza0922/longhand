# Writing aids

- Word counts for the selection, scene, chapter and manuscript.
- Goals per scene and per project, plus session goals.
- Session history goes to `stats/sessions.jsonl`, with a progress view.
- [Review progress](../improvements/unified-review/progress.md) adds a
  per-scene breakdown to new sessions, review decisions
  outside sessions, and local choices for goals, streaks and projections.
- Focus mode (hides all panels) and typewriter scrolling.
- Typographic autocorrect (quotes, dashes, ellipses) that can be turned off.

**In the app (milestone 7).**

- **Counts.** The status bar already counts the selection, scene, chapter
  and manuscript (`longhand_core::text::word_count`). A chapter's goal is
  the sum of its scenes' `goal_words`; it is shown, never stored.
- **Goals** live in `longhand.toml`; all are optional:

  ```toml
  [goals]
  words = 90000            # the manuscript's target
  deadline = "2027-06-30"  # a date, for "words a day needed"
  daily = 1000             # words a day
  session = 500            # the default goal of a new session
  ```

- **Sessions.** A session starts with the first change to scene prose
  after the project opens, or after 30 minutes without one, and ends after
  30 minutes without one or when the project closes. Entity sheets don't
  count. On each autosave, a scene's word count minus its count at the last
  save goes to the session's `added` (if positive) or `removed`, and to
  that scene's net. The running session lives in UI state
  (`~/.local/state`); it is appended to `stats/sessions.jsonl` when it
  ends, so the file only grows by whole lines and merges cleanly in git. A
  session left in UI state by a crash is appended the next time the
  project opens. A line:

  ```json
  {"start":"2026-12-14T09:02:11Z","end":"2026-12-14T10:15:40Z","added":1320,"removed":210,
   "scenes":{"dockside":980,"customs-house":130},"goal":500}
  ```

  Days are local days, by a session's start. Lines that don't parse are
  reported and skipped. `longhand_core::stats` reads, appends and
  aggregates (words per day, streaks, pace, projections), with no GUI.
- **Status bar** shows today's words against the daily goal or the
  session's count. Clicking opens Progress. "Set session goal…" asks for
  a number in the palette.
- **Progress view** (`Ctrl+Alt+V` then `P`; `leader v p`), in the editor
  area like the story views: the manuscript against `words` (bar, words
  left); with a `deadline`, the words a day needed; at the pace of the last
  14 days, the projected finish date; words per day for the last 30 days as
  a bar chart, with the daily goal as a line; the streak (days in a row
  meeting the daily goal, or writing at all if there is none); chapters
  with their words and goals; the last 20 sessions. The goals are editable
  there and saved to `longhand.toml`.
- MCP `project_info` reports the manuscript's words and the goals.

**Settled while building it (goals and progress).**

- Dates and time zones use `jiff`. A day is a local day in the system's
  time zone, by a session's start; a day's words are its sessions' net
  words (added minus removed), so a day of cutting can be negative.
- A session's `end` is its last change, not the idle check. A session
  with nothing added or removed (typing undone before the autosave) isn't
  written. Ending a session schedules the auto-commit like a save; its
  summary says "Recorded writing sessions". The folder watcher doesn't
  read `stats/`, so the app's own append is no external change.
- Streak: days in a row back from yesterday that meet the daily goal (net
  words ≥ `daily`), or that have any session without one; today joins once
  it qualifies, and an unfinished today never breaks it.
- Pace: net words of the last 14 days, today included, over 14. Projected
  finish: words left over pace, today counting as day one; none at a pace
  of zero or less, and at most a century out. Words a day needed: words
  left over the days to the deadline, today and the deadline included; none
  once it has passed.
- With a daily goal the status bar shows "Today: 318 / 600", including
  finished sessions and any running session started today. The tooltip
  shows the session count. Crossing the target shows "Daily goal met"
  once that day. A manually set session goal takes the session count back
  to the bar until that session ends.
- Otherwise it shows "Session: 412 / 500" or "Session: 412 words",
  hidden while no session runs and no goal is set. Both daily and
  session counts take the success color once the target is met.
- "Set session goal…" (`workspace::SetSessionGoal`, palette and the
  Progress row's context menu) sets the running session's goal, or the
  next one's if none runs; it doesn't change `[goals] session`. Empty is no
  goal. The goal a session had is kept in its line.
- Progress (`workspace::OpenProgress`, "Open progress") is also a row at
  the end of the binder, after Threads; Enter on any view row opens it. Its
  key context is `Progress` (its goal fields: `Progress > Input`).
  Up/Down/PageUp/PageDown/Home/End scroll it (Helix/Vim: `j`/`k`,
  `Ctrl+D`/`Ctrl+U`, `g g`, and `g e` or `G`); `Ctrl+Alt+F` ("Progress:
  edit goals") goes to the goal fields, Escape leaves them. The running
  session counts in it and heads the session list ("so far").
- Goals are edited in the view's fields (numbers may have thousands
  separators; deadline `YYYY-MM-DD`; empty for none), checked as typed,
  and saved with the autosave through `Project::set_goals`; a field that
  doesn't parse shows why and isn't saved.
- The chart is drawn from divs, not GPUI Kit's bar chart, which has no
  reference line: a bar per day, green where the daily goal was met, red
  where more was removed than added, the goal as a line with its number on
  the axis, and a legend.
- MCP `project_info` has a "Goals" line (target, words left, deadline and
  words a day needed, daily and session goals) and a "Writing sessions"
  line (today's words, streak, 14-day pace and the finish it projects).
- **Focus mode** ("Toggle focus mode": `Ctrl+Alt+Z`; `leader z`) hides
  the binder, inspector, bottom panel, status bar and the editor's header,
  keeps the prose column centered, and makes the window fullscreen
  (`[focus] fullscreen = true` in `config.toml`). The same command leaves
  it and restores what was shown; panel toggles still work inside it.
  Text outside the cursor's paragraph is dimmed (`[focus] dim =
  "paragraph"`; `"sentence"` or `"none"`). The [page](../ui/page-and-panels.md#the-page)
  widens with the window unless the writer sets `[focus] measure`. Focus mode isn't remembered
  between runs.
- **Typewriter scrolling** ("Toggle typewriter scrolling"; palette only,
  saved as `[editor] typewriter` in `config.toml`) keeps the cursor's row
  at the middle of the editor as it moves, with room after the last line so
  the end of a scene can reach the middle too. It works in and out of
  focus mode.
- **Typographic autocorrect** (`[editor] autocorrect = true`, the default)
  applies as you type in prose, but not in inline code,
  code blocks or frontmatter: `"` and `'` become curly, opening after a
  space, the start of a line, an opening bracket or a dash, and closing
  otherwise (an apostrophe in or after a word is `’`); `--` becomes `—`;
  `...` becomes `…`. Backspace (or undo) right after a replacement puts back
  what was typed.

Settled while building focus mode, typewriter scrolling and autocorrect:

- **Focus mode.** Leaving it restores the panels as they were on entering,
  or as the writer toggled them inside it. Fullscreen is left on leaving
  only if focus mode turned it on; a window that was already fullscreen
  stays so. UI state saved meanwhile (a panel toggle, quitting) records
  the panels as leaving would restore them, so the next run opens without
  focus mode and with the writer's panels. Focus mode hides the menu bar
  (except while opened with `Alt` or `F10`), the formatting toolbar and
  scene heading, and shows a faint bottom-right word count (`[focus]
  word_count = true`) that fades while typing and returns on pause. By
  default `[focus] clean_page = true` also turns on [Clean page](README.md#clean-page). Leaving restores the
  previous Clean page choice. Show **Leave focus mode** near the top edge
  as the pointer approaches and in the prose context menu, even with the
  word count hidden. An entity sheet in focus mode
  shows only its prose, until "Focus the fields" (`Ctrl+Alt+F`; `g f`)
  brings the header and fields back, and "Focus the prose" hides them
  again. The dimming fades the text color by 70% outside the lit
  paragraph or sentence (`longhand_core::motion::around_cursor`: the one
  containing the cursor or ending at it, so typing at its end keeps it
  lit; on a blank line or between sentences nothing is lit), through a
  decoration layer of its own, so syntax styling, marks and squiggles
  stay as they are under it. A selection lights every paragraph or
  sentence it touches.
- **Typewriter scrolling** uses the editor's own reveal with smooth cubic
  ease-out when reduced motion is off: the cursor is
  kept that many rows clear of the edges ("surrounding lines", clamped to
  half the viewport, which centers it), and every selection change, also a
  programmatic one (search, a jump, a modal motion), reveals it that way.
  Outside typewriter mode, 3 surrounding lines keep the active line off
  the bottom edge. In normal and selection modes the viewport follows the
  block cursor immediately so repeated motions cannot outrun it. The prose
  scrollbar fades away while typing.
  `[editor] caret_blink` configures `"blink"`, `"slow"` or `"steady"`.
  The default room after the last line (half a viewport) lets the end
  reach the middle. While the mouse button is down it doesn't center, so a
  drag doesn't run away; on release, the clicked row comes to the middle.
  The wheel scrolls freely; the next cursor move recenters. Turning it on
  centers at once.
- **Autocorrect** (`longhand_core::autocorrect`, rules and edge cases in
  its module doc):
  - After an em or en dash a quote closes if one of its kind is open in
    the paragraph ("I was going to—" she broke off), else it opens
    (He stopped—"No!").
  - An apostrophe at the start of a word can't be told from an opening
    quote while it is typed: it opens, and a few known elisions become
    apostrophes when the word ends: ’tis, ’twas, ’twere, ’twould, ’twill,
    ’twixt, ’em, ’til, ’cause, ’bout, rock ’n’ roll, and two digits with an
    optional `s` (’90s). A quoted ‘90 days’ thus needs a Backspace.
  - `—` alone on a line followed by `-` becomes `---` (a thematic break or
    a YAML fence); `<!--` stays; a backslash-escaped character stays as
    typed. HTML comments and inline code from an unclosed opening backtick
    on are left alone too.
  - Only typing is corrected (keys and IME commits, in any keymap's insert
    mode), not pastes, undo, Vim/Helix `r` replacements or edits from
    agents. The correction is its own undo step: undo puts back what was
    typed, with the cursor after it. Backspace right after it does the
    same, until the cursor moves or more is typed. Entity sheets' prose is
    corrected too; sheet fields and dialogs are not.
