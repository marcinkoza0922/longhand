# Planning and reading

Use **Corkboard** to arrange the story, **Outline** to read it in summary, [Threads](story.md#the-thread-graph) to follow a storyline or **Continuous draft** to edit several scenes on one page. Changes carry across all four views.

## Manuscript views
<!-- keywords: manuscript, overview, views, whole novel, plan, bird's-eye view, levels, drill down, breadcrumbs -->

Open any container section (a book, an act, a part or a chapter) in the binder to read it, then switch to **Corkboard** or **Outline** to plan at that level. Inside either planning view, click a section's arrow (**→**) or double-click it to drill down into that level, and use the parent link (**↑**) or breadcrumbs at the top to move back up. **Project** brings back the whole novel, including any unplaced scenes. Find in Project searches across the series.

Switch views above the page. In a narrow pane use **Views** or the name of the current view. Use the back arrow to return to your sentence. To keep the page in sight, choose [Split pane](getting-started.md#two-documents-side-by-side).

Click **Manuscript** in the binder to return to the last view you used. The first time it opens as the corkboard. You can also filter the binder for “cards” or a view name.

| View | Key |
|---|---|
| **Corkboard** | {workspace::OpenCorkboard} |
| **Outline** | {workspace::OpenOutline} |
| **Threads** | {workspace::OpenThreads} |
| **Continuous draft** | {workspace::OpenReading} |

They are in the **View** menu too. If you plan before you write, Longhand can open your novels [at the corkboard or the outline](settings.md#startup).

## See the whole story
<!-- keywords: level, synopsis, titles only, planning fields, length, overview, payoff -->

Choose **Parts**, **Chapters** or **Scenes** at the top of either planning view.
The names come from your project. If you’ve written section synopses, Longhand
starts with the highest level that has one. Otherwise it starts with scenes.
Switch between the outline and the corkboard to keep your place.

Open **Synopses** ({manuscript_view::ChooseContent}) and choose **Titles only**
to scan the sequence. For built-in [scene and folder metadata](structure.md#scene-and-folder-metadata)
(**Location** and **Author**), show their optional columns in the Outline.
Longhand remembers the choice for each level. Press the same key and type a
level name to change levels from the keyboard. Type a part or chapter name to
jump to a top-level section in the current view.

Double-click a section or press `Enter` to work inside it. Press
{manuscript_view::GoToParent} to return. Filters show matching scenes.
Clear the filters to return to the level you chose.

## Filtering scenes
<!-- keywords: POV, point of view, thread, subplot, gaps, distance, status, missing synopsis, legend, colors, planning -->

To see how long a subplot disappears for, choose **Filter** ({manuscript_view::FilterScenes}) on the corkboard or outline. Type a thread name and press `Enter`. The list stays open so you can add another filter. Press `Escape` or click outside to return to your plan. Scenes count if they belong to the thread themselves or show an event in it. **Legend** ({manuscript_view::ToggleThreadLegend}) pairs the colored dots with thread names. Clicking a name filters by that thread too. In a narrow pane, look in **More** for the legend, card details or **New scene…**. The **New scene** action in a corkboard column adds a scene immediately.

Between matches you’ll see how many scenes and words you skipped. The counts cross chapter boundaries. The words beside a chapter title still count the whole chapter. Unplaced scenes have no distance from the rest of the book. If the outline is sorted by a column, return to manuscript order to see gaps.

You can combine a thread, a POV, a status and **Missing synopsis**. The number next to each choice shows how many scenes you’d see after clicking it. Choose Mara and then Draft to see only her scenes still in draft. Choose another POV to replace her. Click **×** beside an active filter to remove it. **Clear** ({manuscript_view::ClearFilters}) removes all the filters. If you fill in a missing synopsis, the scene stays until you leave the field.

Corkboard, Outline and **Threads** in **Scenes** mode share these filters, even side by side. In Threads, filtered scenes keep their place so you can see the distance between appearances. The binder, Continuous draft and exports still include the full manuscript. The filters clear when you close the project or when they would hide a scene you just created or brought back with Undo.

You can combine filters for thread, POV, status and **Missing synopsis**;
built-in [scene and folder metadata](structure.md#scene-and-folder-metadata)
(**Location** and **Author**) can also be viewed as columns in the Outline.

## The corkboard
<!-- keywords: index cards, storyboard, plan, synopsis, rearrange scenes, scrivener, plotter, beat sheet, kanban, columns -->

Each card shows a title, the full synopsis and a word count. Cards in the same row grow to fit the longest text. Changing the size changes how many cards fit across the page. A scene with a blank synopsis can show its opening words in italics. Unwritten scenes have a dashed border. Look for scenes outside the structure under **Unplaced** at the end of **Scenes**.

Click **▾** on a heading or press {manuscript_view::ToggleSectionCollapse} to fold it. Click a title in the folded preview to go there. Use **Collapse** and **Expand all** for the whole board. Click **+** on the heading to add a child item.

Choose **Display › Show scene metadata** for clickable POV, status, [thread](story.md#events-facts-and-threads) dots, [goals](goals.md#scene-goals) and indicators for findings, notes and stale details.

Open **Display** to choose card size (**Compact**, **Medium** or **Large** — or press {manuscript_view::ToggleCompactCards}, {manuscript_view::CardSizeUp} and {manuscript_view::CardSizeDown}), a left **Color cards by** stripe ({manuscript_view::CycleColorBy}: None, Status, POV or Thread), **Group by** (Structure, Status, POV or Thread), **Rows** or **Columns** layout ({manuscript_view::ToggleColumnsMode}), opening-prose previews, scene numbers, the thread legend ({manuscript_view::ToggleThreadLegend}), and **Card details…**. Longhand remembers these choices for the project. When you move a filtered card, it lands directly before or after the card you drop it beside. Keyboard moves still step through the full manuscript.

Open **Display › Card details…** ({manuscript_view::ChooseCardDetails}). If you have no
scene fields yet, choose **Open project settings** and add one under **Schemas › Scene**.
Check the fields to show. Numbers give their order on the card. Use the
move commands below the list to change it. Point at a shortened line to see all of it.
Click the line to edit it. Compact and regular cards each remember their
own choices on this device. Choose a section field from **Synopses** to
read it across sections. The outline table shows all section fields beneath
their rows.

- **Select** a scene or section card with a click or the arrow keys; jump between section headings with {manuscript_view::PrevSection} and {manuscript_view::NextSection}. Use `Shift+Click`, `Ctrl+Click` or {manuscript_view::SelectAllCards} to select several scene cards together for batch Status, POV or chapter moves (`Escape` clears multi-selection first).
- **Edit directly on the card**: click the selected card's title or press {manuscript_view::EditTitle} to rename it inline (`Tab` moves straight into the synopsis); click the synopsis or press {manuscript_view::EditSelected} to edit the synopsis (`Ctrl+Enter` or `Escape` finishes). Click a card's status pill, POV name or thread dots to change them in place.
- **Right-click** any card or section for a menu to open, open to the side, edit, set status, POV or threads, insert a scene before or after, move to another chapter, duplicate or delete.
- **Open or drill down** with a double-click or `Enter` (opens a scene, or zooms into a section), step up with {manuscript_view::GoToParent}, or open beside the corkboard with {workspace::OpenToSide}.
- **Move it** by dragging scene cards or collapsed section cards: a bar shows where it will go, and a chapter or lane lights up when dropping into it. In Status, POV or Thread grouped/column views, dragging a card across lanes updates that field. Or use {workspace::MoveItemUp} and {workspace::MoveItemDown} to move it earlier and later.
- **Add items** with **+** at the top, on a section heading or on a section card.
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

Read down the page to follow the story. The bar beside each word count compares that row with the longest visible item at the same level. Use the left and right arrows to choose the title or synopsis, then press {manuscript_view::EditSelected} to edit it. Press `Enter` to accept or `Escape` to cancel.

Choose **Table** from **Synopses** to compare several details at once. This shows the whole tree with Scene, Status, POV, Synopsis, Goal, Words, Time and Threads. Choose **Synopses** from **Table** to return to the reading layout.

- **Expand and collapse** individual sections with their chevron (**▸** / **▾**), or use **Expand all** and **Collapse** in the header to reveal all scenes across an act or roll back up to higher levels.
- **Drill down and step up** with a section's **→** button (or double-click / `Enter`) to make that section the highest level shown, and click the parent link (**↑**) or any breadcrumb above the table to return upward.
- **Add and delete** directly on the board: use the **+** button in the header or on any section row to add a child item, and the trash icon on any row (or {workspace::DeleteItem}) to delete it. Blank entries remove immediately with **Undo** available in the status bar; non-blank entries ask first.

Open **Columns** in the table or press {manuscript_view::ChooseColumns} from either outline layout. Check the columns to show, including any scene fields. Each change updates the outline immediately. Use the arrows and `Space` or type a name and press `Enter`. Press `Escape` or click outside when you’re done. **Scene** stays in view as you scroll across. Longhand remembers the order, width and wrapping of hidden columns for this project.

**Compact outline** keeps Scene, Status, POV, Words and Threads. **Show all columns** restores the full table. **Show thread legend** ({manuscript_view::ToggleThreadLegend}) toggles the thread color key below the header. Hiding the column you sorted by puts the outline back in manuscript order.

Click the arrow on a column heading or press {manuscript_view::ColumnOptions}
in that column to move it left or right, widen or narrow it, or wrap long
answers. Click the heading itself to sort by its values. Choices use
their order in Project settings, dates use the project calendar and
references use names. Blank cells come last in either direction.
When sorted, click the chapter name below a scene to open its chapter.
Choose **Restore manuscript order** above the table to stop sorting.

- **Move** from cell to cell with the arrow keys, or click one.
- **Change a cell** with {manuscript_view::EditSelected}. On scenes you can edit title, synopsis, goal, [time](story.md#times), status, POV and threads; on sections you can edit title and synopsis inline. `Enter` or **Save** accepts it, `Tab` accepts and moves one column, and `Escape` cancels. Leaving a cell applies a valid value. If there’s an error, `Enter` keeps the cell open to fix it and clicking away keeps the old value. The word count updates from the prose.
- **Open or drill down** with `Enter`, or a double-click on a title (opens a scene, or zooms into a section).
- **Add an item** with the **+** button at the top or on any section row: Longhand prompts for its title with a pattern-detected suggestion when siblings follow a numbering scheme.
- **Sort** by clicking a column heading or pressing {manuscript_view::SortByColumn} in that column. Click once for ascending, again for descending, and a third time for the order of the novel. Sorting leaves the order in your manuscript intact.

Sort by **Status** to see what is still an idea, by **Words** for the longest scenes, or by **Time** for the order things happen in.

## Continuous draft
<!-- keywords: read the manuscript, reading a chapter or the whole novel, continue reading, read through, continuous, full manuscript, combined view -->

Click a chapter or part in the binder to edit its scenes together on one page. Choose **View › Continuous Draft** ({workspace::OpenReading}) for the whole novel. To review the compiled book with comments, suggestions and findings, choose [Review mode](#review-mode).

Click a paragraph to edit it. Each scene keeps its own file, comments and undo history, and saves automatically. Move up from the first line or down from the last line to step into the adjacent scene. Double-click a scene title to open it on its own. Choose **New scene** in a chapter header (or press {workspace::NewScene}) to add a scene with the chapter’s title. If the header shows **New scene…**, choose a template first.

| To | Press |
|---|---|
| Scroll | `Up` and `Down` (`j` and `k` in Helix and Vim) |
| Go on by a page, or back | `Page Down` and `Page Up`, or `Space` and `Shift+Space` in the Standard keymap |
| Go to the next or the previous scene | {manuscript_view::NextScene} and {manuscript_view::PreviousScene} |
| Open the top scene on its own | `Enter` |

When you open a single scene from Continuous draft, the end of the previous scene and the start of the next stay visible where available. Click either excerpt to edit that scene, or use **Edit previous scene in Continuous draft** ({workspace::EditPreviousScene}) and **Edit next scene in Continuous draft** ({workspace::EditNextScene}). Choose **Return to continuous draft** ({workspace::ContinueReading}) to return to the combined page at the paragraph you edited. If the scene is already open in another pane, Longhand takes you there and leaves Continuous draft open alongside it.

## Review mode
<!-- keywords: compiled book, read through, reader mode, ebook, proof, highlight, footnote, suggest, finding -->

Choose **Review mode** at the top of Continuous draft, in **View** or in the command palette. Longhand saves both panes and shows the collated book in the center pane, keeping the menu bar, binder, inspector, bottom panel and status bar available. Hide or show sidebars as usual while reviewing.

Review mode respects your collation exclusions and includes written, placed scenes with visible scene delimiters between them. Your place, font, size, margins, reading theme and marks toggle are kept per book on this device, independent of the app theme and export settings. Clicking an included scene or section in the binder jumps to it inside Review mode; clicking an excluded scene, Codex entry or note exits Review mode (with **Back** to return).

| To | Press (when Review mode has focus) |
|---|---|
| Turn a page | `Space` or `Right` for the next, `Shift+Space` or `Left` for the previous |
| Switch between pages and continuous scrolling | `S`, then scroll with the wheel, arrows or `J` and `K` |
| Jump to a division, chapter or scene | `T`, or `[` and `]` between chapters |
| Read a footnote and return | Click its number or press `N`, then `Backspace` |
| Show or hide editorial marks | **Marks** in the top bar |
| Choose font, size, margins or theme | `F`, `Z` (`−`/`+` adjust), `W`, `P` |
| Turn the highlighter on or off | **Highlighter** in the bottom bar or `H` with no selection |
| Highlight a selection, comment, suggest or note a finding | `H`, `C`, `G`, `D` (or right-click) |
| Choose a highlight color | Click the swatch beside **Highlighter** or press `Shift+H` to choose a swatch |
| Undo or redo a highlight change | `Ctrl+Z` or `Ctrl+Y` |
| Open the selection in the scene editor | `E` or `Enter` |
| Return to your previous view | **Close** or `Escape` with the highlighter off |

Turn on **Highlighter** and drag over a passage to paint it. Release to save each stroke. Right-click or press `Escape` to stop highlighting and stay in Review mode.

With the highlighter off, drag over a passage to select it, or extend a selection with `Shift+Left` and `Shift+Right`. Selections stay within a single scene and never cross scene delimiters or footnotes.

- Right-click (or press `Menu` / `Shift+F10`) for **Copy**, **Add comment…**, **Suggest a replacement…**, **Highlight** (or **Remove highlight**), **Highlight color…**, **New finding from selection…**, **Add selection to finding…** and **Edit passage**.
- [Highlights](annotations.md#highlights) also appear in the draft. Paint over the same words in a new color to recolor them. To remove a highlight, turn off the tool, select those words and press `H`. You can undo highlight changes across scenes until you leave Review mode or the book reloads.
- Press `M` (**Highlights**) to list or jump to them. To place an unplaced highlight, select the new words in its scene, choose it from **Highlights** and confirm.
- Turn on **Marks** to show open comments, suggestions, findings, TODO, provisional and revision marks on the prose. Click a mark to inspect it in **Scene review**.
- When files change on disk while Review mode is open, it updates in place automatically.

## Splitting and merging scenes
<!-- keywords: divide a scene, cut in two, join scenes, combine scenes, break up a long scene -->

**Split scene here** ({workspace::SplitScene}) makes two scenes of one: the text after the cursor becomes a new scene, right after this one in the chapter. It is in the **Edit** menu and the editor's right-click menu. The new scene has the same status and point of view, and the same title with a number, such as "Arrival 2", so rename it when you know what it is. If there is a scene break at the cursor, it goes.

**Merge with next scene…** ({workspace::MergeWithNextScene}) does the opposite: it adds the next scene of the chapter to the end of this one, and asks whether to put a scene break between them. It is in the **Edit** menu and the right-click menu of a scene in the binder. The scene keeps its own title and details, and takes from the other what it lacks: the synopses are joined, their goals added up, and it is in the threads of both.

Nothing that belongs to the text is lost:

- comments, suggestions, revision marks and findings stay with their words, in whichever scene those are;
- what named a scene that was merged (an event shown in it, a character's change of mind, a time after it) names the scene it is part of now;
- after a split, what named the scene still names its first half. If an event is now shown in the second, change it on [the event's form](story.md#event-fact-and-thread-forms);
- footnotes go with the text that refers to them.

Moving text between scenes doesn't count as [words written](goals.md#writing-sessions). `Undo` doesn't reach back past a split or a merge, but Longhand commits the novel as it was first, so you can get it back from the [history](files.md#history).
