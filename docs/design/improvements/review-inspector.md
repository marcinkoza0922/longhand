# A quieter Review inspector

**Implemented · baseline `c1674eda`**

Implement all four steps in order. Follow [AGENTS.md](../../../AGENTS.md),
the [style guide](../ui/style-guide.md), [audit](../ui/style-audit.md)
and [shared vocabulary](../ui/README.md#one-word-per-thing). Paths below
are relative to `crates/longhand/src/` unless stated otherwise. Read the
linked design parts as you reach each step. Keep each step buildable and
run its focused tests before continuing.

## What the writer sees

Review follows the active scene or Codex entry. A writer can scan open
feedback, jump to a passage, reply or decide, then move on. Creation
starts at the source. Keep the project-wide **Issues** layout, filters,
sort order and creation commands. Step 1 changes proofreading everywhere.
No project format, MCP, settings or manuscript stage changes.

Example scene at rest, with icons omitted here for clarity.

```text
[Changed since review]
[Mark scene reviewed]   Next scene →

⌄ Comments                         2
  “She turned toward the door…”
  Would she know this yet?
  Mira · 2 replies

  “The winter had been long…”
  Consider shortening this.
  You

› Suggestions                      4
› Issues                           2
› Spelling                         7
› Grammar                          3
› Unplaced                         1
› Resolved                         8
```

## 1. Remove automatic check conversion

Read [Automatic checks](unified-review/checks.md). A live check offers
its named direct fixes and applicable **Ignore**, **Add to dictionary**
and **Add to language lexicon…** actions. A result without fixes still
explains the problem. Never turn a check into a saved suggestion, even
in Suggesting mode. Preserve existing edit restrictions and checked
direct fixes. Do not add a bulk apply action.

1. In `story/issues_view/checks.rs` remove **Suggest this change**,
   **Turn into suggestions**, the first-fix explanation and
   `Proofread::{Suggest,Batch}`. Keep the shared renderer for both views.
   Remove the corresponding arms and `suggest_checks` in
   `workspace/review/checks/actions.rs`. Keep validation of the displayed
   fix, its own range, revision, source, undo and refresh.
2. Remove `Row::fixable` in `story/issues_view/model.rs`, initialization
   in `workspace/review/feedback.rs` and the associated count work in
   `workspace/review/checks/sources.rs`. Preserve scan progress, local
   diagnostic counts, linked checks and background result caching.
3. Remove `scene_editor::TurnDiagnosticsIntoSuggestions` from
   `commands/tables.rs`, `editor/lacks.rs`, `editor/diagnostics.rs` and
   `editor/diagnostics/commands.rs`, including registration, handler and
   conversion-only helpers. Search all targets for references. Remove
   the unused `Project::suggest_fixes` in
   `crates/longhand-core/src/project/feedback/operations.rs` once callers
   are gone. Leave ordinary suggestion creation and author handling intact.
4. Preserve saved Harper suggestions. Keep exact matching and
   **Review suggestion** for a linked result in filtered Issues.
   In mixed lists and Review count it once under Suggestions. Rejecting
   it restores a still-valid check. Do not rewrite existing records.

**Verify** in `editor/diagnostics/tests.rs` and
`workspace/tests/diagnostics.rs`. Replace tests that invoke conversion
with a saved suggestion fixture using the ordinary annotation APIs.
Test identical words at different offsets, acceptance, rejection,
undo, stale fixes, and a Codex text field. Assert the command is absent
from the palette and direct fixes leave no new suggestion after reopening.

## 2. Move creation to the document

Follow the [target table](unified-review/suggestions.md#leave-feedback-in-context).
Keep Story menu, palette, key bindings, toolbar and Editing mode’s **More**.

- In `editor/context_menu.rs` reuse the actions from
  `editor/toolbar/editorial.rs`. In Suggesting mode group **Add comment…**
  (`AddComment`), **Suggest change…** (`AddSuggestion`), **Report issue…**
  (`NewFinding`) and **Add to issue…** (`AddToFinding`) in that order.
  Move the existing comment item into the group, avoiding duplicates.
  Keep Editing mode’s current context menu.
- Use `editor/selection.rs` and existing command eligibility. Show
  applicable actions only. A word at the caret supports a comment,
  editable insertion supports a suggestion, and passage issues require
  a selection in one scene. Preserve the active pane and selected range
  through right-click, menu focus, form and cancellation. Revalidate on
  submit. Respect Reading mode, write restrictions and Continuous draft.
- In `inspector/subjects.rs` remove `feedback_actions` and both call sites.
  Trace `InspectorEvent::Feedback` and remove unused wiring. Keep replies,
  decisions, navigation and placing lost passages. Keep Codex header and
  field Review buttons as navigation, field scope and **Show all**.
  Verify entry creation through Story and field creation through
  `sheet/review.rs` context menus, including fields with zero feedback.
  Keep `EntitySheetEvent::Feedback` and `workspace/review/source.rs`.

**Verify** by replacing the removed selector in
`app/menu_bar/tests/selection.rs` with a real source action. Retain the
selection regression assertion. Exercise all four context actions,
caret, cross-scene selection, cancellation and Editing mode. Check
`workspace/tests/codex/feedback.rs` for entry, field and Notes targets.
Assert neither inspector shows creation buttons, even when empty.

## 3. Group existing items once

Read [Issues navigation](unified-review/issues-page.md). Extract a small
typed grouping module under `inspector/`. Keep the classification pure and
unit-test it before changing presentation. Use one ordered set of groups
for scenes and entries. Avoid rebuilding the project review index in render.

- Trace `render_scene_review_tab` and `feedback_rows` in
  `inspector/subjects.rs`, the entry branch in `inspector/render.rs`,
  `inspector/annotations.rs`, `inspector/finding.rs` and
  `workspace/review/feedback.rs`. Scene annotations include unsaved edits.
  Preserve their live ranges and the scene finding passage controls.
  Merge with saved rows by typed `ReviewKey`. Prefer live scene data for
  matching keys. Preserve the existing suppression of duplicate scene
  rows. Entries still need their Issue rows.
- Filter by current document and optional field before grouping. Ignore
  Issues page filters. Count parent items once, including multi-passage
  issues. Replies belong to their parent. Sort by first local passage,
  then stable source order for ties and items without ranges. In entries
  keep field order and sort by offset within a field.
- Classify closed feedback first, then open items with lost local
  anchors, then ordinary open kinds. Preserve actual decision labels
  inside Resolved, including Accepted, Rejected and Dismissed. Changed
  text alone does not mean Unplaced. Keep missing-source warnings and
  recovery controls. Classify diagnostics by diagnostic kind before
  using the saved feedback kind. Keep stale records distinct.

| Order and label | Icon cue | Theme color | Initially |
|---|---|---|---|
| Comments | Message | Blue | Open |
| Suggestions | Pencil | Purple | Open |
| Issues | Flag or existing issue icon | Orange | Open |
| Spelling | Spell check | Red | Folded |
| Grammar | Text check | Teal | Folded |
| Unplaced | Broken link | Amber | Open |
| Resolved | Circle check | Muted | Folded |

Keep existing TODO and provisional marks in their own **Draft marks**
fold after Issues. Retain applicable **Stale records**
and **Scene cuts** before Resolved, with existing actions and muted
history icons. Keep open lost annotations placeable, including link
overrides. Do not expose unrelated hidden annotation types.

**Verify** with a mixed fixture. Assert exact order, counts, linked
check suppression, a reply, two passages on one issue, unsaved movement,
lost and closed anchors, record suggestions, field filtering and stable
ordering after refresh. Test that every existing item remains reachable.

## 4. Render and navigate

- Keep the scene status above the folds, including when there are no
  items. Render `ReviewState` as a compact tinted pill with icon and text.
  Use neutral circle for **Pending**, green check for **Reviewed** and
  amber history for **Changed since review**. Preserve current action
  availability and dispatch. Shorten panel labels to **Reopen review**
  and **Next scene** with an arrow and full command tooltips. Keep
  **Mark scene reviewed**. Allow wrapping. Entry Review has no scene status.
- Extend the section controls in `inspector/tabs.rs` and
  `inspector/render.rs`. Each nonempty header has a chevron, small
  tinted icon badge, foreground label and trailing count. Make the
  whole header toggle independently. Use existing semantic theme tokens
  and GPUI Kit icons, matching editor marks where available. Avoid
  hardcoded colors, tinted row backgrounds and repeated category badges.
- Keep fold choices per inspector for the session across refreshes,
  tab changes and document switches. Hide empty groups without losing
  preferences. Show **No open items** when appropriate, keeping history
  reachable. Show loading, incomplete scan or error states honestly.
- Start rows compact. Show a single-line excerpt when available, up to
  two lines of feedback or proposed change, and muted author and reply
  count when relevant. Omit missing metadata. For diagnostics show the
  flagged text and explanation. Expand in place for full text, evidence,
  comparison, thread and applicable actions. See [Suggestion previews](suggestion-previews.md).
  Reuse existing handlers. Preserve
  jump, **Show in Issues**, reattachment, decision and destructive
  confirmation paths. A nested action must not toggle its row.
- Track expanded detail by document and stable item key, never row index.
  Opening another detail closes the previous one. Clear stale detail on
  removal or source switch. A mark click or explicit reveal opens Review,
  expands the destination fold and row, and scrolls it into view once.
  Trace `workspace/review/decisions.rs` and `inspector/tabs.rs`. Preserve
  editor selection and focus. Refresh must not steal focus or scroll.
  Support keyboard activation, visible focus and accessible names.

**Verify** with GPUI tests for independent toggles, state retention,
mark reveal into a folded group, keyboard access, disappearing final row,
focus after decisions and changing documents. Inspect headless captures
using `cargo xtask shot --help` and the [audit commands](../ui/style-audit.md#reproduce-the-review).
Check narrow and normal widths, light and dark themes, all three statuses,
a long reply, many checks, an empty scene and a filtered entry. Add a Rust
fixture if needed. Check clipping, contrast and reachable actions.

## Completion

Update `crates/longhand/manual/annotations.md` including the old conversion
section and combined fold, then check `structure.md`, `story.md` and
`codex.md` for affected instructions and links. Explain how to find
feedback actions, review saved suggestions and apply fixes. Mark this
plan implemented only after verification. Run from the repository root.

```sh
cargo xtask lint
cargo lint-rs
cargo nextest run --profile agent
git diff --check
```

Report test results, capture paths and any remaining limitations.

Review stacks proofreading actions below the result. After the review groups, the **Show ignored issues** checkbox reveals current matches with **Stop ignoring**. These rows are outside the outstanding count.
