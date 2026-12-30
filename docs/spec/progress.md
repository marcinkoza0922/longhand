# Word counts, goals and Progress

## Counts and sessions

### PROGRESS-001

Count one word per whitespace-separated token containing
at least one letter or digit. Counting MUST remove recognized draft formatting,
image markup and layout fence lines while retaining prose inside layouts.
For example, `A twenty-one-gun salute — 21 guns` counts as five words.

### PROGRESS-002

The status bar MUST incorporate live prose from the active
scene or combined Draft into selection, scene, containing section and overall
counts where applicable. An open scene in a series MUST use its own
manuscript for the overall count. The saved manuscript total in **Progress**
MUST follow the active draft defined in [PROJECT-013](project.md#project-013).

### PROGRESS-003

The first scene prose change MUST start a writing session.
Further scene changes extend it across documents. A gap of at least 30
minutes or closing the project MUST end the session at its last change.
Changing a Codex entry MUST NOT count as writing.

### PROGRESS-004

For each successful scene editor save during a session,
compute the new word count minus the previous saved count. Add positive
deltas to words added and the magnitude of negative deltas to words removed.
Net MUST equal added minus removed. An equal-length replacement contributes
zero. A session with no additions or removals MUST produce no log entry.

| Saved scene counts | Added | Removed | Net | Log entry |
|---|---|---|---|---|
| 400 → 460 → 450 | 60 | 10 | 50 | Yes |
| 400 → 380 → 400 | 20 | 20 | 0 | Yes |
| 400 → 400 | 0 | 0 | 0 | No |

### PROGRESS-005

The running session MUST be kept in local UI state. On
completion, append a whole JSON line to `stats/sessions.jsonl`, retaining
existing lines and adding a missing line break first. Record UTC start and
end times to the second, additions, removals, nonzero net changes by scene,
per-scene addition and removal totals including zero-net activity, and any
session goal. Report append errors. [SAVE-018](persistence.md) covers
interrupted sessions.

### PROGRESS-006

A missing session log MUST mean no completed sessions.
Ignore blank lines and report malformed lines by number while counting
valid records. Summaries MUST include a nonempty running session. Assign
all changes in a session to the local calendar date it began, including
changes after midnight.

## Goals and projections

### PROGRESS-007

The Outline **Goal** cell MUST write the optional
`goal_words` on the scene. A chapter goal MUST equal the sum of its
scenes’ specified goals and be absent when none has a goal.

### PROGRESS-008

**Words** in Progress MUST edit project defaults under
`[goals]` in `longhand.toml`. These are the manuscript target, deadline,
daily target and default session target. Per-manuscript overrides in
Manuscript settings MUST inherit each absent field independently. A reset
restores inheritance.

### PROGRESS-009

A word goal MUST accept a positive whole number, allowing
commas, underscores and grouping spaces. Blank clears it. A deadline MUST
accept a valid calendar date such as `2027-06-30` or blank. While a field
is invalid, Progress MUST show the error and withhold the invalid form.
Valid edits MUST save without requiring a separate confirmation.

### PROGRESS-010

A new session MUST take the active manuscript’s effective
session goal unless **Set session goal** supplied a one-session override.
That command MUST affect the current session when one is running, otherwise
the next. Blank removes the goal for that session. Compare the goal with
session net words.

### PROGRESS-011

With **Words** selected, the status bar MUST prefer today’s
net against a positive daily goal unless a manual session target is active.
Otherwise show session net and any goal when a session or goal exists.
For a book, today’s count MUST use the current membership of recorded scene
IDs across finished and running sessions. Announce crossing the daily target
at most once per local date and book scope during a workspace lifetime.

### PROGRESS-012

The project streak MUST count consecutive local days with
net words at least the positive daily goal. Without one, any counted session
qualifies, even on a day of cuts. Start at today if it qualifies and at
yesterday otherwise. An unfinished today preserves the previous streak.

### PROGRESS-013

Project calculations MUST use these rules, counting days
without sessions as zero. A missing target leaves words remaining, required
pace and projected finish unset.

| Measure | Rule |
|---|---|
| Words remaining | Greater of zero and target minus saved manuscript words |
| Pace | Net over 14 calendar days including today, divided by 14 |
| Required daily words | Remaining divided by days through deadline inclusive, rounded up. Unset for absent, invalid or past deadlines |
| Projected finish | Today when complete. Otherwise requires positive pace. Round remaining divided by pace up to whole days, cap at 36,500 days and count today as day one |

For example, 1,000 words remaining on 14 December with 1,400 net words
over the preceding 14 days including today projects completion on 23 December.
A deadline of 23 December requires 100 words per day.

## Progress dialog

### PROGRESS-014

**Progress** MUST open over the current pane. Escape or
**Close** MUST return to its document. Progress MUST preserve the chosen
detail, scope, review metric and target, and visibility of streak and
projection in device-local project state. A missing selected manuscript
MUST fall back to **Whole project**.

### PROGRESS-015

**Words** MUST show the project totals, 30 days through
today, book counts with effective targets and deadlines, chapter counts and
goals, and up to 20 recent sessions. Show the nonempty running session first,
then completed sessions by newest start time. Selecting a book for review
MUST leave the project goals editable in **Words**.

### PROGRESS-016

**Review** MUST support either **Scenes reviewed** or
**Issues resolved** per day, with a positive whole-number target or blank
for counting alone. The status bar MUST follow the selected metric and
scope. Changing detail or stage MUST preserve these choices and word goals.
No named pass is required.

### PROGRESS-017

Apply [REVIEW-030](review.md#review-030) and [REVIEW-031](review.md#review-031) to count
completed scene reviews and closed issues on their own local decision dates.
Remaining MUST equal pending plus changed scenes. Use live text in both panes
for current review status. Whole project MUST include unplaced scenes and
issues linked only to Codex entries. An issue with several passages in one
book counts once there. Dismissals MUST stay separate from resolutions.

### PROGRESS-018

**Words between saves** MUST show added, removed and net
today and support up to 20 earlier recorded days. Whole project uses logged
session totals. For a selected book, use current scene membership and complete
per-scene changes. For older records, retain net alone if the scene map
accounts for the session and the IDs can be located. Mark missing breakdowns
unavailable, including when mixed with complete records for the same day.

### PROGRESS-019

Stage summaries MUST reflect the selected scope. Selecting
a feedback count MUST close Progress and open **Issues** with the associated
scope and filters. **Save snapshot** requires History and covers the project.

| Stage | Emphasis |
|---|---|
| Plan | Nonblank scene synopses and scenes at Idea or Outline |
| Draft | Words, target and today’s net |
| Revision | Reviewed and changed scenes, open and resolved issues |
| Editing | Accepted and rejected suggestions, open and resolved comments. Count decisions today only with a matching decision date |
| Proofreading | Spelling and grammar results and check coverage |
| Complete | Word count, open feedback and latest project snapshot if present |

## Observations

The [status bar](../../crates/longhand/src/workspace/status_bar.rs) and
[section totals](../../crates/longhand-core/src/project/sections.rs) sum
descendants without applying the exclusion mask. The
[saved manuscript total](../../crates/longhand-core/src/project/scenes.rs)
applies it. With excluded scenes these figures can disagree even after saving.

## Evidence

| PROGRESS | Implementation | Representative tests |
|---|---|---|
| 001–002 | [Text](../../crates/longhand-core/src/text.rs), [status bar](../../crates/longhand/src/workspace/status_bar.rs) | [counts_words](../../crates/longhand-core/src/text.rs), [word_counts_are_live](../../crates/longhand/src/workspace/tests.rs) |
| 003–006 | [Session recording](../../crates/longhand/src/workspace/writing.rs), [log](../../crates/longhand-core/src/stats.rs) | [a_session_starts_with_a_change_and_counts_each_save](../../crates/longhand/src/workspace/tests/writing.rs), [days_are_local_days_by_the_start](../../crates/longhand-core/src/stats/tests.rs) |
| 007–011 | [Goals](../../crates/longhand/src/progress.rs), [book defaults](../../crates/longhand-core/src/project/series.rs) | [goals_are_edited_in_progress_and_saved](../../crates/longhand/src/workspace/tests/writing.rs), [daily_counts_follow_the_book_across_sessions](../../crates/longhand/src/workspace/tests/series.rs) |
| 012–015 | [Calculations](../../crates/longhand-core/src/stats.rs), [dialog](../../crates/longhand/src/workspace/writing/progress_modal.rs) | [the_streak_counts_days_meeting_the_daily_goal](../../crates/longhand-core/src/stats/tests.rs), [the_summary_says_what_is_left and data_from_a_project](../../crates/longhand/src/progress/tests.rs) |
| 016–019 | [Review totals](../../crates/longhand-core/src/stats/revision.rs), [review goals](../../crates/longhand/src/workspace/revision/progress.rs), [stages](../../crates/longhand/src/progress/render/stage.rs) | [a_shared_finding_counts_once_per_scope_and_only_while_closed](../../crates/longhand-core/src/stats/revision/tests.rs), [a_day_cutting_reviewing_and_resolving](../../crates/longhand/src/workspace/tests/revision_progress.rs) |
