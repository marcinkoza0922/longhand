# Structure and the binder

The manuscript is a list of chapters, each a list of scenes. You build and rearrange it in the binder, the panel on the left, and see the details of whatever is open in the inspector, the panel on the right.

## Chapters and scenes
<!-- keywords: outline, parts, acts, reorder, sections -->

| To | Use |
|---|---|
| Add a scene | {workspace::NewScene}: after the selected scene, at the end of the selected chapter, or at the end of the manuscript |
| Add a chapter | {workspace::NewChapter}: after the selected chapter (or the selected scene's), with a first scene in it |
| Rename the selected scene or chapter | **Rename…** ({workspace::RenameItem}) |
| Change its ID | **Change ID…** ({workspace::ChangeItemId}) |
| Move it earlier or later | **Move item up** ({workspace::MoveItemUp}) and **Move item down** ({workspace::MoveItemDown}) |
| Move a scene to another chapter | **Move scene to chapter…** ({workspace::MoveSceneToChapter}): pick the chapter; the scene goes to its end |
| Delete the selected scene or chapter | **Delete…** ({workspace::DeleteItem}) |

These act on what is selected in the binder, which follows the open scene. A new scene is called "Untitled scene" and opens at once, ready to type in; rename it when you know what it is.

**Moving.** A scene moved up from the top of its chapter goes to the end of the previous chapter, and moved down from the bottom, to the start of the next. Moving and deleting only work from the binder's tree (with the keyboard in it), so they can't happen by accident while you write.

**IDs.** Every scene and chapter has an ID, such as `dockside`, made from its first title. The ID is the scene's file name and is how everything else refers to it, so renaming a scene keeps its ID. **Change ID…** renames the file and updates every reference to the scene in the project. IDs are lowercase letters, digits and hyphens.

**Deleting.** Longhand asks first. Before a scene is deleted, a snapshot is committed, so it stays in the project's history and can be restored (see [version control](files.md#version-control)). Deleting a chapter keeps its scenes: they move to **Unplaced scenes**.

**Unplaced scenes** are scene files that belong to no chapter, such as the scenes of a deleted chapter or a scene file added from outside Longhand. They are listed in their own group in the binder. Use **Move scene to chapter…**, or **Move item up**, to put one back into the manuscript.

The order of chapters and scenes is kept in one file, `manuscript/structure.toml`, never in file names, so reordering changes only that file. See [Files and version control](files.md).

## The binder
<!-- keywords: sidebar, outline, navigator, tree, project panel -->

The binder lists, from the top:

- **Manuscript**: the chapters and their scenes, in reading order, each with its word count;
- **Unplaced scenes**, if there are any;
- **Codex**: the entity types (Characters, Locations, …), each with its [groups](codex.md#groups) and entries, then the calendars; see [The Codex](codex.md);
- **Story**: the events in story order, the facts, the threads and the findings, in groups; see [Story records and views](story.md).

The manuscript and the Codex have an icon and a color each: their headings, chapters, types and groups are in that color, while scenes and entries are in the ordinary one. A theme can [choose the colors](appearance.md#thread-colors-and-other-signals).

Story records that may be out of date with the scenes they came from are marked "● stale", and a collapsed group says how many it holds. The **Findings** group says how many are open.

Selecting a scene or a Codex entry opens it in the editor while the keyboard stays in the binder, so you can look through scenes quickly. {workspace::OpenItem} opens the selected item and moves the keyboard into it; on an entity type it opens the type's editor. Clicking the **Story** row's name opens [the Story document](story.md#the-story-document) (a click on its chevron shows what is in it); every other group expands wherever you click it.

Right-click a row for the commands that apply to it: new scene or chapter, rename, change ID, move, delete; for entries and records also **Mark reviewed**, **Mark up to date** and **Edit type**, for entries, **Move to group…**, for findings, **Dismiss…**, **Resolve** and **Reopen**; on the Story row, opening each view; and on its groups, creating events, facts or threads. The menu of **Codex** has new entities, types and calendars.

### Moving around the binder
<!-- keywords: navigate, arrow keys, keyboard navigation -->

| To | Press |
|---|---|
| Move the selection | `Up` and `Down` (also `j` and `k` in Helix and Vim) |
| Collapse or expand a group | `Left` and `Right` (also `h` and `l`) |
| Go to the first or last row | `Home` and `End` (also `g g`, and `g e` in Helix or `G` in Vim) |
| Open the selected item | {workspace::OpenItem} |
| Filter | {workspace::FilterBinder} |
| Back to the editor | {workspace::FocusEditor} (also `Escape` in Helix and Vim) |

In the Helix and Vim keymaps the leader keys for [pickers](keyboard.md#pickers), Review and the story views work in the binder too.

### Filtering
<!-- keywords: search, find scene, narrow down -->

Type in the field at the top of the binder (or press {workspace::FilterBinder} in the tree) to narrow the binder to matching scenes, chapters, entries and records. Matching is fuzzy, so a few letters of a title are enough, and an entry's aliases count. The chapters, types and groups the matches belong to stay in view, expanded. `Enter` moves to the results, `Down` moves into the tree, and `Escape` clears the filter.

## The inspector
<!-- keywords: properties, metadata, details panel, right panel, scene details -->

The inspector shows the details of what is open. With a story view open, it shows the row or cell selected in the view. Its sections can be collapsed by clicking their headers.

**For a scene:**

- **Scene**: a form for the scene's **Title**, **Status**, **POV** (choose from the Codex, or open the character's sheet), **Synopsis**, word **Goal** (a whole number, or empty for none), **Time** and **Threads**. Changes apply as you make them and are saved with the scene. Time is written as text, such as `1182-03-14T18:00` or `after the-wedding + 2d`, and the date it means is shown under the field; see [Story records and views](story.md). Threads are chips: click one to open the thread, × to take the scene out of it, **Add…** to pick another.
- **Findings**: the open [findings](story.md#findings) with a passage in the scene, when there are any. Click one to go to its text; one whose text is gone has **Place at selection**.
- **Facts**: the chapter it is in and its words against its goal.
- **Mentioned in this scene**: the Codex entries the prose names, grouped by type, with how often. Click one to open its sheet.
- **Ambiguous names**: names that more than one entry uses, which aren't linked automatically. See [The Codex](codex.md).
- **Comments & suggestions**, **Orphaned** and **Closed**: the scene's annotations. See [comments and suggestions](annotations.md#comments-and-suggestions).
- **Events shown** and **Based on this scene**: the events the scene depicts and the story records made from it, with stale ones marked.

**For a Codex entry:** whether it is stale, the scenes that mention it, in reading order (**Mentioned in**), and what refers to it (**Referenced by**).

**For an event, fact or thread:** whether it is stale, its **Details** (an event's time, participants, place and threads; a fact's truth and who knows it; a thread's members) and what refers to it.

Every control and every row that leads somewhere can be reached with `Tab` and `Shift+Tab`; `Enter` or `Space` activates it. `Escape` returns to the editor.
