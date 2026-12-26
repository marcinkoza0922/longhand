# Optional manuscript stages

[Specification](README.md) · [Manuscript settings](../manuscript-settings.md) · [Progress](progress.md)

## Promise to the writer

Create a project, write a novel, work through feedback and export the final
book without touching Stage. This must remain an ordinary, complete path.
New projects and projects with no setting start in **Draft**. Importing an
outline, completing a scene, receiving comments or exporting never guesses
the stage. A blank project with no words is still in Draft.

Offer one **Stage** dropdown under **Manuscript settings › Manuscript**
beside Title and Author. Repeat it in the existing **Progress** dialog next
to its scope. Use the same choices, effective value and save operation.
Optional help reads “Changes what Progress and Issues emphasize.” Use a
standard select. No stage wizard, progress stepper, sidebar marker, status
bar label, startup prompt, completion threshold, nag or congratulations.

| Label | Stored value | Progress emphasis | Suggested emphasis for a general agent review |
|---|---|---|---|
| Plan | `plan` | Scenes with synopses, scenes still at Idea or Outline | Missing motivation, structure, gaps in the world |
| Draft | `draft` | Existing word goals, daily words, estimate | Normal general review with no restrictions or suppression |
| Revision | `revision` | Scenes reviewed, changed scenes, open and resolved issues | Plot, continuity, pacing, arcs, outstanding threads |
| Editing | `editing` | Suggestions decided, comments open and resolved | Clarity, voice, repetition and sentence structure |
| Proofreading | `proofreading` | Remaining spelling and grammar results and scan coverage | Typos, punctuation, grammar and consistency |
| Complete | `complete` | Word total, remaining feedback and last snapshot if present | Answer the specific request. For a general review, flag remaining concerns. |

Move freely in either direction, including from Complete to Draft. Every
control remains available. Stage never changes scene status, completed
reviews, export scope, language settings, issue state, selected layout,
goals, permissions or editing behavior. Manual instructions and explicit
review scope always take priority. Nothing runs an agent automatically.

## Storage and inheritance

Add an optional stage to both `ManuscriptSettings` and `BookSettings` in
`longhand-core/src/levels/settings.rs`, including `RawManuscriptSettings`,
its defaults and manual deserialization. Use one typed enum for the six
valid values, with Draft as the effective default. Omit unset values.
Use the existing manifest editor to preserve comments and unrelated keys.

```toml
[manuscript]
stage = "revision"

[manuscript.books.open-water]
stage = "draft"
```

Implement `Project::effective_stage(book)` alongside `effective_style` in
`project/series.rs`. Resolve explicit book override → project default →
Draft. An explicit Draft must override Revision. Do not write default
keys on create, open, reset or viewing the control. Reset on a book removes
that key and shows **Inherited from project defaults** with its effective
value. Reset on the project removes its key and displays Draft.

- In a single implicit novel the project value is the only setting. In a
  series use the existing **Project defaults** and book selector. Resolve
  actual manuscript IDs through `Project::manuscripts`, `manuscript_of`
  and `scene_manuscript`. Support a single explicitly designated manuscript
  with an override. Make that target selectable even when it is the only
  explicit book. Never write to an arbitrary ancestor folder.
- In Progress, **Whole project** edits the project default, clearly labeled
  **Project stage** in a series. Show a book’s effective stage and Reset
  for that book. For mixed stages do not imply the project default applies
  to every book. Provide a way to select the book before changing its value.
- A new book inherits. Preserve overrides across ID changes and remove
  them with the book using existing book settings behavior. Scene moves
  follow the destination’s effective stage. A Codex entry always uses the
  project default. Unknown stored values must surface a recoverable
  settings error. Never overwrite them on load.

## Effects

**Issues** uses the selected scope’s stage when **Stage priority** is chosen.
A scene or folder inside a book uses that book. Whole project, shared Codex,
unplaced scenes and cross-book scopes use project defaults. Keep a single
Feedback group, with these defaults.

| Stage | Default order |
|---|---|
| Plan, Revision | Issues first within Feedback, then other feedback in reading order |
| Draft, Complete | All feedback together in reading order |
| Editing | Suggestions, then comments, then issues |
| Proofreading | Spelling, Grammar, then Feedback in reading order and Stale records |

Outside Proofreading put Feedback first, then Stale records, Spelling and
Grammar. Include outstanding Previous edits in Feedback. Start with Feedback
expanded, other groups collapsed. In Proofreading
also expand both language groups initially. Remember explicit choices.
Keep the selected key when a stage change affects ordering. Never close,
hide or filter an item solely because of its type or stage.

**Progress** changes only the summary in its existing dialog. Preserve the
writer’s selected detail view, statistics and daily metric. See
[counting rules](progress.md).

**Agent guidance** adds one short line with stage and review priority to
the effective manuscript instructions when a stage is explicitly set or
inherited from an explicit project setting. An implicit Draft should add no
boilerplate or otherwise empty guideline files. Report the effective stage
in MCP even when omitted from disk. Explicit Draft is equally neutral.

**History** stays voluntary. Offer the existing **Save snapshot…** action
beside the stage control in Progress when available, before the writer
changes stage. The action opens the ordinary snapshot flow. The stage
dropdown saves immediately on its own. Do not prompt, create a snapshot,
or require version control on a stage change.

## Wiring and tests

Use `settings/registry/novel_table.rs`, `workspace/novel_settings/source.rs`
(including `override_key`, effective display and inherited values),
`workspace/novel_settings.rs`, `progress/` and
`workspace/writing/progress_modal.rs`. Share the checked settings write
including conflict handling, UI refresh and guidance regeneration. Update
both controls on external changes. An unsuccessful settings write restores
the previous selection. A separate guidance failure reports that the stage
was saved and offers a retry.

Test all six values, absent keys, explicit Draft, inheritance, reset,
one explicit book, a trilogy, moving a scene, rename, malformed input,
external changes, failed save and switching back from Complete. Assert
the manuscript, goals and feedback are identical before and after a stage
change. Test the whole create-to-export path without touching Stage.
