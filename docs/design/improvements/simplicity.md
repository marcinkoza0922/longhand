# Simplicity (milestone 19, planned)

Less on screen until it is wanted. Nothing is removed: every command keeps
its place in the palette, and no file format changes.

## Quieter new novels

**Today.** A new novel's binder has one scene, and under it five entity
types at "(0)", Calendars, Story and Notes.

**Plan.**

- Types with no entries aren't listed, except Characters and Locations. The
  Codex's **+** ([First fixes](first-fixes.md#-in-the-binder)) offers every
  type, and making an entry brings its type into the list.
- Calendars is listed once the novel has one of its own.
- **Show empty types**, in the Codex's menu, lists them all, and is kept in
  UI state. The types stay on disk, so agents see no difference.
- Counts of zero aren't shown.

**To settle.** Whether Story is hidden too while it has no records. Proposed:
no, since it is also the way to the timeline and Progress. Notes stays
shown, as [decided](../sections/notes.md#folders-and-files).

## A shorter scene form

**Today.** The inspector shows seven fields for every scene, then a Facts
section that repeats the chapter and the word count the binder and the
status bar already show.

**Plan.** Title, Status, POV and Synopsis are always shown. Goal, Time and
Threads are behind **More**, and each is shown without it once filled in.
Whether More is open is kept in UI state. The Facts section goes: the words
against the goal move under Goal.

**To settle.** A writer who dates every scene wants Time on the new ones
too. Proposed: once any scene in the novel uses a field, it is always shown.

## An inspector that hides itself

**Today.** In Settings, Progress, the type editor and the manual, the
inspector is a column that says "Open a scene or a Codex entry to see its
details here."

**Plan.** Where there is nothing to inspect, it becomes its
[rail](../ui/page-and-panels.md#collapsible-sidebars), and it returns with
the next document. This is the app's doing, not the writer's choice, so
`hide_inspector` doesn't change, as in focus mode. The story views keep it,
since it follows their selection. A writer who opens it anyway keeps it
open until they leave that page.

## One word per thing

**Today.** [The Codex](../sections/codex.md#the-rename) settled that it
holds *entries* to the writer and *entities* in code. Parts of the app
follow that ("No scene mentions this entry yet"), and others don't ("New
entity…", "3 sheets use this type"). "Facts" is both a story record and a section of the inspector, and
one command is "Mark Confirmed" in the menu and "Mark reviewed" in the
palette.

**Plan.**

| The app says | Instead of |
|---|---|
| entry | entity, sheet |
| type | entity type |
| event, fact, thread, by name | record |
| Mark reviewed | Mark Confirmed |
| Spelling and grammar | Diagnostics |

The old words stay as search keywords in the palette and the manual.
Command names in `keymap.toml`, files on disk and the agents' tools don't
change. A test goes through the labels of the palette and the menus and
fails on the old words.

## A smaller Revise menu

**Today.** Fifteen items on four subjects: revision passes, the bottom
panel's tabs, agents' proposals, and git.

**Plan.**

- **Revise**: Start and Stop Revision Pass; **Manage Passes ▸** (Accept All
  Marks, Rename, Recolor, Delete); Review, Spelling and Grammar; **Proposals
  ▸** (Accept, Reject, Undo Agent Task).
- **File › Version Control ▸**: Checkpoint, History, Restore Version, Push,
  Large Files.
- **Story**: the six commands on findings go into **Findings ▸**.

[Menus](../ui/menus.md#the-menus) is updated with it.
