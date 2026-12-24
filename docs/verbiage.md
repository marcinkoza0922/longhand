# Verbiage guide

Rules and tracked inconsistencies for user-facing text in Longhand (labels,
buttons, menus, command palette titles, tooltips, placeholders, messages, and
the user manual).

For the settled product nouns enforced by automated tests
(`crates/longhand/src/wording.rs`), see
[One word per thing](design/ui/README.md#one-word-per-thing). For tone and
message structure, see `AGENTS.md` (*Writing for the app*).

## Action verbs

Use one verb per action across the app and manual:

| Action | Use | Notes |
|---|---|---|
| Move the cursor/view to a location or passage in text | **Jump to** | Used on Cuts (`Jump to`), reminders, and passage previews. Don't mix with `Go to place` or bare `Jump`. |
| Open a picker or named destination from a menu/palette | **Go to …** | E.g. `Go to scene…`, `Go to entry…`, `Go to anything…`. |
| Move keyboard focus to a panel or pane | **Focus** | E.g. `Focus binder`, `Focus editor`, `Focus other pane` (avoid `Go to the other pane`). |
| Un-hide an item filtered out of view | **Reveal** | E.g. clearing the binder filter to show an item. |
| Open an item, document, or view | **Open** | Prefer `Open entry` over `Open sheet` or `Open Codex entry`. |
| Permanently delete an item | **Delete** / **Delete…** | Add `…` when a confirmation dialog opens. |
| Detach or un-link without deleting the underlying item | **Remove** | E.g. removing a cover from export, a link override, or a scene from a thread. |
| Empty a filter, selection, or mark | **Clear** | E.g. `Clear filter`, `Clear mark`, `Clear selection`. |
| Drop unsaved edits or a draft | **Discard** | E.g. `Discard changes`. |
| Approve or turn down an agent proposal | **Accept** / **Reject** | In Project review. |
| Approve or turn down a suggestion | **Apply** / **Reject** | In annotation cards and Scene review. |
| Approve or undo a revision-pass mark | **Accept** / **Revert** | In the revision bar. |
| Mark an agent-authored item as checked | **Mark reviewed** | `workspace::MarkConfirmed` (`agent` → `confirmed`). |
| Clear staleness after checking changed scenes | **Mark up to date** | `workspace::MarkUpToDate` (distinct from **Mark reviewed**). |
| Close out a comment or fixed finding | **Resolve** | Findings that aren't a problem use **Dismiss**. |
| Bring back an earlier saved version or cut | **Restore** | E.g. `Restore passage`, `Restore version`, `Restore from History`. |
| Step back an edit, binder action, or agent task | **Undo** | E.g. `Undo binder change`, `Undo this agent task`. |
| Restore a default or sample novel to its initial state | **Reset** | E.g. `Reset sample novel…`. |
| Create a new binder item, view, finding, or entry | **New** / **New …** | Reserve **Create** for full projects (`Create project`) and **Add** for attaching something to an existing container (`Add comment…`, `Add to dictionary`, `Add fact…`). |
| Search text across the project or open document | **Find** | `Find in project`, `Replace in project`. |
| Narrow an already-shown list or tree | **Filter** | `Filter binder`, `Filter commands`, `Filter mentions and references…`. |
| Search a picker or dropdown list | **Search** | `Search icons`, `Search the manual…`. |

## Formatting conventions

- **Ellipsis (`…`)**: Always use the Unicode ellipsis `…`, never ASCII `...`.
  Add `…` to commands and buttons that open a dialog, picker, or follow-up step;
  omit it when the action runs immediately.
- **Capitalization**: Menu bar items use Title Case; palette commands, buttons,
  tabs, tooltips, placeholders, and panel headers use sentence case.
- **Menu paths**: Separate menu and settings paths with `›` (e.g.
  `File › New Project…`, `Project settings › Export`), never `→`.
- **Palette prefixes**: Use `:` for area-scoped commands in the palette
  (e.g. `Editorial: style sheet`, `Findings: filter by editorial check…`,
  `Knowledge: set to “Knows”`).
- **Conjunctions**: Write `and` instead of `&` (e.g. `Spelling and grammar`).
- **Spelling**: Use US English (`capitalized`, not `capitalised`).
- **Apostrophes**: Pick one style for UI prose (currently mixed between curly
  `’` and straight `'`).

## Resolved inconsistencies

Fixed across `crates/longhand/src/` and `crates/longhand/manual/`:

- Cuts modal `Go to place` → `Jump to` (`workspace/cuts.rs:181`,
  `manual/revision.md:35`), reminders `Jump` → `Jump to`
  (`workspace/reminders.rs:341`, `manual/notes.md:22`), and rule results
  `Open passage` → `Jump to` (`workspace/rules/results.rs:192`).
- Retired words: `New Project…` → `Customize Project…` / `Customize project…`
  (`menus/table.rs:64`, `manual/getting-started.md:19`,
  `app/new_project.rs:430`), `Open sheet` → `Open fact`
  (`workspace/fact_groups/builder.rs:116`), `Codex records` → `Codex items`
  (`app/new_project/codex_step.rs:66`), generic `record` rename errors →
  kind-specific messages (`workspace/binder_panel/renaming.rs:386,391`).
- Menu bar alignment: `New File…` → `New Document…`, `Open Archive…` →
  `Open Project Archive…`, `Command Palette` → `Command Palette…`,
  `About Longhand` → `About Longhand…`, Title Case across `Format`
  (`menus/table.rs`).
- Palette and welcome alignment: `About Longhand` → `About Longhand…`,
  `Command palette` / `All commands…` → `Command palette…`,
  `Open project settings` → `Open project settings…`,
  `Go to the other pane` → `Focus other pane`, unified `:` prefix separator
  in `commands/tables.rs`, `Import a manuscript…` → `Import manuscript…`,
  `Import from Scrivener…` → `Import Scrivener project…`, `Open archive…` →
  `Open project archive…` (`app/welcome.rs`, `manual/getting-started.md`,
  `manual/keyboard.md`).
- Manual path separator: `→` → `›` in `manual/export.md:183`,
  `manual/files.md:356`, `manual/notes.md:11,20`.
- Action consistency: `Add finding from selection` → `New finding from selection…`
  (`workspace/checks.rs:420`, `manual/agents.md:157`), `Mark TODO` /
  `Mark provisional` → `Mark as TODO` / `Mark as provisional`
  (`editor/annotations/cards.rs:200`), `Ignore issue` → `Ignore`
  (`editor/context_menu.rs:67`), thread removal tooltips → `Remove from thread`
  (`inspector/threads.rs:116`, `inspector/section_threads.rs:115`),
  `Add distance / route…` → `Add distance…` and `Units & Travel…` →
  `Units and travel…` (`sheet/travel.rs`), `Open Codex entry` → `Open entry`
  (`story/record_sheet/fact/meta.rs:51`), `Remove fact` → `Delete fact`
  (`sheet/knowledge/render.rs:128`).
- Polish: `Spelling & grammar` → `Spelling and grammar`
  (`bottom_panel/review.rs:39`), `ON THE TIME LINE` → `ON THE TIMELINE`
  (`story/calendar_editor.rs:371`), `capitalised` → `capitalized` and
  `No matches.` → `No matches` (`search_panel/render.rs`), `(nothing)` →
  `(empty)` (`bottom_panel/diff_view.rs:193`), `Hide the panel` →
  `Hide bottom panel` (`bottom_panel/render.rs:161`), `Find in Project` →
  `Find in project` (`workspace/rename/view.rs`, `workspace/palette.rs`,
  `workspace/search.rs`).

## Remaining notes

Lower-priority differences kept for context (not changed in bulk):

- Duplicate palette title: `workspace::ChangeRole` and `workspace::SetHint`
  in `commands/tables.rs:41,43` are both `"Collation hint…"`.
- Straight `'` vs curly `’` apostrophes across `app.rs`, dialogs, and
  `launcher.rs`.
- Minor button/tooltip phrasing differences in secondary views (e.g.
  `Delete` vs `Remove` in `workspace/datasets/charts.rs`, `workspace/binder_panel/menu.rs`,
  `Save` vs `Save <noun>`, `Make a copy` vs `Make editable copy`).
- `workspace/export/write.rs:115` (`"Couldn't save the record."`) uses
  *record* in the allowed export-log sense.
