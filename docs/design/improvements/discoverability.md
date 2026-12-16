# Discoverability (milestone 20, planned)

The app shows what can be done from where the writer is, instead of
expecting them to know a command's name.

## Empty views with buttons

**Today.** The thread graph says "New thread and New event in the command
palette add them." The timeline's message talks about frontmatter, and is
never seen in a new novel, which lists its one undated scene instead.

**Plan.**

- One shared empty state for the story views, the bottom panel's tabs and
  the inspector's sections: a sentence on what the place is for, one or two
  buttons that do the first thing, and a link to the manual. No file names
  or frontmatter.
- The timeline shows its own above the Undated list while nothing is dated.
- The story views' headers get **New ▾** (event, fact, thread, finding, as
  fits the view), since adding the second is as hard to find as the first.

## A palette that starts with what fits

**Today.** Recently run commands come first, then every command by name. The
first time, that is "About Longhand" and "Accept all marks of pass…".
Commands that can't run where the writer is look like the others.

**Plan.** With nothing typed, the list has three headed parts: **Recent**
(at most five), **Suggested** for where the keyboard was (a short table per
context: in a scene, Add comment, New scene, Find in Project, Switch editor
view, Focus mode), then **All commands**. Commands that can't run there are
dimmed and come last, also while typing. The workspace handles some commands
only to say that nothing is selected, so availability needs a check of its
own for those.

## No dead ends

**Today.** In a scene's form, **Add…** under Threads is greyed out when the
novel has no threads, with no reason given. POV in a novel with no entries
offers only "None".

**Plan.** A picker for something the writer can create ends with a row that
creates it: typing "Smugglers" offers **New thread “Smugglers”**, which makes
it and picks it, without leaving the scene. It applies to POV, threads,
participants, locations, events, Link to…, Move to group… and Move to
folder…. A control that is still disabled says why in its tooltip.

## Add to Codex

**Today.** New entity… starts from an empty name and leaves the scene for
the new sheet.

**Plan.**

- The editor's context menu, on a selection or a word that isn't linked, has
  **Add “Lira Hale” to Codex…**. It asks for the type, the last one used
  first, makes the entry and stays in the scene, where the name is
  underlined at once.
- **Another name for…** beside it adds the text to an entry's aliases.
- A possessive ending and punctuation are left out of the name ("Lira’s" is
  "Lira").
- `Ctrl+Alt+E` with a selection does the same.

## A sample novel

**Today.** A new writer starts with an empty novel and can't see what the
Codex, the timeline or findings look like in use. The sample the development
tools use (`crates/xtask/sample/`) isn't in the app.

**Plan.** **Open the sample novel**, on the welcome screen and in the Help
menu, opens a copy the writer can change freely, and that can be put back as
it was. It is built into the app, and its sessions and deadline are moved to
the present day, as `cargo xtask shot` does.

**To settle.** Where the copy goes (proposed: the app's own data folder, so
it doesn't ask); whether it is the tools' sample. That one has problems on
purpose (an orphaned comment, stale records), so proposed: the same novel,
with those only in the tools' copy.
