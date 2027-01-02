# Planning and reading

Use **Corkboard** to arrange the story, **Outline** to read it in summary, [Threads](story.md#the-thread-graph) to follow a storyline or **Draft** to edit several scenes on one page. Changes carry across all four views.

## Manuscript views
<!-- keywords: manuscript, overview, views, whole novel, plan, bird's-eye view, levels, drill down, breadcrumbs -->

Open a folder in the binder, then switch to **Corkboard** or **Outline** to plan inside it. From a document, choose **Corkboard**, **Outline** or **Threads** in the pane header to see its parent folder. In a narrow pane, open the view menu first. Top-level documents open at the project root. Choose the button with the up arrow and the parent name, such as **↑ Project**, to go up one level. Choose a breadcrumb to jump to any folder in the path.

Choose **Manuscript Corkboard** or **Manuscript Outline** beside the folder path to see all cards or the full table and clear the shared filters. In Outline, **Table** expands the rows in the current view. Choose **View › Manuscript Corkboard** to see documents in columns by folder, or **View › Manuscript Outline** to expand all folders. Both clear the shared planning filters.

From a scene, run **Edit scene synopsis** or **Change scene status…** in the command palette to edit that field in the inspector.

Switch views above the page. In a narrow pane use **Views** or the name of the current view. Use the back arrow to return to your sentence. To keep the page in sight, choose [Split pane](getting-started.md#two-documents-side-by-side).

Click **Manuscript** in the binder to return to the last view you used. The first time it opens as the corkboard. You can also filter the binder for “cards” or a view name.

| View | Key |
|---|---|
| **Corkboard** | {workspace::OpenCorkboard} |
| **Outline** | {workspace::OpenOutline} |
| **Threads** | {workspace::OpenThreads} |
| **Draft** | {workspace::OpenReading} |

They are in the **View** menu too. If you plan before you write, Longhand can open your novels [at the corkboard or the outline](settings.md#startup).

## See the whole story
<!-- keywords: level, synopsis, titles only, planning fields, length, overview, payoff -->

Corkboard shows one card for each folder and document directly inside the current folder, in binder order. Outline starts with the same items. Click a folder’s chevron to see its children in place. Longhand remembers which folders you expanded in each scope while the project is open.

Double-click a folder card or outline row, or press `Enter` to work inside it. Press
{manuscript_view::GoToParent} or use the breadcrumbs to return. When you switch from a nested row to Corkboard, Longhand selects the folder containing it. Switch back to return to the row, or select a different card to change your place.

On the corkboard, toggle **Synopses** ({manuscript_view::ChooseContent}) to hide or show the text on cards. In Outline, open **Synopses** with the same key and choose **Titles only** to scan the sequence. At the project root, run **Show or hide unplaced documents** from the command palette to see documents outside the binder tree. Run it again to return.

## Filtering items
<!-- keywords: POV, point of view, thread, subplot, gaps, distance, status, missing synopsis, legend, colors, planning -->

On the right of the Corkboard, Outline and Threads toolbars (Scenes mode in Threads), use **Hint**, **POV**, **Thread** and **Status**. Toggle **Missing synopsis** to find items that need a summary. Press {manuscript_view::FilterScenes} to focus the first available filter, move between filters with `Tab`, and press `Enter` to open one. Type to search its values. The Hint menu stays open so you can choose several values.

To see how long a subplot disappears for, choose its name under **Thread**. Scenes count if they belong to the thread themselves or show an event in it. **Legend** ({manuscript_view::ToggleThreadLegend}) pairs the colored dots with thread names. Clicking a name filters by that thread too.

Between matches you’ll see how many scenes and words you skipped. The counts cross chapter boundaries. The words beside a chapter title still count the whole chapter. Unplaced scenes have no distance from the rest of the book. If the outline is sorted by a column, return to manuscript order to see gaps.

Open **Hint**, **POV**, **Thread** or **Status** to search within that list. Press `Escape` to go back. Choose **Any Status**, for example, to clear just the status. If there’s only one POV or thread, toggle it on or off.

**Hint** lists only the hints used in the current scope. Select several to see items matching any of them, such as **Prologue**, **Chapter** and **Epilogue**. Choose **No hint** to include items without a hint. **Any Hint** clears all hint selections. **Hint** and **POV** are greyed out when nothing in scope has that field set.

**Missing synopsis** checks each item’s own synopsis. Combine these with a thread, POV or status to narrow the results to documents. Outline shows the path to each match. Only matching items count. The number next to each choice shows how many items you’d see after clicking it. Choose Mara and then Draft to see only her scenes still in draft. Choose another POV to replace her. Click **×** beside an active filter to remove it. **Clear** ({manuscript_view::ClearFilters}) restores your previous scope and expansion. If you fill in a missing synopsis, the item stays until you leave the field.

Corkboard, Outline and **Threads** in **Scenes** mode share these filters, even side by side. In Threads, filtered scenes keep their place so you can see the distance between appearances. The binder, Draft and exports still include the full manuscript. The filters clear when you close the project or when they would hide a scene you just created or brought back with Undo.

## The corkboard
<!-- keywords: index cards, storyboard, plan, synopsis, rearrange scenes, scrivener, plotter, beat sheet, kanban, columns -->

Cards and Outline rows glow in
place when you point to them. In both views, the preview shrinks slightly under the pointer as
you drag. With reduced motion, the glow still shows and the preview
changes size immediately.

An insertion line shows where a reordered card or Outline row will land.
The items beside the line ease apart during the drag. With reduced motion,
the items stay in place and the line still shows.

Folder cards show their own synopsis, the number of items inside and the
draft word count. Click **Add a synopsis…** to write one. Turn off **Synopses** to hide them on both folders and documents. Cards in the same row grow to fit the longest text. Changing the size changes how many cards fit across the page. A scene with a blank synopsis can show its opening words in italics. Unwritten scenes have a dashed border.

Choose **Display › Show scene metadata** for clickable POV, status, [thread](story.md#events-facts-and-threads) dots, [goals](goals.md#scene-goals) and indicators for issues, notes and stale details.
Changing a scene detail briefly tints the matching field in another open
planning view or the inspector.

With **Display › Group by Structure** and **Use columns**, each folder heads a column with its documents underneath. Drag the folder card to reorder it among siblings, or double-click it or press `Enter` to open it. Documents directly in the current folder appear side by side. Only folders with children get an outer frame.

Open **Display** to the right of the filters or press {manuscript_view::ChooseCardDetails}.
Use the up and down arrows to move through the list. Choose one option for
card size (**Compact**, **Medium** or **Large**), stripe color and grouping.
Use {manuscript_view::ToggleCompactCards}, {manuscript_view::CardSizeUp}
and {manuscript_view::CardSizeDown} to resize cards, or {manuscript_view::CycleColorBy}
to cycle through stripe colors. Check **Use columns** ({manuscript_view::ToggleColumnsMode})
or show and hide opening prose, scene metadata, scene numbers and the thread
legend ({manuscript_view::ToggleThreadLegend}) independently.
Longhand remembers these choices for the project.

When you move a filtered card, it lands directly before or after the card
you drop it beside. Keyboard moves step through all siblings, including hidden ones.

- **Select** a card with a click or the arrow keys. Use `Shift+Click`, `Ctrl+Click` or {manuscript_view::SelectAllCards} to select several scene cards together for batch Status, POV or chapter moves (`Escape` clears multi-selection first).
- **Edit directly on the card**: click the selected card's title or press {manuscript_view::EditTitle} to rename it inline (`Tab` moves straight into the synopsis); click the synopsis or press {manuscript_view::EditSelected} to edit the synopsis (`Ctrl+Enter` or `Escape` finishes). Click a card's status pill, POV name or thread dots to change them in place.
- **Right-click** any card or section for a menu to open, open to the side, edit, set status, POV or threads, insert a scene before or after, move to another chapter, duplicate or delete.
- **Open** a document or folder with a double-click or `Enter`. Press {manuscript_view::GoToParent} to return to the folder card and select it. Use {workspace::OpenToSide} to open beside the corkboard.
- **Reorder cards** by dragging a folder or document to the left half of a sibling’s card to insert it before that card, or the right half to insert it after. Use {workspace::MoveItemUp} and {workspace::MoveItemDown} to move the selection one place among siblings. Filtered moves use the full sibling list, including hidden items. To change folders, use the binder or **Move to…**. In Status, POV or Thread groups and columns, dragging across lanes updates that field. Folders have their own group in these views. Choose **Structure** and turn off **Use columns** to return to the binder order or your filtered results.
- **Find a card’s parent** by right-clicking it and choosing **Show in folder**. Longhand clears the shared filters, selects the card in its folder and briefly highlights it. The same command works on Outline rows.
- **Add items** with **+** at the top or on a folder card. Choose **New document…** or **New folder…**. Adding inside a card opens that folder and selects the new item.
- **Delete items** from the card's hover or right-click menu, or with {workspace::DeleteItem}. Completely blank entries delete straight away (with **Undo** in the status bar); anything with content or children asks first.

Everything else you can do to a scene or section works on the selected item: rename it, delete it, or [merge a scene with the next](#splitting-and-merging-scenes).

## Checking a move
<!-- keywords: continuity, preview move, spoilers, reveal, reorder, move anyway -->

If you move a reveal earlier, the reader may already know the secret
by the time a character asks about it. **Check continuity** shows which
scenes would change, whose knowledge would change, and the old and new
answers. It includes scenes hidden by your filters.

The check uses [facts you’ve recorded](story.md#continuity-in-a-scene).
It runs when you drop a card, move a scene or section in the binder, use
the move keys, or choose a destination with **Move to**. If nothing
changes about the answers, the move goes ahead straight away.

Press `Escape` to keep the old order or choose **Move anyway** to go
ahead. You can undo the move in one step. The prose and facts stay intact.

## The outline
<!-- keywords: table, outliner, spreadsheet, columns, sort scenes, scene list, metadata, tree -->

Read down the page to follow the story. The bar beside each word count compares that row with the longest visible item. Use the left and right arrows to choose the title or synopsis, then press {manuscript_view::EditSelected} to edit it. Press `Enter` to accept or `Escape` to cancel.

Choose **Table** from **Synopses** to compare several details at once. The table shows the expanded tree with Title, Status, POV, Synopsis, Goal, Words, Time and Threads. Choose **Synopses** from **Table** to return to the reading layout.

- **Expand and collapse** individual sections with their chevron (**▸** / **▾**), or use **Expand all** and **Collapse all** in the header (under **More** in a narrow pane) to show the full subtree or just the immediate children. Press {manuscript_view::ToggleSectionCollapse} on a folder to toggle it.
- **Drill down and step up** with a section's **→** button (or double-click / `Enter`) to make that section the highest level shown. Click the parent name beside **↑** or any breadcrumb above the table to return upward.
- **Add and delete** directly in Outline. Point to a row or select it to show its buttons. Use **+** in the header or on a section row to add a child item. Click a row’s trash icon to delete that item, or press {workspace::DeleteItem} to delete the selected item. Longhand removes blank entries immediately with **Undo** in the status bar and asks before deleting anything else.

Open **Columns** in the table or press {manuscript_view::ChooseColumns} from either outline layout. Check the columns to show, including any scene fields. Each change updates the outline immediately. Use the arrows and `Space` or type a name and press `Enter`. Press `Escape` or click outside when you’re done. **Title** stays in view as you scroll across. Longhand remembers the order, width and wrapping of hidden columns for this project.

The table starts with **Compact outline**, which shows Title, Status, POV, Words and Threads. **Show all columns** restores the full table. **Show thread legend** ({manuscript_view::ToggleThreadLegend}) toggles the thread color key below the header. Hiding the column you sorted by puts the outline back in manuscript order.

Drag the right edge of a column heading to resize it.
Click the arrow on a column heading or press {manuscript_view::ColumnOptions}
in that column to move it left or right, widen or narrow it, or wrap long
answers. Click the heading itself to sort by its values. Choices use
their order in Project settings, dates use the project calendar and
references use names. Blank cells come last in either direction.
Sorting changes the order within each folder. Restore manuscript order before moving items.
Choose **Restore manuscript order** above the table to stop sorting.

- **Reorder** by dragging a row before or after a sibling, or use {workspace::MoveItemUp} and {workspace::MoveItemDown}. The six dots mark rows you can drag in manuscript order. Dropping after an expanded folder places the item after all its children.
- **Move** from cell to cell with the arrow keys, or click one.
- **Change a cell** with {manuscript_view::EditSelected}. On documents you can edit title, synopsis, goal, [time](story.md#times), status, POV and threads; on folders you can edit title and synopsis inline. `Enter` or **Save** accepts it, `Tab` accepts and moves one column, and `Escape` cancels. Leaving a cell applies a valid value. If there’s an error, `Enter` keeps the cell open to fix it and clicking away keeps the old value. The word count updates from the prose.
- **Open or drill down** with `Enter`, or a double-click on a title (opens a document, or opens a folder).
- **Add an item** with the **+** button at the top or on any section row: Longhand prompts for its title with a pattern-detected suggestion when siblings follow a numbering scheme.
- **Sort** by clicking a column heading or pressing {manuscript_view::SortByColumn} in that column. Click once for ascending, again for descending, and a third time for the order of the novel. Sorting leaves the order in your manuscript intact.

Sort by **Status** to see what is still an idea, by **Words** for the longest scenes, or by **Time** for the order things happen in.

## Draft
<!-- keywords: read the manuscript, reading a chapter or the whole novel, continue reading, read through, continuous, full manuscript, combined view -->

Open a document to edit it on its own in **Draft**. Open a folder to edit its documents together on one page. From a document, choose **Outline** or **Corkboard** to open its parent folder, then choose **Draft**. Choose **View › Draft** ({workspace::OpenReading}) for the whole novel. To read the compiled book, choose [Reading mode](#reading-mode).

As you scroll a folder or the whole novel in **Draft**, a dot in the binder marks the document you're passing through. The dot appears when that document's row is visible in the binder, and your selection stays where you left it.

When you switch to Draft from Corkboard, Outline or Threads, the inspector
shows the selected scene. If you haven’t selected a scene, it shows the
one at the top of the page. Click another scene to see its details.

Use the **Previous document** and **Next document** buttons to show the start
of a neighbouring scene on the combined page. The buttons stop at the
ends of the current manuscript. **Page down** and **Page up** move through
the whole page, keeping two lines in view when there’s room. **Go to top**
and **Go to bottom** take you to the ends of the combined page.

When editing with excerpts above or below the scene, **Previous document**
and **Next document** open the adjacent scene at its beginning and keep
**Return to Draft** available.

After editing a scene in the whole novel, click **Manuscript** in the binder to return to scrolling the draft with the keyboard.

The pane header shows the current scene and its enclosing chapters, parts or books. As you scroll, it follows the scene at the top of the page. When you edit inline, it follows the scene you’re editing. Hover over the title to see the full path when space is tight.

The status bar shows the live word count for the open folder, including its subfolders. Open a scene on its own to see just its word count.

Click a paragraph to edit it. Each scene keeps its own file, comments and undo history, and saves automatically. Move up from the first line or down from the last line to step into the adjacent scene. Double-click a scene title to open it on its own. Press {workspace::NewDraftPeer} or click **New** in the Draft header to start the next document. The action follows the document you’re editing. **New chapter** starts another single-file chapter, **New scene** starts another scene, and **New section** starts another section. A prologue beside chapters suggests **New chapter**. If no pattern is clear, use **New document**. The new file comes immediately after the current one. You can keep typing in the same Draft.

Use the arrow beside **New** for more ways to add a document. Right-click in the prose for **New** and **Split**, or press {workspace::DraftChoices} to see both sets of choices together. For example, choose **New chapter** from a scene to start a chapter after the whole current chapter. A new chapter folder opens with its first document ready to write in. These actions use template defaults. For a choice of templates, use the binder or planning commands.

| To | Press |
|---|---|
| Scroll | `Up` and `Down` (`j` and `k` in Helix and Vim) |
| Go on by a page, or back | `Page Down` and `Page Up`, or `Space` and `Shift+Space` in the Standard keymap |
| Go to the next or the previous scene | {manuscript_view::NextScene} and {manuscript_view::PreviousScene} |
| Open the top scene on its own | `Enter` |

When you open a single scene from Draft, the end of the previous scene and the start of the next stay visible where available. Click either excerpt to edit that scene, or use **Edit previous document in Draft** ({workspace::EditPreviousScene}) and **Edit next document in Draft** ({workspace::EditNextScene}). Choose **Return to Draft** ({workspace::ContinueReading}) to return to the combined page at the paragraph you edited. If the scene is already open in another pane, Longhand takes you there and leaves Draft open alongside it.

## Reading mode
<!-- keywords: compiled book, read through, reader mode, ebook, footnote, pages -->

Click the glasses icon in the pane header. In Draft, it sits just
left of the view switcher. In a scene, it sits beside **Split pane**.
You can also choose **View › Reading Mode** or run **Reading mode** from
the command palette. Longhand saves both panes and opens the book for reading.
Use **Close** or `Escape` to return to your previous layout and annotate in the editor.

Reading mode includes written, placed scenes and respects collation exclusions. Longhand remembers your place, font, size, margins, theme and scrolling preference for each book on this device. If files change on disk, Longhand reloads the book at your reading position.

| To | Press |
|---|---|
| Turn a page | `Space` or `Right` for the next, `Shift+Space` or `Left` for the previous |
| Switch between pages and continuous scrolling | `S`, then scroll with the wheel, arrows or `J` and `K` |
| Jump to a division, chapter or scene | `T`, or `[` and `]` between chapters |
| Read a footnote and return | Click its number or press `N`, then `Backspace` |
| Choose font, size, margins or theme | `F`, `Z` (`−`/`+` adjust), `W`, `P` |
| Copy a passage | Drag to select text or use `Shift+Left` and `Shift+Right`, then right-click and choose **Copy** |

## Splitting and merging scenes
<!-- keywords: divide a scene, cut in two, join scenes, combine scenes, break up a long scene -->

In a chapter or scene, click **Split** in the Draft header to move the text after the cursor into a sibling file. Leave text on both sides of the cursor and clear any selection to enable **Split**. The arrow beside **Split**, the right-click menu and **Edit** offer the same choices. The first choice is **Split into two chapters** in a chapter or **Split into two scenes** in a scene. The second file keeps the status and point of view and gets a numbered title such as “Arrival 2”. A scene break at the cursor becomes the boundary between the files.

To keep a single chapter or scene, choose **Split into scenes** or **Split into sections**. **Split into…** lets you choose another child hint or Auto. If your whole manuscript is one document, clicking **Split** opens this choice directly. The original item becomes a folder with the same title, collation hint and opening. The first child keeps the original file. The second starts at the cursor. Choose **New scene** in a chapter document or **New section** in a scene to add a blank second child and keep the existing prose whole. From a Section, **New section** adds a sibling.

In the second scene, press Ctrl+Z to undo the split and return to the split point. If you typed after splitting, undo those edits first. The split must still be the latest binder change.

In **Edit** or the binder’s right-click menu, choose **Merge with previous file…** ({workspace::MergeWithPreviousFile}) or **Merge with next file…** ({workspace::MergeWithNextScene}). Both open the [same preview as dragging one document onto another](structure.md#combining-documents). Choose **Prepend** to put the neighbour’s text first or **Append** to put it last. The selected file keeps its title. Choose **Create folder** to keep the files separate.

The same [metadata rules](structure.md#combining-documents) apply to both commands. Resolve conflicting points of view, locations or times first. If the statuses differ, choose one for the combined scene.

Nothing that belongs to the text is lost:

- comments, suggestions and issues stay with their words, in whichever scene those are;
- what named a scene that was merged (an event shown in it, a character's change of mind, a time after it) names the scene it is part of now;
- after a split, what named the scene still names its first half. If an event is now shown in the second, change it on [the event's form](story.md#event-fact-and-thread-forms);
- footnotes go with the text that refers to them.

Moving text between scenes doesn't count as [words written](goals.md#writing-sessions). To reverse a split or merge, click **Undo** in the status bar or run **Undo binder change** in the command palette. Do this before editing the affected files. If they have changed, check [History](files.md#history) for the earlier revision.
