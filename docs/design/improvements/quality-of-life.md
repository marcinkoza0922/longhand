# Quality of life (milestone 23, planned)

Small things that save a trip somewhere else.

## Quick note

**Today.** New note… asks for a name and then replaces the open scene. It
has no key.

**Plan.** A key opens a small box over whatever is open, focus mode
included. What is typed is added to the note **Inbox**, with the date and the
scene it was written in; `Ctrl+Enter` saves and Escape closes, keeping the
draft for next time. With text selected, **Send selection to notes** does the
same with a passage that is being cut.

**To settle.** The key; one Inbox or a note each (proposed: one, which the
writer can split up later).

## Undo in the binder

**Today.** Deleting asks first, commits a snapshot, and can be undone only by
finding the file in History. A move is undone by moving back.

**Plan.**

- After a delete, a move or a change of group, the status bar says what
  happened, with **Undo**: "Deleted “The Lantern”. Undo".
- `Ctrl+Z` with the keyboard in the binder does the same, several steps back,
  until the project is closed.
- A delete is undone from its snapshot, and the item returns to its place.
  If what it would put back has changed since, it changes nothing and says
  so, as [undoing an agent's task](../version-control/milestone-9.md#undo-this-agent-task)
  does. Undoing is a commit of its own.

**To settle.** Whether deleting a single scene still asks first (proposed: no,
once it can be undone; folders, parts and types still do).

## Today's words

**Today.** The status bar counts the session and Progress counts the day, so
one can say "Session: 0 / 500" while the other says 318 of 600 today.

**Plan.** With a daily goal, the status bar shows **Today: 318 / 600**, and
the session's count is in its tooltip. With only a session goal it stays as
it is. Reaching the goal turns the count the success color, as now, and says
"Daily goal met" once in the status bar; nothing pops up. Days are counted
as in [Progress](../editor/writing-aids.md), by when a session started.

**To settle.** What to show when the writer sets a goal for this session by
hand (proposed: the session's, until it ends).

## A picker for the cover

**Today.** For an EPUB, the Export dialog says "Set cover under [export] in
longhand.toml". Novel settings already has a Cover field.

**Plan.** The dialog shows the cover as a thumbnail with **Choose…** and
**Remove**, and Novel settings uses the same control. A picture from outside
the project is copied into `research/`, since the cover has to be a file in
the project. The key is written alone, keeping the file's comments. The
dialog's note on the contact details links to Settings instead of naming
`config.toml`.

## A picker for icons

**Today.** A Codex type's icon is typed as the name of a Lucide icon, looked
up on a website.

**Plan.** The field becomes a button showing the icon. It opens a grid with a
search field over the names, and a first row of icons that suit a novel
(people, places, ships, swords, books). Every Lucide icon is already in the
app. The type's file doesn't change, and a name that is no icon is kept and
shown as the general one, as now.
