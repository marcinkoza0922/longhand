# Review mode and context menu cleanup

Editorial commands (`Suggest a replacement…`, `New finding from selection…`,
`Add selection to finding…`) belong to a review pass rather than drafting.
Instead of burying them in a nested submenu on the scene editor's right-click
menu, remove them from the drafting context menu and evolve
[Reader mode](reader-mode.md) into **Review mode**: a read-only compiled view
of the book that lives inside the regular workspace shell, supports full
editorial annotation, and exposes a clean, flat review context menu.

## 1. Scene editor context menu

Remove three editorial-pass items from `SceneEditor::context_menu_groups`
(`crates/longhand/src/editor/context_menu.rs`):

- **Suggest a replacement…**
- **New finding from selection…**
- **Add selection to finding…**

Keep **Add comment…**, draft marks (`TODO` / `provisional`), Codex and link
commands, clipboard, cuts/notes, **Reminder…** and **Split scene here**.
All three removed commands stay available in **Review mode** (context menu,
bottom bar and shortcuts), the **Story** menu, the command palette, key
bindings, and panel buttons in Findings and Checks.

## 2. Review mode inside the workspace shell

Rename **Reader mode** to **Review mode** everywhere—menus, palette,
the Continuous draft header, the action identifier (`workspace::ReaderMode` → `workspace::ReviewMode`),
the module (`workspace/reader` → `workspace/review_mode`), the manual and
design docs. Keep `"read"` / `"proof"` in command palette search keywords.

Render Review mode inside the center pane area (`render_center`) rather than
replacing the entire window in `Workspace::render`:

- **Sidebars and chrome stay available.** The menu bar, binder, inspector,
  bottom panel and status bar remain visible and toggleable by the reviewer
  just as in edit mode. Focus mode stays independent and hides chrome as usual.
- **Inspector follows the reading position.** Update `inspected()` /
  `inspected_scene()` and `has_details()` so the inspector tracks the scene of
  the active selection, or the top visible scene when nothing is selected.
  **Details**, **Story** and **Scene review** refresh live as the reviewer
  reads and adds marks.
- **Binder navigation.** Clicking an included scene or section in the binder
  jumps to it inside Review mode. Clicking an excluded scene, Codex entry,
  Note or Story view exits Review mode and opens that item, preserving **Back**
  to return to Review mode.
- **Pane-sized layout.** Measure wrapped lines and visible line counts against
  the center pane's actual width and height (`editor_width` and available pane
  height) instead of `window.viewport_size()`.
- **Scoped keyboard handling.** Move Review mode's bare single-key shortcuts
  off window-wide capture so they fire only when the Review pane has focus.
  Typing in the binder filter, inspector fields or bottom search bar works
  without triggering page turns or mark shortcuts. `Escape` exits Review mode
  only when no overlay is open and focus is on the Review pane.

## 3. Scene delimiters and single-scene selections

- **Visible scene delimiters.** Draw a distinct, non-selectable delimiter
  between scenes in Review mode (a subtle hairline rule with the muted scene
  title), even when export templates use blank breaks or omit markers.
- **Clamp selections to one scene.** Constrain mouse drags, Shift+click and
  keyboard selection extension (`Shift+Left` / `Shift+Right`) to the scene
  where selection started, and never across prose and footnotes.
- **Simplify anchoring.** Remove cross-scene anchor splitting and its
  confirmation dialog from `reader/marks.rs`. Every Review mode selection
  resolves to at most one `(Slug, Range<usize>)`, matching the single-scene
  contract of comments, suggestions, highlights and findings.

## 4. Review annotations, context menu and marks toggle

- **Flat Review context menu.** Right-click and the Menu key (`Shift+F10`) in
  Review mode open a flat `NativeMenu`:
  - With a selection: **Copy** · **Add comment…**, **Suggest a replacement…**,
    **Highlight** (or **Remove highlight**) · **New finding from selection…**,
    **Add selection to finding…** · **Edit passage**.
  - Without a selection: **Edit passage** (for the scene under the cursor or
    top of the viewport).
- **Shared workspace commands.** Teach `on_add_comment`, `on_add_suggestion`,
  `on_new_finding` and `on_add_to_finding` to accept the active Review mode
  selection so **Story** menu items, palette commands and key bindings work
  identically inside Review mode.
- **Marks toggle.** Add a **Marks** toggle button in the Review mode toolbar
  (persisted in Review settings, off by default for a clean read). When on,
  render open editorial marks—comments, suggestions, findings, TODO and
  provisional marks, and revision marks—on the compiled prose using the
  editor's visual language. Keep private highlights visible and keep mark
  ranges refreshed whenever annotations or findings change from Review mode,
  the inspector or Project review. Clicking a mark focuses its scene in the
  inspector's **Scene review** tab.

### Shared highlights

Use the same [writer-owned annotation](../file-formats/annotations.md)
in the scene editor, Continuous draft and Review mode. Keep it visible
on a clean page and when **Marks** is off. Highlighting adds no formatting
to prose, changes no style and never appears in a manuscript export.

- **Highlighter** switches on a marker pointer over prose. Drag to preview
  a stroke in the chosen color. Release to save it and clear the selection.
  A click alone leaves no mark. A stroke recolors each highlight it overlaps
  and joins touching highlights of the resulting color. Painting within a
  single highlight of the same color leaves it alone. Holding Shift changes
  the pointer to an eraser. Shift+click erases
  the shortest highlight under the pointer. Keep the tool on for more strokes. Click it again
  or right-click or press `Escape` to stop before leaving Review mode.
- The swatch and **Highlight color…** offer eight presets. Gold is the
  default and uses the Gold swatch (#FFDF75). Remember the pen color for the session. **View › Marks › Highlights**
  controls visibility independently of Clean page and Review mode’s **Marks**.
- **Story › Highlight** uses `Ctrl+H` in Standard and `H` in Review mode.
  With no target it toggles the tool. With selected text it adds a highlight
  or removes an exact match. The draft editor also targets the shortest
  highlight under a lone caret.
- The scene editor records a change as one undo step. Review mode saves
  each change at once and keeps its own undo and redo history across
  scenes, including placement of unplaced highlights. Leaving or
  recompiling the book ends this history. Replay checks the source
  and saved annotation and changes only the affected records.
- **Highlights** lists the passage, color and scene. Right-click a row to
  change its color or remove that highlight, including unplaced highlights.
  Show the same marks
  when the writer returns to editing.

## 5. Streamlined controls and UI polish

Follow the [style guide](../ui/style-guide.md) and GPUI Kit design guides:
theme tokens only (no raw `rgb(...)`), standard 36 px header geometry, clear
disabled states with prerequisite tooltips, and no overlapping overlays.

- **Always-visible toolbars.** Remove `reader.controls`, the **Hide** (`Tab`)
  button, top-edge hover reveal and click-to-toggle chrome. Lay out Review mode
  as a fixed flex column: top toolbar → reading surface → subtle progress bar
  → bottom action bar.
- **Collation rules only (drop status filter).** Remove **All statuses**
  (`STATUSES`, `I` shortcut, `settings.status`). Compile with
  `CollationPlan::default_for` and `Selection::default()` so binder exclusion
  (`excluded = true`) and collation hints alone decide what appears. Update
  excluded-scene notices accordingly. (`Selection.min_status` stays in
  `longhand-core` for Export, Submissions and Book layout.)
- **Contents → Jump to…** Rename **Contents** (`T`) to **Jump to…** and list
  every included division (Part/Act), chapter/special section and **every
  included scene** in reading order with parent context, recording row indices
  for divisions, chapters and scenes in `Content`.
- **Highlights only (drop Bookmarks).** Remove the **Bookmark** button, `B`
  shortcut and `Kind::Bookmark` completely across `longhand-core`,
  `longhand-mcp`, `longhand` (`editor`, `inspector`, Review mode, tests) and
  `docs/design/file-formats/annotations.md`. Rename the **Marks** list to
  **Highlights** (with jump-to and unplaced-highlight repair).
- **Font selector with live previews.** Replace the `sans: bool` toggle with
  `font: Option<String>`. Clicking **Font** opens a searchable selector listing
  `Source Serif 4`, system serif/sans defaults and installed system fonts
  (reusing the cached font list from settings), rendering each entry in its own
  typeface so the reviewer previews fonts before picking.
- **Font size selector.** Replace **A−** and **A+** with a single compact size
  dropdown (e.g. `14`–`40 px` presets showing the active size), keeping `-` and
  `=`/`+` keyboard shortcuts.
- **Fix Margins.** In `pages.rs`, `size * 39.` previously clamped all three
  margin fractions to the same pixel width on wide windows. Replace viewport
  fractions with explicit column measures (**Narrow**, **Medium**, **Wide**,
  e.g. `28`, `36` and `46` × font size, clamped to available pane width minus
  horizontal padding) shown in a labeled dropdown so every option visibly
  changes line length.
- **Paper → Theme.** Replace the 3-step `Paper` button with an independent
  **Theme** selector for the reading surface: *App theme* plus any Longhand,
  bundled or user theme (resolved via `longhand_theme::derive::Resolved` for
  surface, ink, muted text, border and selection colors) without changing the
  rest of the app's theme.
- **Remove Open EPUB externally.** Delete the button, `O` shortcut,
  `external_copy()` and temporary EPUB tracking.
- **Remove Refresh.** Delete the button and `R` shortcut. Entering Review mode
  always saves and compiles fresh. If external disk changes arrive while Review
  mode is open (`workspace/external.rs`), auto-recompile in place while keeping
  the current reading anchor and clearing any stale selection, posting a quiet
  status-bar notice when the book changed.
- **Subtle progress bar.** Remove the project title and percentage readout from
  the top bar. Place a slim 2–3 px progress bar directly above the bottom
  action bar, using subtle theme track/accent tokens and a hover tooltip with
  the percentage and current chapter/scene.
- **Toolbar grouping.**
  - Top bar: left group (`Jump to…`, `Highlights`, `Notes`, `Return`, `Marks`);
    right group (`Pages`/`Scroll`, `Font`, `Size`, `Margins`, `Theme`, `Close`).
  - Bottom bar: paging (`‹`, `›` in Pages mode), passage actions (`Highlighter`,
    `Comment`, `Suggest`, `Finding`, `Edit passage`) disabled with tooltips when
    no passage is selected.

## 6. Touchpoints across the repository

| Area | Files and impact |
|---|---|
| Scene context menu | `crates/longhand/src/editor/context_menu.rs`; update tests in `editor/annotations/tests.rs` and `workspace/tests/panes.rs`. |
| Workspace shell & chrome | `workspace/panes.rs` (render in `render_center`), `workspace/panels.rs` (`has_details`), `workspace/inspector.rs` (track active Review scene), `workspace/open.rs` (binder jump/exit), `app/menu_bar.rs` (keep menu bar visible). |
| Shared annotation/finding commands | `workspace/annotations.rs`, `workspace/findings.rs` (support Review mode selection); `story/findings_view/toolbar.rs` (verify panel-side finding actions for split-pane review). |
| External changes | `workspace/external.rs` (`reader_changed` auto-recompiles in place). |
| Review mode module | Rename `workspace/reader.rs` and `workspace/reader/` to `workspace/review_mode.rs` and `workspace/review_mode/` (`book.rs`, `pages.rs`, `render.rs`, `marks.rs`, `navigation.rs`), plus new focused submodules (`context_menu.rs`, `controls.rs`) to keep every `.rs` file at or under 500 lines. |
| UI state (`ui.toml`) | Replace `Settings` fields directly (`font: Option<String>`, `size`, `margins`, `theme: Option<String>`, `continuous`, `show_marks`, `place`) under `review` keys; drop `status`, `sans` and `paper` with no migration layer. |
| Menus, commands & labels | `menus/table.rs`, `menus/tests.rs`, `commands/tables.rs` (`workspace::ReviewMode`), `manuscript/reading/render.rs`, `workspace/tests/palette.rs`, `wording.rs`, `inspector/annotations.rs`. |
| Core & MCP | `crates/longhand-core/src/{annotation,annotation/record,annotation/cuts,collation,agent/annotations}.rs`, `crates/longhand-mcp/src/{read,write,tests/reading}.rs`: remove `Kind::Bookmark` cleanly (keep `Kind::ReaderHighlight` or rename to `Kind::Highlight` / `Kind::ReviewHighlight`). |
| User manual | `crates/longhand/manual/{planning,writing,story,annotations,keyboard,agents}.md`. |
| Design docs | `docs/design/improvements/{reader-mode,README}.md`, `docs/design/README.md`, `docs/design/ui/{README,menus,views/manuscript}.md`, `docs/design/file-formats/annotations.md`, `docs/design/sections/collation.md`, `docs/design/agents/launch.md`. |

## 7. Implementation order and verification

1. **Context menu & shared selection path.** Prune the three editorial items
   from `SceneEditor::context_menu_groups` and factor a shared verified
   single-scene passage helper for comments, suggestions and findings.
2. **Workspace integration.** Move Review mode into `render_center`, keep menu
   bar/sidebars/status bar active, wire inspector sync, binder clicks, scoped
   key handling and `reader_changed()` auto-recompile.
3. **Book model & selection clamping.** Add visible non-selectable scene
   delimiters, record divisions/chapters/scenes for **Jump to…**, clamp
   selections to a single scene and remove cross-scene split logic, status
   filtering, bookmarks and external EPUB export.
4. **Marks overlay & Review context menu.** Add the **Marks** toggle, render
   editorial marks on Review mode lines and wire the flat Review context menu.
5. **Controls & visual polish.** Remove toolbar hiding, add the font preview
   selector, size selector, fixed margins selector, independent theme selector,
   cleaned-up top/bottom bars and subtle bottom progress bar.
6. **Rename, docs and verification.** Update user-facing names, manual chapters
   and design docs; update existing tests and add coverage for sidebars,
   clamped scene selections, marks toggle, auto-refresh, font/margin/theme
   selectors and both context menus. Finish with `cargo nextest run --profile
   agent`, `cargo xtask lint`, `cargo lint-rs` and headless captures via
   `cargo xtask shot` across light, dark and high-contrast themes at normal and
   narrow widths.
