# Structure and the binder

The manuscript is scenes in chapters, and chapters, if you like, in parts. You build and rearrange it in the binder, the panel on the left, and see the details of whatever is open in the inspector, the panel on the right. To see the whole novel at once, as cards, a list of synopses or a table, open the [corkboard or the outline](planning.md).

## Chapters and scenes
<!-- keywords: outline, reorder, sections, delete, restore, undo -->

| To | Use |
|---|---|
| Add a scene | {workspace::NewScene}: after the selected scene, at the end of the selected chapter (or of the selected part's last one), or at the end of the manuscript |
| Add a chapter | {workspace::NewSection}: after the selected chapter (or the selected scene's), with a first scene in it |
| Add a part | **New section…** ({workspace::NewSectionOfLevel}) and choose the level, or **New part** in the binder's right-click menu. It starts empty |
| Rename the selected scene, chapter or part | **Rename…** ({workspace::RenameItem}) |
| Change its ID | **Change ID…** ({workspace::ChangeItemId}) |
| Move it earlier or later | **Move item up** ({workspace::MoveItemUp}) and **Move item down** ({workspace::MoveItemDown}) |
| Move a scene to another chapter, or a chapter to another part | Choose **Move to…** ({workspace::MoveTo}) and select a destination. The item goes at the end. |
| Make two scenes of one, or one of two | **Split scene here** ({workspace::SplitScene}) and **Merge with next scene…** ({workspace::MergeWithNextScene}); see [Splitting and merging scenes](planning.md#splitting-and-merging-scenes) |
| Delete the selected scene, chapter or part | **Delete…** ({workspace::DeleteItem}) |

Or use the pointer: the [**+** on a row](#adding-from-the-binder) adds to it, and scenes, chapters and parts can be [dragged](#dragging).

If a move would change what a POV character or the reader knows, [check the preview](planning.md#checking-a-move) before deciding.

In the tree these commands act on the highlighted row. A group such as **Project** or **Editorial** and an empty result list have no scene to move, rename or delete. Right-click commands apply to the row you clicked. In the corkboard and outline, commands follow the selected card or row.

Adding a scene or section from the binder's **+**, right-click menu, or planning views prompts for its title and follows any detected numbering pattern in existing titles (such as *Act 1*, *Act 2* → *Act 3* or *Act I*, *Act II* → *Act III*). Choosing **New scene** in a chapter’s **Continuous draft** skips the prompt and inherits the chapter's title. For a scene, you can leave the title blank: after a save, the binder shows the opening words in place of “Untitled scene”. You can [filter](#filtering) by those words or use them in **Go to scene…**. Giving the scene a title replaces that label. Clear the title to show the opening words again.

**Moving.** A scene moved up from the top of its chapter goes to the end of the previous chapter, and moved down from the bottom, to the start of the next. A chapter moves the same way among parts, stopping between two parts on its way if chapters may stand on their own. A part takes everything in it along. Moving and deleting only work from the binder's tree (with the keyboard in it) or from the [corkboard and the outline](planning.md), so they can't happen by accident while you write.

**IDs.** Every scene, chapter and part has an ID, such as `dockside`, made from its first title. The ID is the scene's file name and is how everything else refers to it, so renaming a scene keeps its ID. **Change ID…** renames the file and updates every reference to the scene in the project. IDs are lowercase letters, digits and hyphens.

**Deleting.** Completely blank entries (an empty, untitled or default-named scene with no prose or metadata, or an empty default-named section) delete immediately without a confirmation dialog—and can still be restored with **Undo** in the status bar. For anything with prose, metadata, custom title or children, Longhand asks you to confirm first. Press `Escape` to cancel. If edits can't be saved, Longhand asks about them first. Before removing anything, Longhand saves a snapshot in [History](files.md#history). Deleting a chapter moves its scenes to **Unplaced scenes**. Deleting a part keeps its chapters in their place in the order.

**Undoing a binder change.** After a deletion, a move or a change of group, click **Undo** in the status bar. A deleted scene returns to its place with its annotations. In the binder tree, corkboard or outline, press {workspace::UndoBinder} repeatedly to go further back. **Edit → Undo Binder Change** works from the page too. Each undo makes its own [commit](files.md#version-control). If a file it would restore has changed or its name is taken, Longhand leaves the change in place and tells you why. Closing the project clears the undo steps. The snapshot stays in History.

**Unplaced scenes** belong to no chapter. Deleting a chapter or adding a scene file outside Longhand can leave scenes in this binder group. Use **Move to…** or **Move item up** to put a scene back in the manuscript.

The order of parts, chapters and scenes is kept in one file, `manuscript/structure.toml`, never in file names, so reordering changes only that file. See [Files and version control](files.md#the-manuscripts-structure).

## Planning fields
<!-- keywords: custom, metadata, planning, choices, location, tension, dramatic question -->

Open **Project settings › Schemas** or run **Manage schemas…**.
The live **Schema tree** on the left shows **Project** (your levels nested like
directories, where base levels with no sublevels are text files) and **Codex** (every [entry type](codex.md#the-type-editor),
with its subtypes). Select any item to edit its settings and fields in the
right-hand pane, and choose **Add field** or **Edit** to edit a field in a modal
dialog. Drag levels or Codex types in the tree to rearrange or reparent them,
and drag fields up or down in the right-hand list to reorder them.
Right-click a chapter and choose **Edit chapter schema…** to go straight
to the fields shared by all chapters.

To set a scene’s location, choose **Scene › Add field**, name it *Location*, choose **Codex
reference**, and limit it to the Location type. Try an entry ID in
**Test value**. **Save field** adds the control to the scene inspector.
Open a chapter in the binder to see fields defined on the chapter level.
Each part, chapter or manuscript has its own answers.

You can also use short or long text, numbers with optional limits,
Yes or No, choices, dates, comma-separated lists and references to scenes
or sections. For choices and references, **Multiple** lets you pick
several items. Pick an item again to remove it. **Clear** leaves a
field unanswered. Zero, No and an empty list count as answers.

**Up**, **Down**, or dragging a field row sets the order in the inspector. Renaming a field
keeps its key. When you **Delete…** a field, Longhand shows the affected
answers and saves a checkpoint in History. If another field can accept
some of those answers, you can copy them there. Existing answers stay
intact. After deleting a field, you can show the old answers by
adding it again with the same key and kind on the same level. If an
answer no longer fits or its target is missing, the inspector shows the
problem so you can correct it. Planning fields never appear in exports
or add to your word count.

On a split the first scene keeps the answers. On a merge the second
fills any gaps. If two answers differ, choose which one to keep, or
press `Escape` to cancel. [History](files.md#history) keeps the originals.

The first save of a field requires **format 8**. Older versions of
Longhand cannot open the upgraded project.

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
<!-- keywords: parts, acts, books, volumes, prologue, sequence, hierarchy, manuscript structure, schema -->

What the project is divided into is up to you. Choose a starting structure preset when creating a [new project](getting-started.md#creating-or-opening-a-project) (**Act › Chapter › Scene** by default, with optional front- and back-matter leaf sections), or shape the levels at any time under **Project** on the **Schemas** page of [Project settings](settings.md#project-settings):

- **Base levels are text files**: any level with no sublevels is a text file (shown with a file icon). Parent levels that have sublevels are folders; clicking a parent section in the binder opens all of its descendant text files on one editable page.
- **Add levels like directories**: click **+** on **Project** (or **New level…**) to add a top-level item, or click **+** on any level to add a sublevel underneath it with any name you like. Giving a base text-file level a child automatically converts its existing text files into folders holding child text files with their prose intact.
- **Rearrange by dragging**: drag a level in the schema tree onto **Project** or onto, above or below another level to reparent or reorder it.
- **Rename** a level by editing its **Name** field. Its ID derives automatically from its name, updating its sections, custom fields, section references and saved views. The app uses the new name everywhere: rename Chapter to "Sequence" and the binder's menu says **New sequence**.
- **Delete**: delete any level once it has no sublevels and no sections (and is not the only remaining level).
- **Include in manuscript**: shown only on sublevels of a **Manuscript** level (never alongside **Manuscript**). On by default, the level's titles are printed in [exports](export.md#parts-in-the-book). Turn it off for a level whose titles shouldn't print as headings, such as scenes or planning acts.
- **Manuscript**: shown only on levels outside a manuscript (never alongside **Include in manuscript**). Marks each section at this level as its own manuscript with a distinct color and book icon in the tree and binder. Manuscripts cannot be nested: this toggle is disabled if any sublevel is already marked **Manuscript**, though you can organize multiple manuscript levels under different non-manuscript parent levels.

Where this manual says "chapter", it means the project's chapter level, whatever you call it.

A change that moves or wraps sections asks first, and says what:

| Change | What happens |
|---|---|
| Rename a level, or add a top-level item | Nothing moves; renaming updates the level's ID and references |
| Add a sublevel under a base text-file level | Existing text files become folders, each holding a child text file with its prose intact |
| Move a level to another parent | Sections stay in reading order and reattach to valid ancestors |
| Turn on **Manuscript** | Sections below it that sit outside one are wrapped in a new manuscript section |

Scenes are never lost, and their order never changes. Such a change is one entry in the project's history, after a snapshot of the novel as it was.

**Misplaced sections.** If `structure.toml` is changed outside Longhand so that something is where the levels don't allow it, such as a part inside a chapter, it stays where the file has it and the binder marks it "● misplaced". Point at the mark to see what is wrong, then move it or change the levels.

## Writing a series
<!-- keywords: multiple manuscripts, series, volumes, shared codex, sequel, book -->

Choose the **Series** preset when creating a new project, or open **Project settings › Schemas**, select any level that is not inside a manuscript, and check **Manuscript**. You can also nest manuscript levels under non-manuscript organizing levels (for example, *Trilogy › Book* alongside *Anthology › Story*). Longhand saves a checkpoint before wrapping existing chapters. Older versions cannot open a series.

Manuscript levels and their sections appear in a distinct color with a book icon in both the schema tree and the binder. Use **+** on **Project** (or on a parent organizing level) to add a manuscript. Give it a title with **Rename…**, then add chapters and scenes from its row. Each manuscript has its own Chapter 1. Select a manuscript or a scene in it before creating or importing material. If there’s no clear destination Longhand asks you to choose one. Unplaced scenes stay outside all books.

The Codex, Notes, threads, findings and history are shared. Reader knowledge carries over in binder order. Character knowledge follows story time. Check the preview before moving a chapter or scene between books. **Undo Binder Change** restores the previous order.

To return to one manuscript, clear **Manuscript** on that level to keep the titles as ordinary section titles and remove per-manuscript overrides. The combined work uses the project title, byline, cover and goals. You can recover the earlier version from History.

## The binder
<!-- keywords: sidebar, outline, navigator, tree, project panel -->

The binder lists, from the top:

- **Project** contains the parts, chapters and scenes, in reading order, each with its word count;
- **Unplaced scenes**, if there are any;
- **Codex**: the types (Characters, Events, Locations, …), each with its [subtypes](codex.md#subtypes) and entries, followed under a **World** divider by **Timeline**, **Knowledge Matrix**, and calendars. **Timeline** and **Knowledge Matrix** are always shown even when empty; see [The Codex](codex.md);
- **Editorial**: your style sheet, instructions, checks, rules and **Findings**;
- **Notes**, under a line: your own notes and folders, which the story doesn't depend on; see [Notes](notes.md).

The Project and Codex headings and their icons have a [color each](appearance.md#thread-colors-and-other-signals). Parts, chapters, types and groups use the ordinary text color, with heavier type for higher levels.

What an agent wrote from scenes that have changed since is marked "● stale", and a collapsed group says how many it holds. The **Findings** group says how many are open.

Clicking any item in the binder — a scene, Codex entry, event, fact, calendar, note, research file or editorial page — opens it in the active pane (the pane you were focused on last). Selecting a scene, a Codex entry or a note with the arrow keys also previews it in the editor while the keyboard stays in the binder, so you can look through scenes quickly. {workspace::OpenItem} opens the selected item and moves the keyboard into it; on a type it opens its schema in Project settings. Clicking the name of a chapter or a part opens it in [Continuous draft](planning.md#continuous-draft). **Manuscript** opens the [manuscript view](planning.md#manuscript-views) you used last. Clicking **Timeline** opens the timeline, **Knowledge Matrix** opens the knowledge matrix, and **Findings** (under **Editorial**) opens the findings view. A click on the chevron beside any group shows what is in it instead. Every other group expands wherever you click it.

### Adding from the binder
<!-- keywords: plus button, new, create, insert -->

Point at a row that can hold something to see its **+**. A selected row that can hold something always shows it. Click **+** to add to that row, even if a different one is selected. A chapter gets a scene, a part gets a chapter, a character group gets a character, and **Events** gets a new event. On Project, Notes and note folders you can choose what to add from a short menu.

On **Codex**, **+** opens [New entry…](codex.md#entries) directly. Pick a type, make one or choose **Calendar**.

### Dragging
<!-- keywords: drag and drop, move, reorder, rearrange, mouse -->

Drag a row to move it. A line shows where it will go, or the row it will go into lights up; where nothing shows, letting go does nothing.

| Drag | To |
|---|---|
| A scene, also an unplaced one | Between two scenes, or onto a chapter to put it at the end |
| A chapter or a part | Between others, or onto a part to put a chapter at its end, wherever [the levels](#levels) allow it. Everything in it comes along |
| A Codex entry | Onto any type or [subtype](codex.md#subtypes) to change its type |
| A note or a folder | Onto a folder, or onto **Notes** for the top |

Rest on a collapsed row to open it, or near the top or bottom of the binder to scroll. `Escape` cancels. While the binder is filtered you can only drop things *onto* a row, because the rows between may be hidden.

### The right-click menu

Right-click a row for its commands. The menu leaves your current page in place. **Open in right pane** or **Open in left pane** opens the item [in the other pane](getting-started.md#two-documents-side-by-side). Each folder offers only the **New** commands for its direct child levels or entry type, along with **Rename…**, **Move to…**, **Edit … schema…** and **Delete…**.

- **Manuscript** offers its top-level **New** items, **Edit structure…**, and links to **Corkboard**, **Outline**, **Threads** and **Continuous draft**.
- A text file offers **Rename…**, **Move to…**, **Merge with next …**, **Edit … schema…** and **Delete…**.
- **Codex** offers **New entry…**, **Manage schemas…** and **Show empty types**. A Codex type or subtype offers **New \<type\>…**, **Edit … schema…** and **Delete…** (and **Events** also offers **Open timeline**). An entry offers **Rename…**, **Change type…**, **Edit … schema…**, **Move to Notes…** and **Delete…**. **Timeline** and **Knowledge Matrix** offer quick shortcuts to open their view or create an event or fact.
- **Editorial** includes **Findings** (showing the open findings count).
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

In the Helix and Vim keymaps the leader keys for [pickers](keyboard.md#pickers), Project review and the story views work in the binder too.

### Filtering
<!-- keywords: search, find scene, narrow down -->

Type in the field at the top of the binder (or press {workspace::FilterBinder} in the tree) to find matching items without leaving the page. You can search for a scene, an entry or an alias, and for views such as **Corkboard** (also “cards”), **Outline** or **Continuous draft** (also “read”). A few letters are enough. Matching rows appear under their expanded parents.

Press `Enter` to reach the results and again to open one, or press `Ctrl+Enter` to open the highlighted result beside the page. With no matches, keep typing or choose **Clear filter**. `Escape` clears the filter. When a filter hides an item restored by Undo, **Reveal** clears the filter and selects that item.

## The inspector
<!-- keywords: properties, metadata, details panel, right panel, scene review, scene details, more fields, word goal, hidden inspector -->

The inspector shows the details of what is open. It starts closed in the corkboard and outline. Those two views remember your choice together, separately from the editor. With a story view, the corkboard or the outline open, it shows what is selected there. Its sections can be collapsed by clicking their headers, and your choices are remembered.

**For a scene**, three tabs keep the panel tidy ({inspector::PreviousTab} and {inspector::NextTab} switch between them, and Longhand remembers your active tab):

- **Details** shows the scene's **Status**, **POV** (choose from the Codex, [make a character](keyboard.md#making-what-isnt-listed), or open the one it has) and **Synopsis** (plus **Title** when inspecting a scene from Corkboard, Outline or Timeline; in the scene editor the title is editable directly on the page), followed by a compact **More** row holding **Goal**, **Time** and **Threads**, and any custom [planning fields](#planning-fields) under **Fields**. When **More** is collapsed, any filled-in goal, time or thread count is summarized on the row. Press `Enter`, choose **Save** or leave Goal or Time to apply a valid value. `Escape` cancels the edit. If the value is invalid when you leave, Longhand keeps the previous one.
  - The **Goal** is how many words the scene should have, or empty for none; the words it has are shown against it.
  - **Time** is written as text, such as `14 March 1182` or `after the-wedding + 2d`, or [chosen in a panel](story.md#choosing-a-date) with the button beside it. The date it means is shown under the field; see [Times](story.md#times).
  - **Threads** are chips: click one to open the thread, × to take the scene out of it, **Add…** to pick another or make one.
  - **More** stays open until you choose **Less**.
- **Story** groups story context for the scene, with a dot on the tab when a conflict, timed-name warning, ambiguous name or stale item needs attention:
  - [**Continuity**](story.md#continuity-in-a-scene) compares what the POV character and reader know, filtering to facts relevant to this scene first, with links to where they learned it.
  - **Mentioned in this scene**: the Codex entries the prose names, grouped by top-level type, with how often. Long lists show the top entries first with **Show all**. Click one to open it.
  - **Ambiguous names**: names that more than one entry uses, which aren't linked automatically. See [The Codex](codex.md).
  - **Events shown** and **Based on this scene** list the events the scene depicts and what uses it as a source. **Based on this scene** stays collapsed until you open it or an item becomes stale.
- **Scene review** shows feedback on this scene. The tab counts open comments and suggestions, orphaned annotations and findings. For feedback across scenes, open [Project review](agents.md#project-review).
  - **Orphaned** and **Findings** appear first when present, so problems stay at the top. Click a finding passage to go to its text; one whose text is gone has **Place at selection**.
  - **Comments & suggestions**, **Revision marks** and **Closed** list the scene's annotations (**Revision marks** and **Closed** start collapsed). See [comments and suggestions](annotations.md#comments-and-suggestions).

**For a section (act, part or chapter):** its level, rolled-up word count, editable **Synopsis**, threads, and any custom [planning fields](#planning-fields) under **Fields**.

**For a Codex entry:** whether it is stale, the scenes that mention it, in reading order (**Mentioned in**), and what refers to it (**Referenced by**). Long lists show a filter box and **Show all** toggles so major characters stay easy to scan.

**For an event, fact or thread:** whether it is stale, its **Details** (an event's time, participants, place and threads; a fact's truth and who knows it; a thread's members) and what refers to it (with a filter box and **Show all** when long).

**Where there is nothing to inspect** (a note, a type, a calendar, Settings, the manual, the progress view), the inspector folds away to a strip at the edge, and comes back with the next scene or entry. Open it there anyway ({workspace::ToggleInspector}, or a click on the strip) and it stays until you leave that page. If you hide it yourself on a scene, it stays hidden everywhere.

Every control and every row that leads somewhere can be reached with `Tab` and `Shift+Tab`; `Enter` or `Space` activates it. `Escape` returns to the editor.
