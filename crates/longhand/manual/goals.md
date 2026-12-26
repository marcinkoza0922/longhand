# Goals and progress
<!-- keywords: targets, statistics, stats -->

Longhand counts your words as you write, lets you set goals for scenes, the
manuscript, each day and each sitting, and keeps a history of your writing
sessions so you can see how the book is coming along.

## Word counts
<!-- keywords: statistics, total words, character count -->

The status bar at the bottom of the window always shows:

- **Selection**: the words selected, while there is a selection.
- **Scene**: the open scene's words, as you type.
- **Chapter**: the words in the open scene's chapter, under the name of your novel's
  [lowest level](structure.md#levels).
- **Manuscript** counts every chapter. In a series, a scene’s count follows its book. Progress shows the total for the whole project.

The binder shows the count of each scene, chapter and part beside its title.

A word is anything between spaces that has a letter or a digit in it, so a
dash or a scene break on its own doesn't count. Markdown markers such as
`*` don't count as words either.

## Scene goals
<!-- keywords: word target, scene length -->

To give a scene a word goal, open it and type a number in **Goal** in the
inspector's scene form ({workspace::FocusInspector}); until a scene of the
novel has one, the field is under **More**. The scene's words are shown
against it there. It is stored in the scene's details as `goal_words`.
Leave it empty for no goal.

<!-- m7: check against implementation -->
A chapter's goal is the sum of its scenes' goals. It is shown, not stored.

<!-- m7: check against implementation -->
## Project goals
<!-- keywords: target word count, book length, nanowrimo, word count goal -->

Goals for the whole book are set in the [Progress view](#the-progress-view),
on the Goals page of [Manuscript settings](settings.md#manuscript-settings) (the
same goals), or by hand in `longhand.toml`. Every one is optional:

```toml
[goals]
words = 90000            # the manuscript's target
deadline = "2027-06-30"  # when you want to be done
daily = 1000             # words a day
session = 500            # the goal each new writing session starts with
```

Set a **Manuscript target** and **Deadline** to see how many words you need
to write each day. Your **Daily goal** determines your streak. **Session goal**
sets the default for new writing sessions.

In a series, Progress shows the project totals and each book’s word count,
target and deadline. Edit the project defaults in Progress. To give a book
its own goals, choose it at the bottom of Project settings and open Goals.
Reset a field to follow the project default again.

<!-- m7: check against implementation -->
## Writing sessions
<!-- keywords: sprint, daily words, streak, timer -->

A **writing session** starts the first time you change a scene's prose after
opening the project, or after 30 minutes without writing. It ends after 30
minutes without a change, or when you close the project. Editing the Codex
doesn't count.

Each time a scene is saved, the words it gained count as added and the
words it lost as removed, for the session and for that scene.

With a daily goal, the status bar shows today's net words across sessions
and your target ("Today: 318 / 600"). Hover over it to see this session's
count. When you reach the target, the count changes color and the status
bar says "Daily goal met" once. Click the count to open Progress.

While a book is open, Today counts the net changes to the scenes currently
in that book. Moving a chapter moves its contribution to Today. A writing
session can span several books and keeps the goal it started with. Progress
keeps the shared session history.

Without a daily goal the bar shows the session's words and any session
goal. **Set session goal…** ({workspace::SetSessionGoal}) gives this
session, or the next if none is running, its own target. The bar shows
that target until the session ends. Future sessions use the novel's
default again.

When a session ends it is added to `stats/sessions.jsonl` in the project,
one line per session, so your history is versioned with the book. A
session that was still running when Longhand stopped unexpectedly is saved
the next time you open the project. Days are your local days, counted by
when a session started.

<!-- m7: check against implementation -->
## The progress view
<!-- keywords: statistics, stats, dashboard, word count history -->

Choose **View › Progress** ({workspace::OpenProgress}) or click the daily or session count in the
status bar. **Proofreading** shows the project’s spelling and grammar count
and how many documents Longhand has checked. Progress also shows the
following information.

- the manuscript against your word target, as a bar, with the words left;
- with a deadline, the words a day you need to make it;
- at your pace over the last 14 days, the date you'd finish;
- your words per day for the last 30 days, as a bar chart, with your daily
  goal as a line;
- your **streak**: days in a row you met the daily goal (or, with no daily
  goal, days in a row you wrote at all);
- each chapter with its words and goal;
- your last 20 sessions.

Choose **Words** to edit these goals. Longhand saves them to
`longhand.toml`. Click **Streak** or **Projected finish** in the header
to hide or show each one. The same commands are under **View ›
Progress Options** as **Toggle Writing Streak** and **Toggle Projected Finish Date**.

## Revision progress
<!-- keywords: rewrite, revision goal, scenes reviewed, findings resolved, words cut, daily target -->

Choose **Revision** in Progress to count a day of editing. For example,
to check three scenes a day for dialogue, follow these steps.

1. Click **Start revision pass…** and pick or create *Dialogue*. This
   starts the [pass](revision.md#revision-passes) in the editor too.
2. In a series, leave **Whole project** selected or choose one book.
3. Click **Daily goal…** or press {progress::FocusGoals}. Choose
   **Scenes reviewed**, enter `3` and confirm. Leave the number blank
   to show a count without a target.
4. Choose **Next scene to review**. After reading, choose **Story ›
   Revision Pass › Finish Scene Review** ({workspace::FinishSceneReview}), even if you
   didn’t change a word. Use **Next Scene to Review** to continue.

The status bar follows your daily revision goal. Click it to return to
Progress. The list puts scenes still to check first. Click any scene to
open it. A **Changed** scene keeps its credit but comes up again for
[another look](revision.md#reviewing-a-scene). **Reopen Scene Review**
removes the credit.

For a continuity pass, try **Findings resolved** instead. A finding with
passages in two books counts once for the project and appears in either
book. Reopening removes it from the total. Dismissals have a separate
count. With no active pass you see findings across all passes.

**Words between saves** shows gains, cuts and the net change together.
If you cut 800 words and add 200 before saving, that save counts as 600
removed. Moving, splitting and merging scenes earn no words. **All saves**
includes writing outside the pass. A dash means an older session lacks
the detail to calculate the figure, or a scene ID in that session is
no longer in the project. Try **Whole project** for those totals.

Choose **Words** again to return to your writing goals. Switching views
leaves the pass active until you stop it. Longhand remembers these display
choices and the daily revision goal on this device for this project.

<!-- m7: check against implementation -->
## Goals and agents
<!-- keywords: ai -->

An agent working on your project sees the manuscript's word count and your
goals in the project overview it reads first (see [Agents](agents.md)).
