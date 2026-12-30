# Finding commands and keeping your place

These observations come from the [first-use walkthroughs](README.md).
The names in backticks identify tasks in the [session records](attempts.jsonl).
The suggested changes are proposals for another pass.

## The first Enter on Welcome

**Start writing…** is the one solid blue button on a fresh launch. All three
keyboard testers expected Enter to run it. Before and after screenshots
were byte-identical in all three `start` sessions. Each tester recovered by
using the command palette shortcut printed in the Help column. Searching
“start” offers the intended action.

In a separate Standard check, the first Tab focused File. It took five
Tabs to focus **Start writing…**. Give it initial focus on an empty
welcome screen. Keep the title and folder confirmation, and check that
Enter on first launch opens that confirmation without writing anything.

**Open the sample novel** is easy to use. Check the first frame after
opening it, though. In `mouse-explore`, the first paragraph was visible,
but only the very bottom of the scene title showed beneath the editorial
toolbar. Scrolling up revealed Port Calder and Arrival. Keep the heading
in view when opening a long scene at its first character. Preserve
intentional scroll positions on later visits.

## A second scene can land outside the chapter

In `mouse-second`, the writer selected the permanent **+** beside Filter,
chose **New document…** and accepted the defaults. They got the requested
second scene but were surprised to find it outside Chapter 1. The dialog
says **New document in Manuscript**. “Manuscript” also names the entire
tab, so this distinction was easy to miss.

The saved `manuscript/structure.toml` confirms the difference. The new
document had no parent or collation hint. The keyboard testers used
“new scene” and got a document inside Chapter 1 with the scene hint.
All four kept the original scene first. The [binder design](../../design/ui/binder.md)
intentionally puts the permanent button's additions at the top level.
A chapter's own **+** appears on hover.

Try naming the destination as **Top level, outside Chapter 1** in this
case, and offer the current chapter as a choice. Retest with two chapters
and have the writer predict the destination before choosing Create.

My Notes: *I'm not quite sure why you'd expect that particular button to add it to the chapter, but I guess it kind of lives outside of the binder hierarchy entirely.*
*Maybe the "+" button adjacent to the filter should also present a tree menu to indicate where in the binder you want to put the file, defaulting to your cwd.*

## Search words that lost the intended action

- **“new character”** gave Standard and Helix no results in `character`. Removing
  “new” exposed **New entry…** with the keyword “character”. The mouse
  tester found **New character…** in the Characters context menu.
  Helix recovered by trying “new entry”. The
  command already has the keyword “character”. In
  `crates/longhand/src/picker/find.rs` the label and individual keywords
  are ranked separately. Test full phrases from the local menus, especially
  where the global command uses a different noun.
- **“summary”** found nothing in all three keyboard attempts at `plan`.
  **“synopsis”** offered the corkboard, outline and a disabled edit
  command. The testers opened the corkboard and searched again to edit
  the synopsis. The final files contained the summary. The mouse route
  exposed the Synopsis field in two clicks. Offer a scene-specific
  action for both terms that reveals
  and focuses the same field.
- **“next scene”** surfaced a review command before the ordinary
  document navigation action in `vim-next`. The tester inspected the
  list and chose the second result. Check search ordering in a scene and
  during a review pass separately.
- **“preview”** failed to surface the desired reading view for Standard
  and Vim. Both tried “read” and chose the second result. **“pdf”**
  put Export fourth, behind **Toggle projected finish date**, **Open
  the keyboard reference** and **Add files…**. Favor an explicit format
  name over incidental letter matches.

## The picker reserves space for a hint that never appears

In `vim-alongside`, the tester found Mara through the [entry picker](picker.png) but
saw no way to open her beside Arrival. One Escape cleared the query.
The next attempted split sequence left a “v” in the picker. The tester
recovered through **Split pane…**, searched for Mara again and restored
Arrival afterwards.

Helix tried Ctrl+V in the scene picker in `compare`. After Escape,
the next shortcut went into the search box. Finding **Split pane…**
and searching again worked. That knowledge carried over to `alongside`.

I repeated the short route in Standard, Vim and Helix. Use the input
lines below with the `alongside` goal. For Standard replace the first
line with `key ctrl-shift-e` and the last key sequence with `key ctrl-w`.

~~~text
key space e
text Mara
key ctrl-enter
key ctrl-w q
done
~~~

All three showed a blank footer after “Mara”. All three opened the two
documents together on Ctrl+Enter and returned to the original writing
position afterwards.

In `crates/longhand/src/picker/render.rs`, the footer is present even if
the shortcut lookup returns no binding. The binding is scoped to
`Picker > Input`. The test `a_picker_opens_to_the_side` in
`workspace/tests/panes.rs` checks the footer's bounds and that the key
works. Extend it to check the **visible text** against the active binding
in the focused picker, including a remapped key. Make the effect of the
first Escape apparent when it leaves the picker open.

## A plausible answer to the wrong question

In `standard-last`, “last scene” put **Open Issues** first. Searching
“last” offered **Collate**. The writer then tried Escape, Ctrl+P and the
visible last title “The Letter”. The palette still owned the input and
showed no result. In a control run, a second Escape before Ctrl+P opened
the correct picker and The Letter opened. The pointer route took one
click in the expanded binder.

In both `vim-back` and `helix-back`, Ctrl+O didn't take the tester
from The Crossing back to Arrival. Both recovered with Alt+Left.
Make the binding for navigating between documents visible beside
the Back action, especially when the editor has its own jump history.

In `vim-note` and `vim-research`, the writer searched for actions related
to notes and research and eventually used **Split pane…** as a general
file finder. Helix did the same after searching “note”. This worked
for both The ferryman and Register.pdf. Standard's [attempt to find
the note](editing.md) split the manuscript. Check
what the first few results offer for “go to note”, “notes” and “research”
when a scene is active. Include the relevant target type in the result,
and make it possible to open it in the current pane.

## Planning a chapter by mistake

Starting in Arrival, opening the corkboard or outline scoped the view to
**Port Calder**, with just two documents. Mouse and Standard stopped there
on `cards`. Standard also stopped there on `table`. Each reported success.
By comparison, opening Continuous draft showed the whole manuscript.

Mouse found the **Project** breadcrumb for the outline and expanded all
the folders. Vim used Backspace twice and Alt+Z. Both still had
**Synopses** selected. The actual **Table** layout is a choice under
that label. The first version of our check accepted a manuscript outline.
Replaying both routes with the layout and row checks caught the mistake.
This Vim control reached the table with all eight scenes represented.

~~~text
key space v o
key backspace backspace alt-z
key c escape
done
~~~

Helix also stopped at Synopses with all folders expanded. A fresh
Standard tester **did** reach Table. Searching “table” put **Start
writing…** first, but they chose the second result. “outline” and “root”
didn't help change scope. “parent” exposed **Return to parent folder**.
They expanded all folders and used the Columns command, which switched
the layout to Table. The [recheck](rechecks.jsonl) took 13 actions.

Make the destination explicit before opening a view. For example,
distinguish **Show Port Calder as cards** from **Show whole book as
cards**. In the view, show a count such as “2 of 8 scenes” and a direct
way to switch to the whole book. Make **Table** a visible choice in
Outline and a searchable command. Retest from a nested chapter with
an unrelated filter active, and ask the tester to find scenes from
both parts of the book.

## No way out in sight

The mouse tester entered **Focus Mode** from View. Moving to the top
edge and waiting, opening the context menu and clicking the margins
all left the writer in focus mode. Frame 0002 of `mouse-quiet` shows
the page with the menus and toolbars gone. The unobtrusive word count
opens Progress. Escape is available to keyboard users.

A second, fresh mouse tester entered through **Commands** and also
couldn't get out. They tried the top edge, the context menu and the
word count. By comparison, the **Close** button in Reading Mode was
easy to find on the first attempt.

Provide **Leave focus mode** in the page context menu and reveal a
clickable exit near the top edge as the pointer approaches. Check the
exit with the word count turned off and with two panes open beforehand.
Verify that the panels and original writing position return.

## “Open issues” can show zero results in a book with 17

In `helix-feedback`, searching “issues” put **List spelling and grammar
issues** first. That checked just Arrival. After backing out and
choosing **Open issues** explicitly, the tester again saw zero items
with the same filters. **Clear filters** was visible. The tester didn't
find a keyboard route to it. The other three testers went directly to
the project list. The binder badge showed 13, the count of open
feedback. The page included two stale records, a spelling result and
a grammar result as well, for a total of 17.

Rank the general command first for “issues”. Offer a keyboard action
to clear filters in the empty state and distinguish the badge count
from the total. Check the project scope, category, search and status
in addition to the view name.
