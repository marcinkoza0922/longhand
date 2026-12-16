# Revision
<!-- keywords: editing, rewrite, redraft, second draft, track changes -->

Longhand gives you four ways to revise without losing track of what changed:

<!-- m7: check against implementation -->
- **Comments**: margin notes on a stretch of prose, with replies, that you
  resolve when they're dealt with.
- **Suggestions**: a proposed replacement for a stretch of prose, from you,
  from the spelling and grammar checker or from an agent, that you apply or
  reject.
- **Revision passes**: named passes ("Pass 2 – dialogue") that mark every
  edit you make while the pass is active, so you can review them later.
- **Snapshots**: every project is a git repository, and Longhand commits
  your work as you go, so an earlier version of any scene is always there.

Comments and suggestions are described in
[Annotations, spelling and grammar](annotations.md#comments-and-suggestions);
snapshots in [Version control](files.md#version-control). This chapter is
about revision passes.

<!-- m7: check against implementation -->
## Revision passes
<!-- keywords: track changes, drafts, editing round, revision mode -->

A revision pass is a named round of revision with its own color. While a
pass is active, every change you make to a scene's prose is marked, and the
marks stay until you accept or revert them. You can see at a glance what a
pass touched, what the text said before, and keep or undo each change.

Codex entries aren't marked; only scenes are.

<!-- m7: check against implementation -->
### Starting and stopping a pass
<!-- keywords: begin pass, end pass -->

1. Run **Start revision pass…** ({workspace::StartRevisionPass}).
2. Pick a pass from the list, or type a new name ("Pass 2 – dialogue") to
   create one. A new pass gets the next free color.
3. Write. The status bar shows the active pass with its color
   ("● Pass 2 – dialogue"); clicking it lets you switch to another.

To end the pass, run **Stop revision pass** ({workspace::StopRevisionPass}).
Starting another pass switches to it. The active pass is yours alone: it
isn't stored in the project, so it doesn't follow the project to another
computer.

Passes are renamed, recolored and deleted under **Revise › Manage Passes**,
or from the command palette. Deleting a pass accepts all of its marks.

<!-- m7: check against implementation -->
### What gets marked
<!-- keywords: tracked changes, change bars, highlight edits -->

While a pass is active:

- Text you type or paste is covered by a mark of that pass.
- Editing inside or next to a mark of the same pass extends that mark. The
  mark keeps the original text: what was there before the pass first
  touched it.
- Deleting text leaves an empty mark, drawn as a thin caret-shaped marker
  where the text was.
- Undo takes back the edit and its mark together.

Marked text is underlined in the pass's color, with an icon in the gutter
and a tick on the scrollbar. Hover over a mark to see a card naming the
pass and showing the original text struck through, with **Accept** and
**Revert**.

**View › Marks › Revision Marks** hides or shows the marks. They are
shown by default. A pass keeps marking your edits even on a
[clean page](writing.md#clean-page).

<!-- m7: check against implementation -->
### Accepting and reverting
<!-- keywords: accept changes, reject changes, undo edits, approve -->

- **Accept** keeps the new text and removes the mark
  ({scene_editor::ApplySuggestion}, the same key as applying a suggestion).
- **Revert** puts the original text back and removes the mark
  ({scene_editor::RejectSuggestion}, the same key as rejecting a
  suggestion).
- **Accept all marks of pass…** ({workspace::AcceptAllMarksOfPass})
  accepts every mark of a pass, across the whole manuscript.

To go from mark to mark, use `] v` and `[ v` in Helix and Vim, or
`Ctrl+Alt+]` and `Ctrl+Alt+[` in Standard. The inspector lists the open
scene's marks, grouped by pass, and the annotation picker
({picker::Annotations}) includes them.

Accepted and reverted marks are removed from the project rather than kept,
since a pass can leave hundreds of them; the earlier versions are still in
your project's history.

<!-- m7: check against implementation -->
### Keys

| Action | Key |
|---|---|
| Start or switch pass | {workspace::StartRevisionPass} |
| Stop the pass | {workspace::StopRevisionPass} |
| Accept all marks of a pass | {workspace::AcceptAllMarksOfPass} |
| Accept the mark at the cursor | {scene_editor::ApplySuggestion} |
| Revert the mark at the cursor | {scene_editor::RejectSuggestion} |
| Next and previous mark | `Ctrl+Alt+]` and `Ctrl+Alt+[`; `] v` and `[ v` in Helix and Vim |

Commands shown as "not bound" are in the command palette.

<!-- m7: check against implementation -->
### Defining passes by hand

Passes are stored in `longhand.toml`, so you can also write them there:

```toml
[[revision.passes]]
id = "dialogue"
name = "Pass 2 – dialogue"
color = "thread-3"
```

`color` is one of the eight theme colors `thread-1` … `thread-8`, which
every theme keeps readable (see [Appearance](appearance.md#themes)). The
marks themselves are kept with the scene's comments and suggestions, in
`annotations/<scene>.jsonl` (see [Files](files.md)).
