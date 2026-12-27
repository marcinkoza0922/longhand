# Simplicity (milestone 19, done)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

Less on screen until it is wanted. Nothing was removed: every command keeps
its place in the palette, and no file format changed. What was decided is in
the part of the design each belongs to; this is why, and what was settled on
the way.

## Quieter new novels

**Before.** A new novel's binder had one scene, and under it five entity
types at "(0)", Calendars, Story and Notes.

**Now.** [Types with no entries aren't
listed](../sections/codex.md#types-with-no-entries), except Characters and
Locations, and neither is Calendars until the novel has one. Counts of zero
aren't shown.

**Settled.**

- Story is always listed, since it is also the way to the timeline and
  Progress. Notes stays too, as [decided](../sections/notes.md#folders-and-files).
- A type the writer made is always listed: they asked for it by name, and it
  would vanish the moment it was made.
- A filter finds what isn't listed.

## A shorter scene form

**Before.** The inspector showed seven fields for every scene, then a Facts
section that repeated the chapter and the word count the binder and the
status bar already show.

**Now.** [Four fields, and the rest behind More](../ui/README.md#the-scenes-form).
Facts is gone: the words against the goal are under Goal.

**Settled.** A writer who dates every scene wants Time on the new ones too,
so once any scene in the novel uses a field, it is always shown. A field
that is shown stays while its scene does: emptying the novel's only goal to
type another doesn't take the field away under the cursor.

## An inspector that hides itself

**Before.** In Settings, Progress, the type editor and the manual, the
inspector was a column that said "Open a scene or a Codex entry to see its
details here."

**Now.** [It is its rail there](../ui/page-and-panels.md#where-there-is-nothing-to-inspect),
and it returns with the next document.

## One word per thing

**Before.** [The Codex](../sections/codex.md#the-rename) settled that it
holds *entries* to the writer and *entities* in code. Parts of the app
followed that ("No scene mentions this entry yet"), and others didn't ("New
entity…", "3 sheets use this type"). "Facts" was both a story record and a
section of the inspector, and one command was "Mark Confirmed" in the menu
and "Approve agent item" in the palette.

**Now.** [One word for each](../ui/README.md#one-word-per-thing), in the
app, its messages and the manual, with a test for it.

## A smaller Revise menu

**Before.** Fifteen items on four subjects: revision passes, the bottom
panel's tabs, agents' proposals, and git.

**Now.** Revise has seven, git is under **File › Version Control**, and
Story's commands on findings are under **Findings** ([Menus](../ui/menus.md#the-menus)).

## Along the way

`cargo xtask shot --new` draws a novel as it is when just made, rather than
the sample one.
