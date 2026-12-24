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
- **Palette prefixes**: Use one separator for area-scoped commands in the
  palette (currently mixed between `:` and `·`; prefer `:`).
- **Conjunctions**: Write `and` instead of `&` (e.g. `Spelling and grammar`).
- **Spelling**: Use US English (`capitalized`, not `capitalised`).
- **Apostrophes**: Pick one style for UI prose (currently mixed between curly
  `’` and straight `'`).

## Known inconsistencies to clean up

Findings from auditing `crates/longhand/src/` and `crates/longhand/manual/`.
Already fixed: Cuts modal `Go to place` → `Jump to`
(`crates/longhand/src/workspace/cuts.rs:181`,
`crates/longhand/manual/revision.md:35`).

### Retired words still visible

These bypass `crates/longhand/src/wording.rs` because they live outside the
checked tables:

- **`New project…` instead of `Customize project…`**
  - `crates/longhand/src/menus/table.rs:64` (`"New Project…"`)
  - `crates/longhand/manual/getting-started.md:19` (`**New project…** (**File › New Project…**)`)
  - `crates/longhand/src/app/new_project.rs:433` dialog title `"Customize new project"`
- **`sheet` instead of `entry`**
  - `crates/longhand/src/workspace/fact_groups/builder.rs:116` (`"Open sheet"`)
- **`record` instead of naming the kind (event, fact, thread)**
  - `crates/longhand/src/app/new_project/codex_step.rs:66` (`"…reserved for built-in Codex records."`)
  - `crates/longhand/src/workspace/binder_panel/renaming.rs:386` (`"The record no longer exists."`)
  - `crates/longhand/src/workspace/binder_panel/renaming.rs:391` (`"A record needs a title."`)
  - `crates/longhand/src/workspace/export/write.rs:115` (`"Couldn't save the record."`)
- **`Mark reviewed` vs `Mark up to date`**:
  `docs/design/ui/README.md#one-word-per-thing` says `Mark reviewed`, while the
  UI uses `"Mark up to date"` (`crates/longhand/src/sheet/render.rs:71`,
  `crates/longhand/src/inspector/story.rs:210`,
  `crates/longhand/src/story/record_sheet/header.rs:100`,
  `crates/longhand/src/story/thread_graph/commands.rs:93`). Decide which one is
  canonical and align doc and UI.

### Same command, different label across surfaces

| Command | Palette (`commands/tables.rs`) | Menu bar (`menus/table.rs`) | Other surfaces / manual |
|---|---|---|---|
| `longhand::NewProject` | `"Customize project…"` | `"New Project…"` | welcome `"Customize project…"`, manual `getting-started.md:19` `"New project…"` |
| `longhand::OpenArchive` | `"Open project archive…"` | `"Open Archive…"` | welcome `"Open archive…"` |
| `longhand::ImportScrivener` | `"Import Scrivener project…"` | `"Scrivener Project…"` | welcome `"Import from Scrivener…"`, dialog `"Import Scrivener project"` |
| `workspace::ImportManuscript` | `"Import manuscript…"` | `"Manuscript…"` | welcome `"Import a manuscript…"` |
| `workspace::NewDocument` | `"New document…"` | `"New File…"` | — |
| `workspace::OpenCollate` | `"Collate manuscript…"` | `"Collate…"` | — |
| `workspace::Export` | `"Export…"` | `"Manuscript…"` | — |
| `workspace::ShowDiagnostics` | `"List spelling and grammar issues"` | `"Spelling and Grammar"` | — |
| `workspace::FocusOtherPane` | `"Go to the other pane"` | `"Focus Other Pane"` | manual `keyboard.md:293` `"Go to the other pane"` |
| `picker::Entities` | `"Go to entry…"` | `"Codex Entry…"` | — |
| `picker::Commands` | `"Command palette"` | `"Command Palette"` | welcome `"All commands…"` |
| `workspace::Help` | `"Help for the focused panel"` | `"Manual"` | welcome `"Getting started"` |
| `scene_editor::ToggleQuote` | `"Block quote"` | `"Quote"` | — |
| `scene_editor::AddComment` | `"Add comment…"` | `"Comment…"` | — |
| `scene_editor::AddSuggestion` | `"Suggest a replacement…"` | `"Suggestion…"` | — |
| `scene_editor::LinkSelectionToEntity` | `"Link selection to entry…"` | `"Link to Entry…"` | — |
| `workspace::RenameRevisionPass` | `"Rename revision pass…"` | `"Rename Pass…"` | — |
| `workspace::RecolorRevisionPass` | `"Change revision pass color…"` | `"Recolor Pass…"` | — |
| `workspace::DeleteRevisionPass` | `"Delete revision pass…"` | `"Delete Pass…"` | — |
| `workspace::ToggleExcluded` | `"Exclude or include in draft"` | `"Exclude / Include in Draft"` | — |
| `workspace::OpenAgentInstructions` | `"Editorial · Agent instructions (AGENTS.md)"` | `"Agent Instructions"` | — |
| `workspace::ChooseAgent` | `"Choose agent…"` | `"Choose Agent…"` | — |
| `longhand::OpenSampleNovel` | `"Open the sample novel"` | `"Open the Sample Novel"` | welcome `"Open the sample novel"` |

Duplicate palette title: both `workspace::ChangeRole` (`commands/tables.rs:41`)
and `workspace::SetHint` (`commands/tables.rs:43`) are titled
`"Collation hint…"`.

### Navigation wording

- **Jump to vs Go to vs Open**:
  - `crates/longhand/src/bottom_panel/diagnostics.rs:73` (`"jump to this issue"`) and
    `crates/longhand/src/editor/marks/preview.rs:197` (`"jump to this passage"`)
    vs `crates/longhand/src/workspace/rules/results.rs:192` (`"Open passage"`).
  - `crates/longhand/manual/notes.md:22` (`**Jump**`) vs
    `crates/longhand/manual/revision.md:35` (`**Jump to**`) vs
    `crates/longhand/manual/annotations.md:97` (`**Go to annotation…**`).
  - `crates/longhand/src/commands/tables.rs:28` (`"Go to the other pane"`),
    `:199` (`"Go to the fields of an event, fact or thread"`), `:217`
    (`"Import: go to the rules"`) mix `Go to` with `Focus`.
- **Opening a linked entry**: `"Open Codex entry"`
  (`crates/longhand/src/story/record_sheet/fact/meta.rs:51`) vs `"Open entry"`
  (`meta.rs:109,137,234`) vs bare `"Open"` (`crates/longhand/src/sheet/refs.rs:243,289`).
- **Other/side pane**: `"Open entry to the side"`
  (`crates/longhand/src/editor/context_menu.rs:127`) vs `"Open in other pane"`
  (`crates/longhand/src/workspace/binder_panel.rs:449`).
- **Show/hide article `"the"`**: `"Hide the panel"`
  (`crates/longhand/src/bottom_panel/render.rs:161`) vs `"Hide bottom panel"`
  (`crates/longhand/src/workspace/status_bar.rs:366`).

### Destructive and removal wording

- **Delete vs Remove**:
  - `crates/longhand/src/sheet/travel.rs:331` (`"Delete distance / route"`) and
    `crates/longhand/src/sheet/structured.rs:233` (`"Delete this fact"`) vs
    `crates/longhand/src/sheet/knowledge/render.rs:128` (`"Remove fact"`) and
    `crates/longhand/src/sheet/changes/render.rs:197` (`"Remove timed change"`).
  - Removing from a thread: `"Take the scene out of this thread"`
    (`crates/longhand/src/inspector/threads.rs:116`), `"Remove thread from this section"`
    (`crates/longhand/src/inspector/section_threads.rs:115`), `"Remove from thread"`
    (`crates/longhand/src/story/thread_graph/commands.rs:71`), `"Remove from the thread"`
    (`crates/longhand/src/story/record_sheet/thread.rs:220`).
  - `crates/longhand/src/workspace/binder_panel/menu.rs` mixes `"Delete…"` and
    `"Remove from project…"`.
  - `crates/longhand/src/workspace/datasets/charts.rs:122` (`"Remove"`) vs `:254`
    (`"Delete"`).
  - `crates/longhand/src/workspace/checks/form.rs:210` uses a two-step inline
    `"Delete…"` → `"Confirm deletion"`.
- **Mark / Clear mark**:
  - `crates/longhand/src/editor/annotations/cards.rs:199,201` (`"Mark provisional"`,
    `"Mark TODO"`) vs `crates/longhand/src/editor/context_menu.rs:94,95`
    (`"Mark as TODO…"`, `"Mark as provisional…"`).
  - `crates/longhand/src/editor/annotations/cards.rs:223` (`"Clear mark"`) vs
    `crates/longhand/src/editor/context_menu.rs:103,105` (`"Clear TODO mark"`,
    `"Clear provisional mark"`).
- **Ignore / Add to dictionary**:
  - `crates/longhand/src/editor/diagnostics/card.rs:85` (`"Ignore"`) vs
    `crates/longhand/src/editor/context_menu.rs:64` (`"Ignore issue"`).
  - `crates/longhand/src/editor/diagnostics/card.rs:69` (`"Add to dictionary"`) vs
    `crates/longhand/src/editor/context_menu.rs:62` (`"Add “{word}” to dictionary"`) vs
    `crates/longhand/manual/keyboard.md:360` (`"Add word to dictionary"`).
- **Clear filter**: `"Clear filter"` (`crates/longhand/manual/structure.md:276`),
  `"Clear"` (`crates/longhand/manual/planning.md:53`,
  `crates/longhand/manual/story.md:496`), `"Clear scene filters"`
  (`crates/longhand/manual/keyboard.md:405`).

### Creation, editing, and saving

- **Finding creation**: `"Add finding from selection"`
  (`crates/longhand/manual/agents.md:157`) vs `"New finding from selection…"`
  (`crates/longhand/manual/story.md:624`,
  `crates/longhand/src/commands/tables.rs:99`).
- **Add distance**: `"Add distance…"` (`crates/longhand/src/sheet/layout.rs:382`)
  vs `"Add distance / route…"` (`crates/longhand/src/sheet/travel.rs:414`).
- **Edit entry / Edit thread**: `"Edit"` (`crates/longhand/src/sheet/mode.rs:174`)
  vs `"Edit entry"` (`crates/longhand/src/sheet/view.rs:366`); `"Change threads…"`
  (`crates/longhand/src/story/thread_graph/commands.rs:65`) vs `"Edit thread"`
  (`commands.rs:78`).
- **Make a copy**: `"Make a copy"`
  (`crates/longhand/src/export/dialog/edition/controls.rs:68`) vs
  `"Make editable copy"` (`crates/longhand/src/story/calendar_editor.rs:269`).
- **Save vs Done**: bare `"Save"` (`workspace/leave.rs:100`,
  `workspace/editorial.rs:328`) vs noun-qualified (`"Save relation"`,
  `"Save rules"`, `"Save table"`, `"Save field"`, `"Save type"`) vs `"Done"`
  (`sheet/mode.rs:188`).
- **Compare vs Diff**: `"Compared with now"`
  (`crates/longhand/src/history_view/render.rs:342`) vs
  `"Compare with current draft"` (`crates/longhand/src/workspace/snapshots/dialog.rs:151`)
  vs `"Hide diff"` / `"Show diff"`
  (`crates/longhand/src/workspace/snapshots/comparison.rs:119`).
- **Project scope**: `"Entire project"` (`search_panel/render.rs:188`) vs
  `"Whole project"` (`history_view/render.rs:96`) vs `"Whole manuscript"`
  (`collation.rs:76`).

### Formatting, capitalization, and separators

- **Menu separator `→` vs `›`** in manual:
  `crates/longhand/manual/export.md:183`, `files.md:356`, `notes.md:11,20`.
- **Palette prefix `:` vs `·`** in `crates/longhand/src/commands/tables.rs`:
  notably `Findings · Filter by editorial check…` (`:224`) beside
  `Findings: show one kind…` (`:223`), and `Knowledge · Set to …` (`:258-262`)
  beside `Knowledge: open the selected character` (`:257`).
- **`Format` menu mixed casing** in `crates/longhand/src/menus/table.rs:150-184`:
  `"Small caps"`, `"Align left"`, `"Clear formatting"` beside `"Scene Break"`,
  `"Quote"`, `"Justify"`.
- **Empty recent projects casing**: `"No Recent Projects"`
  (`crates/longhand/src/menus.rs:158`) vs `"No recent projects"`
  (`crates/longhand/src/app/welcome.rs:210`).
- **Find in Project casing**: `"Find in project"`
  (`crates/longhand/src/search_panel.rs:99,212`,
  `crates/longhand/manual/keyboard.md:311`) vs `"Find in Project"`
  (`workspace/rename/view.rs:388,435`, `manual/writing.md:235`).
- **`Spelling & grammar`** (`crates/longhand/src/bottom_panel/review.rs:36`) vs
  `"Spelling and grammar"` everywhere else.
- **`ON THE TIME LINE`** (`crates/longhand/src/story/calendar_editor.rs:371`) vs
  `"timeline"` everywhere else.
- **Ellipsis inconsistencies**:
  - `"About Longhand…"` (`app/welcome.rs:299`) vs `"About Longhand"`
    (`menus/table.rs:361`, `commands/tables.rs:17`).
  - `"All commands…"` (`app/welcome.rs:297`) vs `"Command Palette"` /
    `"Command palette"`.
  - `"Search the manual…"` (`menus/table.rs:356`, `commands/tables.rs:279`,
    `app/welcome.rs:295`) vs `"Search the manual"` (`manual/view/render.rs:135`).
  - `"Settings…"` (`menus/table.rs:107`, `app/welcome.rs:298`) vs
    `"Open project settings"` (`commands/tables.rs:21`,
    `manuscript/corkboard/details.rs:60`).
  - `"Delete…"` (`inspector/finding.rs:161`) vs `"Delete"`
    (`inspector/annotations.rs:448`, `workspace/novel_settings/fields/codex.rs:254,337`).
  - `"New…"` (`story/toolbar.rs:122`) vs `"New"` (`story/toolbar.rs:100,128`).
- **Other small polish items**:
  - `crates/longhand/src/search_panel/render.rs:230`: `"capitalised"` (British spelling).
  - `crates/longhand/src/search_panel.rs:444`: `"No matches"` vs
    `crates/longhand/src/search_panel/render.rs:312`: `"No matches."`.
  - `crates/longhand/src/bottom_panel/diff_view.rs:101`: `"(empty)"` vs `:193`:
    `"(nothing)"`.
  - `crates/longhand/src/workspace/remote/update.rs:410`: button id
    `"cancel-update"` labeled `"Close"`.
  - `crates/longhand/src/launcher.rs` / `launcher/programs.rs` use curly `’`;
    `crates/longhand/src/app.rs` and several dialogs use straight `'`.
