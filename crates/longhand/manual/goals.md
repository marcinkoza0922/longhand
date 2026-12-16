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
- **Manuscript** counts every chapter. In a series, a scene’s count follows its book. The Project row and Progress still show the total for the whole project.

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
on the Goals page of [Project settings](settings.md#project-settings) (the
same goals), or by hand in `longhand.toml`. Every one is optional:

```toml
[goals]
words = 90000            # the manuscript's target
deadline = "2027-06-30"  # when you want to be done
daily = 1000             # words a day
session = 500            # the goal each new writing session starts with
```

With a deadline, Longhand works out how many words a day you need to make
it.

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

Choose [**Story Tools**](story.md#switching-views) **› Progress**
({workspace::OpenProgress}) or click the daily or session count in the
status bar. Progress shows the following information.

- the manuscript against your word target, as a bar, with the words left;
- with a deadline, the words a day you need to make it;
- at your pace over the last 14 days, the date you'd finish;
- your words per day for the last 30 days, as a bar chart, with your daily
  goal as a line;
- your **streak**: days in a row you met the daily goal (or, with no daily
  goal, days in a row you wrote at all);
- each chapter with its words and goal;
- your last 20 sessions.

You can edit the goals there; they are saved to `longhand.toml`.

<!-- m7: check against implementation -->
## Goals and agents
<!-- keywords: ai -->

An agent working on your project sees the manuscript's word count and your
goals in the project overview it reads first (see [Agents](agents.md)).
