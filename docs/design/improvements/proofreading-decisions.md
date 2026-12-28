# Ignore one proofreading issue

Implementation plan · [Language tools](../editor/language-tools.md) · [Automatic checks](unified-review/checks.md) · [Review inspector](review-inspector.md)

A writer deliberately spells the second of three occurrences of “Velaborg” that
way. **Ignore here** removes just that underline. Reopening the novel keeps
the decision. Removing the word retires it. Typing it again gets a fresh check.

## Actions and scope

Use the following labels and hover tooltips. Keep the explanations available
to keyboard users through command or picker details.

| Action | Applies to | Tooltip |
|---|---|---|
| Ignore here | Any individual Harper issue | Hide this issue only here until you change or remove the marked text. |
| Add to dictionary | Spelling | Accept this spelling throughout the project without creating a Codex entry. |
| Add to language lexicon… | Spelling when Languages is visible | Open a new Language entry in the Codex. Save it to record this word and accept its spelling throughout the project. |
| Ignore in this project | Existing non-spelling rule action | Ignore this rule wherever the same wording appears in this project. |

Keep the existing dictionary, disabled rules and `language.ignored` settings
and key bindings intact. Make the existing command's project scope explicit.
Do not automatically convert old project decisions to individual ones.

## 1. Persist the writer’s decision

Start in `crates/longhand-core/src/annotation/`, [Annotations](../file-formats/annotations.md)
and [typed locations](unified-review/records.md#locations). Reuse the existing
anchor and edit tracking code. Add a distinct persisted record for an ignored
occurrence, with stable identity, owning document, text slot, Harper rule,
diagnostic kind and the exact marked quote, prefix, suffix and byte hint.
Use the diagnostic range even when a suggested replacement covers another range.
A source revision validates a click but cannot identify a decision across edits.

- Use the scene and entry annotation files where supported. Trace Notes and
  typed notes through their editor events and save paths. Provide equivalent
  project storage for any checked source without an annotation file. Check
  format compatibility, round trips, archive, history and merge handling.
  Persist only explicit decisions. Keep them out of feedback, orphan lists,
  agent review, manuscript exports, gutter marks and ordinary annotation counts.
- Make repeat clicks idempotent. Validate document, slot, live revision,
  range, rule, kind and exact text before acting. Reject stale actions and
  refresh. On write failure keep the issue visible and report the error.
- Shift ranges through edits before the passage. Keep unaffected occurrences
  across unrelated edits. Retire a decision when its marked text is replaced
  or deleted, including a change to the spelling at a word boundary. Never
  search for another copy after a known deletion. Carry intact ranges through
  scene splits and merges. Copies start clean. Include the decision in undo
  and redo of the associated edit where the edit history is available.
- Delete records with their field or document. Clean up on normal saves and
  confirmed external changes, including removal of the last record. For
  external edits without an edit history, require unambiguous contextual
  evidence. A byte hint or a lone matching word elsewhere is insufficient.
  Prefer showing the warning again when identity is uncertain. Never prune
  on a failed read, an incomplete scan or a rule temporarily returning no lint.

**Test first** with identical adjacent words, repeated paragraphs, different
rules on one range, separate fields and documents, Unicode punctuation,
insertions at both edges, partial deletion, delete and retype at the same
offset, undo, redo, reopen, external changes, split, merge and source deletion.
Inspect saved files to confirm deleted decisions are actually gone.

## 2. Apply decisions consistently

Paths below are relative to `crates/longhand/src/`. Use one matching function
on source-relative diagnostics after Harper’s paragraph cache has produced
document ranges. Keep raw results available to restore an issue. Filter before
navigation, summaries, counts and suggestion folding. Never suppress a saved
suggestion or comment. Preserve the existing linked suggestion workflow.

1. Wire the editor in `editor/diagnostics/`, `editor/context_menu.rs`,
   `editor/lacks.rs` and the command tables. Add a bindable **Ignore here**
   command, a hover action, a context menu item and a choice in **Fix spelling
   or grammar issue**. Include diagnostics without fixes. Never auto-apply
   an ignore when it is the only choice. With a fix and an ignore, show both.
2. Pass the validated occurrence through editor and sheet events, including
   Continuous draft, Notes and Codex fields. In `story/issues_view/checks.rs`
   add a distinct action for Review and Issues. Extend the validation in
   `workspace/review/checks/actions.rs`. Recheck stale picker selections,
   respect read-only sources and preserve focus and the writer’s place.
3. Update the affected slot in every open pane and the workspace check cache.
   Apply current decisions when background results arrive. Verify underlines,
   F8 and Shift+F8, status counts, Review, Issues and Progress agree immediately,
   including unopened sources and unsaved edits. Avoid rebuilding Harper.
4. Offer immediate **Undo** and a **Show ignored issues** toggle in Review
   with **Stop ignoring** on individual matches. Default to hidden. Exclude
   ignored rows from outstanding counts even when shown. Restore only issues
   the current checker still reports.

## 3. Open a new Language entry

The current `workspace/lexicon/quick_add.rs` counts entries with any Lexicon
field and picks or appends to an existing entry. Replace that proofreading
route. Keep ordinary editing of existing lexicons available on their sheets.

- Share the unfiltered visibility test from `binder.rs` (`codex_type_item`)
  for the built-in `language` type. It must exist and have an entry in its
  subtree, **Show empty types** enabled, or its own
  `is_shown_when_empty` setting enabled. Require a usable Lexicon field on
  the new Language form. Ignore temporary binder search, tab selection,
  scrolling and collapse state. A Lexicon field on another type cannot
  enable this action.
- Replace the `has_languages` checks in open editors, reading, check refresh
  and Review rows with this shared capability. Update on visibility toggles,
  schema changes, creation, deletion and external refresh. Hide unavailable
  actions in cards, menus, pickers, Review and Issues. Gate command
  availability and revalidate on dispatch, including saved shortcuts.
- For zero, one or many existing languages, jump directly to an editable
  **New Language** form. Use the normal Codex creation UI and field controls
  in `workspace/create.rs`, `sheet/lexicon.rs` and `workspace/lexicon.rs`.
  Start with a blank focused **Name*** and an editable Lexicon row containing
  the exact flagged term. The writer names the language and fills in details.
  A word such as “Velaborg” is the term, never the assumed language name.
- Stage the form before calling `create_entity`, which currently writes
  immediately. Validate required fields on submission. Save the entry and
  lexicon together, open the resulting sheet and use the normal Codex refresh
  and checker invalidation. Preserve the return location. Cancel restores
  the source unchanged. Failed saves retain the draft for retry. Neither
  path may leave an empty entry, dictionary addition or ignored issue.

**Verify** a default empty Codex, both ways to show an empty type, a populated
subtype, unrelated Lexicon fields, removal of the last Language, changes while
a card is open, keyboard invocation, cancel, invalid input, failed save and
successful save after editing the proposed term. Confirm existing entries
remain unchanged and only saved terms affect spelling.

## 4. Align Review actions

In `inspector/review/detail.rs` and the shared `story/issues_view/checks.rs`,
give Review a consistent action area. Keep the wider Issues layout independent.

- Stack full-width replacement buttons, then full-width **Ignore here**,
  then applicable project and Codex actions. Use matching heights, centred
  labels, common edges, small uniform gaps and a larger gap between groups.
- Put **Show in Issues** and **Jump to** in equal columns spanning the same
  width. Stack at narrow widths before labels clip. A lone button fills the
  row. Reuse this alignment on other Review items with equivalent actions.
- Keep the hover card compact. Wrap replacements together and place decisions
  on a separate row. Preserve visible focus, shortcut hints, disabled states
  and logical tab order. Avoid empty rows when actions are absent.

## Completion checks

Extend Rust tests in `editor/diagnostics/tests.rs`, `workspace/tests/diagnostics.rs`,
`workspace/tests/empty_types.rs` and the Review and Issues suites. Include a
late scan after ignoring, a stale click after editing and a no-fix grammar
card. Check button bounds at narrow and normal inspector widths. Inspect
headless renders with `cargo xtask shot` for long replacements, optional
actions, spelling, grammar and other Review items.

Update the linked design documents, [Codex](../sections/codex.md), the
[Language plan](editorial-cleanup-and-languages/language-codex.md) and the
in-app manual chapters `annotations.md` and `codex.md` with the implementation.
Run `cargo nextest run --profile agent`, `cargo xtask lint` and `cargo lint-rs`.
