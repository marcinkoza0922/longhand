# Discoverability (milestone 20, done)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

The app shows what can be done from where the writer is, instead of
expecting them to know a command's name. What was decided is in the part of
the design each belongs to; this is why, and what was settled on the way.

## Empty views with buttons

**Before.** The thread graph said "New thread and New event in the command
palette add them." The timeline's message talked about frontmatter, and was
never seen in a new novel, which listed its one undated scene instead.

**Now.** [One empty state for every place](../ui/README.md#empty-places):
what it is for, the buttons that start it, and its section of the manual.
The story views' headers have [**New**](../ui/views/story-switcher.md#new-in-the-header), since
adding the second is as hard to find as the first.

**Settled.** A finding is about some text, and the Findings view has none
selected. So **New finding…** there asks for the scene, opens it, and says
to select the text and choose the command again.

## A palette that starts with what fits

**Before.** Recently run commands came first, then every command by name.
The first time, that was "About Longhand" and "Accept all marks of pass…".
Commands that couldn't run where the writer was looked like the others.

**Now.** [Recent, Find and go to, Suggested, then All commands](../ui/keymaps.md#what-the-palette-lists),
with the ones that can't run dimmed and last.

**Settled.** A dimmed command can still be picked: it says where it works
("“Move entry to group” works on an entry"), which teaches more than a row
that does nothing. Exact short names (`:w`) win even when dimmed.

## No dead ends

**Before.** In a scene's form, **Add…** under Threads was greyed out when the
novel had no threads, with no reason given. POV in a novel with no entries
offered only "None".

**Now.** [A picker makes what it doesn't list](../ui/keymaps.md#pickers-that-create),
without leaving the scene. A control that is disabled says why in its
tooltip.

**Settled.**

- POV, participants and a fact's characters make a character, a location
  field a location, and a reference field the type it refers to. **Link
  to…**, or a novel without that type, asks for the type after the name.
- A scene isn't made this way ("Depicted in"): it needs a place in the
  manuscript, so it is made there.
- Types are made the same way, in the picker that asks for one.

## Add to Codex

**Before.** New entry… started from an empty name and left the scene for the
new entry.

**Now.** [**Add “Lira Hale” to Codex…** and **Another name for…**](../editor/entity-links.md#from-the-prose-to-the-codex)
on a selection or a word, in every prose editor.

## A sample novel

**Before.** A new writer started with an empty novel and couldn't see what
the Codex, the timeline or findings look like in use. The sample the
development tools use wasn't in the app.

**Now.** [**Open the sample novel**](../sample-novel.md), on the welcome
screen and in the Help menu.

**Settled.** The copy goes in the app's own data folder, so it doesn't ask
where. It is the tools' sample, without the problems that one has on purpose.
