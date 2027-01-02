# Structure and the binder

Organize your manuscript in the binder on the left. A **document** is a file you write in. A **folder** can hold documents and other folders. Arrange them however you like. Optional **collation hints** such as **Chapter** and **Scene** tell Longhand how to assemble the book without changing the binder. Use **Go to manuscript item…** ({picker::Scenes}) to open any folder or document.

## Folders and documents
<!-- keywords: outline, reorder, sections, delete, restore, undo -->

| To | Use |
|---|---|
| Add a document or folder | Click **+** on a folder or on **Manuscript** and choose **New document…** or **New folder…** |
| Add a scene | {workspace::NewScene} adds one after the selected document or inside the selected folder |
| Add a chapter | {workspace::NewSection}: after the selected chapter (or the selected scene's), with a first scene in it |
| Add a part | **New division…** ({workspace::NewSectionOfLevel}) and choose **Part**, or use **New part…** in the binder's right-click menu. It starts empty |
| Rename a folder or document | **Rename…** ({workspace::RenameItem}) |
| Change its ID | **Change ID…** ({workspace::ChangeItemId}) |
| Move it earlier or later | **Move item up** ({workspace::MoveItemUp}) and **Move item down** ({workspace::MoveItemDown}) |
| Move a document or folder | Choose **Move to…** ({workspace::MoveTo}) and select a destination. The item goes at the end. |
| Split or merge documents | **Split** ({workspace::SplitScene}) and **Merge with previous file…** or **Merge with next file…** ({workspace::MergeWithNextScene}); see [Splitting and merging scenes](planning.md#splitting-and-merging-scenes) |
| Delete a folder or document | **Delete…** ({workspace::DeleteItem}) |

Or use the pointer: the [**+** on a row](#adding-from-the-binder) adds to it, and documents and folders can be [dragged](#dragging).

If a move would change what a POV character or the reader knows, [check the preview](planning.md#checking-a-move) before deciding.

In the tree these commands act on the highlighted row. A group such as **Manuscript** or **Codex** and an empty result list have no scene to move, rename or delete. Right-click commands apply to the row you clicked. In the corkboard and outline, commands follow the selected card or row.

In the binder, use **+** or right-click and choose **New document…** or **New folder…**. In the planning toolbar, choose **New scene…** to add a scene. The title prompt follows any detected numbering pattern in existing titles (such as *Act 1*, *Act 2* → *Act 3* or *Act I*, *Act II* → *Act III*). In **Draft**, the **+** action starts the next document with template defaults. Use **New scene…** to choose a template. You can leave a document’s title blank: after a save, the binder shows the opening words in place of “Untitled scene”. You can [filter](#filtering) by those words or use them in **Go to manuscript item…**. Giving the document a title replaces that label. Clear the title to show the opening words again.

**Moving.** In Corkboard and Outline, the move keys stop at the first and last sibling. In the binder, a scene moved up from the top of its chapter goes to the end of the previous chapter, and moved down from the bottom, to the start of the next. A chapter moves the same way among parts, stopping between two parts on its way if chapters may stand on their own. A part takes everything in it along. Moving and deleting only work from the binder's tree (with the keyboard in it) or from the [corkboard and the outline](planning.md), so they can't happen by accident while you write.

**IDs.** Every scene, chapter and part has an ID, such as `dockside`, made from its first title. The ID is the scene's file name and is how everything else refers to it, so renaming a scene keeps its ID. **Change ID…** renames the file and updates every reference to the scene in the project. IDs are lowercase letters, digits and hyphens.

**Deleting.** Completely blank entries (an empty, untitled or default-named scene with no prose or metadata, or an empty default-named section) delete immediately without a confirmation dialog—and can still be restored with **Undo** in the status bar. For anything with prose, metadata, custom title or children, Longhand asks you to confirm first. Press `Escape` to cancel. If edits can't be saved, Longhand asks about them first. Before removing anything, Longhand saves a snapshot in [History](files.md#history). Deleting a chapter moves its scenes to **Unplaced scenes**. Deleting a part keeps its chapters in their place in the order.

**Undoing a binder change.** After a deletion, a move or a change of group, click **Undo** in the status bar. A deleted scene returns to its place with its annotations. In the binder tree, corkboard or outline, press {workspace::UndoBinder} repeatedly to go further back. Each undo makes its own [commit](files.md#version-control). If a file it would restore has changed or its name is taken, Longhand leaves the change in place and tells you why. Closing the project clears the undo steps. The snapshot stays in History.

**Unplaced scenes** belong to no chapter. Deleting a chapter or adding a scene file outside Longhand can leave scenes in this binder group. Use **Move to…** or **Move item up** to put a scene back in the manuscript.

The order of parts, chapters and scenes is kept in one file, `manuscript/structure.toml`, never in file names, so reordering changes only that file. See [Files and version control](files.md#the-manuscripts-structure).

## Scene and folder metadata
<!-- keywords: metadata, planning, location, author, byline -->

Scenes have two built-in optional fields in **Details** in the inspector:

- **Location** links the scene to a Codex **Location** entry (or subtype). It
  appears in the location's references and feeds travel continuity audits.
- **Author** overrides the author for that scene. When left blank, it inherits
  from the enclosing folder, then the manuscript's **Byline**, and finally the
  project's **Author**.

Folders also have an optional **Author** override in the inspector, stored in
`manuscript/structure.toml`, which cascades to everything inside them. Both
**Location** and **Author** can be shown as optional columns in the
[Outline](planning.md#the-outline). On a split, both fields are copied to the
second scene; on a merge, empty fields on the first scene adopt the second
scene's values.

## Templates
<!-- keywords: heading, numbering, roman numerals, decimal, divider, ornament, marker, separator, POV -->

To call a chapter *The letter* in the binder and print *Emma · 7* above
the prose, open **Project settings › Templates**. Choose **Edit** on the chapter
default or **Add template** to open the template dialog. Give it a name, choose **Custom** and
insert `{pov}`, type the separator, then insert `{number}`. The sample
updates as you type. Choose a [style](writing.md#draft-formatting) for
the heading if you like. **Both** puts the number above the title.
**No heading** keeps the chapter and its navigation label.

Under **Chapter numbers**, choose **Decimal** or **Roman**. This sets the
number in **Number**, **Both** and custom headings with `{number}`. For
example, choose **Custom**, enter `Chapter {number}` and select **Roman**
to print *Chapter IV* above the fourth chapter. The choice also sets the
number in new binder titles, even with **Title** or **No heading**.
Existing titles stay as you wrote them.

The number follows the chapter’s position in its manuscript, starting
at 1 in each book. `{title}` uses the binder title. `{pov}` uses the
opening scene’s character name and stays empty if no one is assigned.
In [Export](export.md#draft-formatting) the opening scene is the first
written scene that passes the status filter.

The chapter sets the usual break. To give Emma’s scenes their own
ornament, add a scene template, choose **Marker** and enter `◆ ◆ ◆`.
**Blank space** leaves a gap. **Chapter break** follows the containing
chapter, which can use the project’s **Export › Scene break**. The
incoming scene decides the break. Empty scenes add none. Breaks you
type inside the prose stay in place.

**Initial POV** fills the character once on creation. Changing a
template later leaves the POV alone, and changing the POV leaves the
template alone. **First scene** chooses the scene template to use
when you add a chapter.

- **Keep both** offers the new template alongside the existing ones.
  **Use only this** makes it the sole choice. Use **Offer** or **Offered**
  to change the list and **Set default** to put a choice first. In a
  series the selector at the bottom sets which book’s choices you edit.
  Template definitions are shared across the project.
- With several choices, adding a chapter or scene opens a picker. Type
  to narrow the list, then press Enter. Escape cancels creation. With one
  choice, you go straight to the new item. Imports use the defaults.
- Select a chapter or scene and use **Change template…**
  ({workspace::ChangeTemplate}) to see its current choice and where
  its break comes from. Choose the default to follow later changes.
  Explicit choices travel with moves. A split copies the choice, and
  merging keeps the first scene’s choice.
- **Remove…** asks for a replacement and shows affected items before
  you confirm. You can rename a template without changing its uses.

Saving templates or explicit assignments switches the project to
[format 7](files.md#the-project-folder). Older versions cannot open it.

## Levels
<!-- keywords: hints, roles, collate, exclude, set aside, parts, acts, books, volumes, prologue, interlude, denouement, epilogue, appendix, glossary, sequence, hierarchy, manuscript structure -->

The binder is an ordered tree of **folders** and **documents** to any depth,
with no schema enforcement. Drag any folder or document anywhere in the tree
(even placing an Act-hinted folder inside another Act-hinted folder).

Right-click a folder or document and choose **Item settings…**
({workspace::EditItemSettings}). Edit the title, collation hint, opening,
contents visibility and draft inclusion together. **Save** applies them
in one step. **Cancel** discards them. For a quick rename, click the selected
title again or use **Rename…** ({workspace::RenameItem}).

**Include in draft.** Clear this box to set an item aside without
deleting it. Excluded items appear muted in the binder and stay out of
chapter, book, project and Progress totals, Story continuity and the default
collation. You can still edit them and follow their Codex links. The editor
shows the scene’s own word count and the session log includes your writing.
Exclusion is inherited by a folder’s descendants and stored independently
of hints, so dragging a
chapter into an excluded `Set Aside` folder preserves its hint.

**Collation hints.** Set **Collation hint** in **Item settings** or the
inspector to give the collator a hint
(or clear it back to **Auto**). Hints never block binder edits.

Choose **Story › Manuscript › Assign Collation Hints…** to review suggestions
for the current manuscript. Change individual hints or choose **Auto** to leave an item
unlabelled. **Apply** fills in missing hints in one binder change. **Cancel**
leaves every item as it was.

The binder numbers repeated hints in order, including empty and excluded
items. A lone prologue reads **Prologue**. Add another and you’ll see
**Prologue 1** and **Prologue 2**. Moving items updates the numbers.
These labels are for planning. Collation numbers the assembled book separately.

In **Manuscript settings › Manuscript**, choose **Numbering scope**.
**Whole manuscript** continues chapter numbers across acts. **Direct parent**
starts a new count inside each folder, including organizing folders.
Each book can override the project default.

| Category | Hints | Default effect when collating |
|---|---|---|
| **Structure** | **Volume**, **Book**, **Part**, **Act** | Major division heading or divider page |
| | **Chapter** | Numbered chapter opening |
| | **Scene** | Prose unit separated by a scene break |
| | **Section** | A divide within a scene. A document continues the preceding prose without a heading or scene break. A folder groups items like **Group**. |
| | **Group** | Transparent organizing folder — no heading printed |
| **Front matter** | **Dedication**, **Foreword**, **Preface**, **Introduction**, **Prologue** | Unnumbered opening section |
| **Body** | **Interlude** | Unnumbered special section within the body |
| **Closing & back** | **Denouement**, **Epilogue**, **Afterword**, **Acknowledgments**, **Appendix**, **Glossary** | Unnumbered closing or back-matter section |

**Collating the manuscript.** Choose **File › Collate…** ({workspace::OpenCollate})
to assemble the binder into a complete draft. Collation walks non-excluded
items in binder reading order, applies your hints, and auto-detects clean
hierarchies for unhinted folders (for example `Folder › Folder › Document`
becomes `Part › Chapter › Scene`). Inside **Collate**, you can override
inclusions, designations (including **Continue** for seamless no-break joins)
and scope for that session, inspect the assembled outline, and click
**Export collated draft…** — without saving brittle per-item overrides back
to the binder. Choosing an excluded folder leaves its contents unchecked.
Check the box beside a folder or document to include it for this run,
even if you unchecked its parent. This leaves the other items in that
parent unchanged. **Reset overrides** restores the binder’s choices.

In a series, leave **Scope** at **Whole manuscript** to choose a book
under **Manuscript** in **Export**. The preview and file use that book
with your choices from **Collate**. If you choose a folder under **Scope**,
Export stays on that folder.

To draft a chapter in one document and split it later, choose **Convert to
folder** ({workspace::MakeFolder}). The folder keeps its title, hint and
exclusion state, and your original text becomes its first child document.

Longhand saves exclusions and hints in [format 11](files.md#the-project-folder).
Older versions cannot open the upgraded project.

## Writing a series
<!-- keywords: volume, books, multiple manuscripts, shared codex, anthology, sequel -->

To start a sequel, choose **New manuscript…** in the command palette,
enter its title and click **Create**.
Longhand keeps the original draft together under the project title and
opens the new manuscript beside it in the binder. Choose **New scene…** to
start writing, or use **+** on the new manuscript to add a chapter.

To group several works, choose **New folder…** from the **+** beside
**Filter**. Set **Folder** to **Top level**.
You can also drag existing manuscripts into it. To see all works together,
click the **Manuscript** tab again while it’s selected.

If your volumes already have their own folders, you can hint each with
**Item settings…** and set **Collation hint** to **Book** (or **Volume**). Choose its folder in
**File › Collate…** when assembling a draft.

Each manuscript has its own title, chapter numbering, export, cover and
goals. All share the Codex. Select a manuscript before importing into it.
Use **Convert to folder** first if the work is one document.

Once you designate any manuscripts, only items inside the selected work
appear in its export. Look for warnings on documents outside all works.
Move them into a manuscript or give them their own manuscript role.
Clear the last **Manuscript** role to export the project as one work again.

## The binder
<!-- keywords: sidebar, outline, navigator, tree, project panel -->

Switch between the three tabs at the top of the binder.

- **Manuscript** lists the draft in reading order, followed by any **Unplaced scenes**. In a series, each manuscript or folder appears by name.
- **Codex** lists the types (Characters, Events, Locations, …), their subtypes and entries, followed by **Timeline**, **Knowledge Matrix** and calendars. See [The Codex](codex.md).
- **Notes** holds your own [notes and folders](notes.md) and research.

The Manuscript and Codex headings and their icons have a [color each](appearance.md#thread-colors-and-other-signals). Parts, chapters, types and groups use the ordinary text color, with heavier type for higher levels.

What an agent wrote from scenes that have changed since is marked "● stale", and a collapsed group says how many it holds. The fixed **Issues** row counts open feedback across the project.

Clicking any item in the binder — a scene, Codex entry, event, fact, calendar, note, research file or editorial page — opens it in the active pane (the pane you were focused on last). Selecting a scene, a Codex entry or a note with the arrow keys also previews it in the editor while the keyboard stays in the binder, so you can look through scenes quickly. {workspace::OpenItem} opens the selected item and moves the keyboard into it; on a type it opens its schema in Project settings. Clicking the name of a chapter or a part opens it in [Draft](planning.md#draft). **Manuscript** opens the [manuscript view](planning.md#manuscript-views) you used last. Clicking **Timeline** opens the timeline, **Knowledge Matrix** opens the knowledge matrix, and **Issues** (under **Editorial**) opens project feedback. A click on the chevron beside any group shows what is in it instead. Every other group expands wherever you click it.

### Adding from the binder
<!-- keywords: plus button, new, create, insert -->

On the **Manuscript** tab, click **+** beside **Filter** and choose **New document…** or **New folder…**. Check **Folder** before you choose **Create**. It starts at the selected folder or the folder containing the selected document. Open the list to search the folder tree or choose **Top level** to put the new item outside all folders. The suggested collation hint follows the destination until you pick a hint yourself. Files and folders count together. For example, your first document beside Chapter folders defaults to Chapter. Group, special sections and items with no hint leave the choice to the other siblings.

Point at a row that can hold something to see its **+**. A selected row that can hold something always shows it. Click **+** to add to that row, even if a different one is selected. In a manuscript folder, choose a document, a folder or one of the roles that fits there. A character group gets a character and **Events** gets a new event.

On **Codex**, **+** opens [New entry…](codex.md#entries) directly. Pick a type, make one or choose **Calendar**.

### Dragging
<!-- keywords: drag and drop, move, reorder, rearrange, mouse -->

Drag a row to move it. A line shows where it will go, or the row it will go into lights up; where nothing shows, letting go does nothing.
The rows beside an insertion line ease apart as you drag. With reduced
motion, the rows stay in place and the line still shows.

| Drag | To |
|---|---|
| A scene, also an unplaced one | Between two scenes, or onto a chapter to put it at the end |
| A chapter or a part | Between others, or onto a part to put a chapter at its end, wherever [the levels](#levels) allow it. Everything in it comes along |
| A Codex entry | Onto any type or [subtype](codex.md#subtypes) to change its type |
| A note or a folder | Onto a folder, or onto **Notes** for the top |

Rest on a collapsed row to open it, or near the top or bottom of the binder to scroll. `Escape` cancels. While the binder is filtered you can only drop things *onto* a row, because the rows between may be hidden.

### Combining documents
<!-- keywords: combine, consolidate folder, prepend, append, group, join fragments -->

Drop a document on the middle of another document to preview both reading orders. **Prepend** puts the dragged text first. **Append** puts it last. Both keep the document you dropped onto. Drop near the top or bottom edge to reorder instead.

Choose **Create folder** to keep both documents separate, with the target first. This also works when their details differ.

Select a manuscript folder and choose **Story → Manuscript → Combine Folder into One File…** or right-click it and choose **Consolidate folder…**. Preview the documents in binder order, then choose **Consolidate** to replace the folder with one file named after it. The Story command stays greyed out until you select a manuscript folder containing only compatible documents.

Use these commands for fragments of one scene. Each of **POV**, **Location** and **Time** must agree wherever set. A blank inherits the shared value. Resolve differences and any time relative to a fragment being combined before continuing. Longhand joins synopses, combines threads and asks which status to use if they differ.

Press **Ctrl+Z** in the binder or choose **Undo** in the status bar to reverse the whole operation. If an affected file has changed since, check [History](files.md#history).

### The right-click menu

Right-click a row for its commands. The menu leaves your current page in place. **Open in right pane** or **Open in left pane** opens the item [in the other pane](getting-started.md#two-documents-side-by-side). Each folder offers only the **New** commands for the roles or entry type it can contain, along with **Rename…**, **Move to…**, **Edit … schema…** and **Delete…**.

- **Manuscript** offers **New document…**, **New folder…**, **Collate…**, and links to **Corkboard**, **Outline**, **Threads** and **Draft**.
- A folder or placed document offers **Rename…**, **Item settings…**, **Move to…** and **Delete…**. Documents also offer **Convert to folder**, **Make break visible** or **Use edition break**, **Merge with previous file…** and **Merge with next file…**.
- Right-click a scene and choose **Make break visible** to show a separator before it even with **Continue**. A heading can mark the change. The first scene in a selection skips the break. Choose **Use edition break** to restore the default.
- **Codex** offers **New entry…**, **Manage schemas…** and **Show empty types**. A Codex type or subtype offers **New \<type\>…**, **Edit … schema…** (and **Delete…** on subtypes; **Events** also offers **Open timeline**). An entry offers **Rename…**, **Change type…**, **Edit … schema…**, **Move to Notes…** and **Delete…**. **Timeline** and **Knowledge Matrix** offer quick shortcuts to open their view or create an event or fact.
- **Editorial** includes **Issues** below the scrolling tree.
- The rows of **Notes** have [their own commands](notes.md#making-and-arranging-notes).

### Moving around the binder
<!-- keywords: navigate, arrow keys, keyboard navigation -->

| To | Press |
|---|---|
| Move the selection | `Up` and `Down` (also `j` and `k` in Helix and Vim) |
| Collapse or expand a group | `Left` and `Right` (also `h` and `l`) |
| Go to the first or last row | `Home` and `End` (also `g g`, and `g e` in Helix or `G` in Vim) |
| Open the selected item | {workspace::OpenItem} |
| Open it [to the side](getting-started.md#two-documents-side-by-side) | {workspace::OpenToSide} |
| Filter | {workspace::FilterBinder} |
| Back to the editor | {workspace::FocusEditor} (also `Escape` in Helix and Vim) |

In the Helix and Vim keymaps the leader keys for [pickers](keyboard.md#pickers), Issues and the story views work in the binder too.

### Filtering
<!-- keywords: search, find scene, narrow down -->

Type in the field at the top of the binder (or press {workspace::FilterBinder} in the tree) to find matching items without leaving the page. You can search for a scene, an entry or an alias, and for views such as **Corkboard** (also “cards”), **Outline** or **Draft** (also “read”). A few letters are enough. Matching rows appear under their expanded parents.

Press `Enter` to reach the results and again to open one, or press `Ctrl+Enter` to open the highlighted result beside the page. With no matches, keep typing or choose **Clear filter**. `Escape` clears the filter. Undo briefly highlights the restored item. If a filter hides it, choose **Reveal** to clear the filter and see the highlight on the restored item.

## The inspector
<!-- keywords: properties, metadata, details panel, right panel, scene review, scene details, more fields, word goal, hidden inspector -->

The inspector shows the details of what is open. It stays open or closed as you switch between Corkboard, Outline, Threads and Draft. With a story view, the corkboard or the outline open, it shows what is selected there. Click a section header to collapse it. Longhand remembers your choices.

**For a scene**, three tabs keep the panel tidy ({inspector::PreviousTab} and {inspector::NextTab} switch between them, and Longhand remembers your active tab):

- **Details** starts with **Title** and **Collation hint**, followed by **Status**, **POV** (choose from the Codex, [make a character](keyboard.md#making-what-isnt-listed), or open the one it has), **Synopsis**, **Location**, **Author**, **Time** and **Threads**. For a placed document, **Opening**, **Show in contents** and **Include in draft** follow. Press `Enter`, choose **Save** or leave Title, Time or Author to apply a valid value. `Escape` cancels edits to Time or Author. If the value is invalid when you leave, Longhand keeps the previous one.
  - **Time** is written as text, such as `14 March 1182` or `after the-wedding + 2d`, or [chosen in a panel](story.md#choosing-a-date) with the button beside it. The date it means is shown under the field; see [Times](story.md#times).
  - **Location** links a Codex **Location** entry (or subtype), or creates one on the fly.
  - **Author** overrides the author for this scene; leave blank to inherit from the enclosing folder, manuscript byline, or project author.
  - **Threads** are chips: click one to open the thread, × to take the scene out of it, **Add…** to pick another or make one.
- **Story** groups story context for the scene, with a dot on the tab when a conflict, timed-name warning, ambiguous name or stale item needs attention:
  - [**Continuity**](story.md#continuity-in-a-scene) compares what the POV character and reader know, filtering to facts relevant to this scene first, with links to where they learned it.
  - **Mentioned in this scene**: the Codex entries the prose names, grouped by top-level type, with how often. Long lists show the top entries first with **Show all**. Click one to open it.
  - **Ambiguous names**: names that more than one entry uses, which aren't linked automatically. See [The Codex](codex.md).
  - **Events shown** and **Based on this scene** list the events the scene depicts and what uses it as a source. **Based on this scene** stays collapsed until you open it or an item becomes stale.
- **Review** shows the scene’s review status and feedback. Choose **Mark scene reviewed**, **Reopen review** or **Next scene**. Use the **Story** menu or the [editorial toolbar](annotations.md#comments-and-suggestions) to add feedback.
  - Select an item to see its discussion and actions. An issue with several passages appears once. Under **Unplaced**, select the replacement text in the editor and choose **Place at selection**.
  - **Spelling**, **Grammar** and **Resolved** start folded. Open a heading to see its items. For feedback across scenes, open [Issues](story.md#issues).

**For a folder:** edit **Title** and **Collation hint** above its level, rolled-up word count, **Synopsis**, **Author** and **Threads**. Set **Opening**, **Show in contents** and **Include in draft** below them.

**For a Codex entry:** choose **Review** for feedback on the entry or its fields. **Details** shows whether it is stale, the scenes that mention it, in reading order (**Mentioned in**), and what refers to it (**Referenced by**). Long lists show a filter box and **Show all** toggles so major characters stay easy to scan.

**For an event, fact or thread:** whether it is stale, its **Details** (an event's time, participants, place and threads; a fact's truth and who knows it; a thread's members) and what refers to it (with a filter box and **Show all** when long).

**Where there is nothing to inspect** (a note, a type, a calendar, Settings, the manual, the progress view), the inspector folds away to a strip at the edge, and comes back with the next scene or entry. Open it there anyway ({workspace::ToggleInspector}, or a click on the strip) and it stays until you leave that page. If you hide it yourself on a scene, it stays hidden everywhere.

Every control and every row that leads somewhere can be reached with `Tab` and `Shift+Tab`; `Enter` or `Space` activates it. `Escape` returns to the editor.
