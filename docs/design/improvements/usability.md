# Usability (milestone 21, done)

The largest of the six: the editor area stopped being one document at a
time, and the manuscript got views of its own. What was decided is in the
part of the design each belongs to; this is why, and what was settled on the
way.

## Side-by-side panes

**Before.** The layout promised tabs and splits, but the workspace had one
open document, one pending save and one save state. Looking up a character
meant leaving the scene.

**Now.** [Two panes at most](../ui/side-by-side.md), each with its own
document, and the one with the keyboard leads.

**Settled.**

- No tabs: Go to recent… and Back do their work.
- A document is in one pane at a time. Opening it again goes to the pane it
  is in.

## Back and Forward

**Before.** Following a name, a search result or a finding had no way back
but Go to recent…. Only the manual had Back and Forward.

**Now.** [Each pane remembers the places the writer was
in](../ui/back-and-forward.md), and looking through the binder with the
arrows doesn't count.

## The corkboard and the outline

**Before.** Designed and not built. Planning was done in the binder, which
shows titles and word counts only.

**Now.** [The Manuscript document](../ui/views/manuscript.md), with a card or
a row per scene, changed in place.

**Settled.**

- Chapters and parts get no synopsis, so `structure.toml` is as it was.
- `Alt+Up` and `Alt+Down` move a card. `Alt+Left` and `Alt+Right` went to
  Back and Forward, which are wanted everywhere.
- New scene on the board or in the outline stays there.

## Splitting and merging scenes

**Before.** Splitting was cutting, making a scene and pasting. Comments and
revision marks on the moved text were orphaned.

**Now.** [Two commands](../editor/split-and-merge.md) that take everything
along, each one commit.

**Settled.**

- After a split, what refers to the scene without saying which half stays
  with the first.
- Merging is within a chapter only.
- Undo doesn't reach back past either; History does.

## Reading a chapter whole

**Before.** A chapter could only be read scene by scene, or exported.

**Now.** A click on its name in the binder opens it [as one
page](../ui/views/manuscript.md#reading), and the whole novel can be read the
same way.

**Settled.** No editing there. A double-click opens the scene at that word,
and Back returns.

## Help with dates

**Before.** Time was typed as `1182-01-14T18:00` or `after the-wedding +
2d`. Under it was "14 Thaw 1182 AC, 18:00", a form that couldn't be typed.

**Now.** [It can be](../ui/views/README.md#times-as-text), and [a
panel](../ui/views/README.md#choosing-a-date) beside the field chooses a date
from the calendar's own months, or an event or a scene by name.

**Settled.**

- What is typed is stored as it always was, so a file never depends on what
  a month is called.
- The panel asks for the year first, and for nothing else.

## Along the way

`cargo xtask shot` takes `manuscript:corkboard`, `manuscript:outline`,
`manuscript:reading` and `section:<id>` like any other document.
