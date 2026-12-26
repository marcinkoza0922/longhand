# Codex and suggestions

[Specification](README.md) · [Review records](records.md) · [Agent tools](agents.md)

## Leave feedback in context

Use the same three commands in the menu, palette, Review inspector,
Review mode and eligible editor controls. Capture the target when invoking
the command. Include a short target label or excerpt in the form. Moving
focus into a menu or input must not change the target. Revalidate when
submitting. Keep the form and input if the source changes.

| Target | Add comment… | Suggest change… | Report issue… or Add to issue… |
|---|---|---|---|
| Selected text in one scene, including Continuous draft and Review mode | Thread on passage | Replacement or deletion | Link passage |
| Caret in editable prose | Select text first | Insert at caret | Select text first |
| Entry header | Entire entry | Review changes to one or more fields or the Notes body | Link entry |
| Field label or structured control | Entire field | Edit a copy with the field’s normal control | Link field |
| Selected text in entry Notes or text field | Thread on passage | Replacement or deletion | Link passage within slot |

In the Codex sheet add **Review** to the header with a count when nonzero.
It opens the inspector tab with **Add comment…**, **Suggest change…**,
**Report issue…** and **Add to issue…** for the entry. Provide the same
choices on a field’s context menu and through **Review** for the focused
field. Show a small labeled count by a field with open feedback. Activating
it reveals that field’s feedback. A field location also counts toward the
entry, once per item. Give selected prose priority over a focused field,
then the entry. Make the chosen target explicit in the form. A hidden
field remains discoverable through Review. Do not change schema visibility.

In scene drafting keep the compact editorial toolbar and **More** for
secondary feedback commands. Keep the drafting context menu focused as in
[Review mode](../review-mode.md). In the compiled book rename the Issue
actions in the selection toolbar and context menu. Continue to require a
single-scene selection. Use the existing mappings for rendered text and
footnotes. Never synthesize a valid range by concatenating scenes.

### Forms

- **Add comment…** and **Reply…** have a multiline **Comment*** or
  **Reply***. Preserve byline and created time, trim outer whitespace and
  reject blank input on submit.
- **Report issue…** has **Kind*** (default Other), **Summary***, optional
  **Evidence** and **Uncertain**. Start with the invoking location.
  **Add to issue…** picks an open issue by summary, kind and location.
  Reject duplicates. **Add location…** on the issue can pick a scene,
  entry or field, returning to the correct issue after selecting text.
  Allow a location note. Show **Dismiss…** with an optional reason.
- **Suggest change…** shows Current and Proposed. For selected prose,
  prefill the source and allow empty replacement (delete). At an insertion
  require nonempty input. Show optional **Reason** and **Related issue**.
  **Suggest** saves feedback. **Cancel** leaves target and feedback untouched.
  Report a no-op, invalid type or invalid reference next to the control on
  submit. Preserve source whitespace and formatting.
- For a whole entry use a draft copy of the existing field editors, including
  Notes. Show just the changed values on review. Never connect draft inputs
  to autosave. Do not offer an ID, type, provenance or schema change in this
  editor. For a suggested name change leave manuscript occurrences alone.
  Keep the writer’s separate [rename workflow](../codex-renaming.md).
- On the Issues page **More › Report issue…** first picks a target when
  there is no source selection. On an open issue, **Suggest change…** picks
  one linked target and preselects the issue. A problem report never
  requires the reviewer to invent a solution.

## A single decision control

Build one suggestion detail component with a compact presentation for cards
and the inspector. Use the same view model, action IDs, enabled conditions
and write handler in all three places. Always show target, author, reason
when supplied, before/after and the current state. Provide **Accept** and
**Reject**. Keep **Preview** for a view and **Show in Issues** from a
compact card. Use text labels, insertion/deletion signs and word-level
emphasis as well as color. Use **Inserted**, **Removed** and **None** where
blank sides would be ambiguous.

| Change | Preview and application |
|---|---|
| Anchored text | Use source ranges and the existing formatted editor edit and undo path. Preserve returned DOCX identity, insertion context and stricter checks. |
| Field or whole entry | Use the existing serialized base and proposed entry as the input pair. Derive a typed change set from their differences. Preview each touched field with resolved labels and compare Notes as text. Apply the changed values together. |
| Schema, event, fact or thread | Keep the existing record-specific formatter and validation. Resolve the target from its typed ID. Handle event sheets without showing the event twice. |
| Custom view | Preserve preview, evidence checks and existing related selection for compatible planning changes. Unsupported removed manuscript field targets are readable and rejectable only. |

An ordinary single-field suggestion only changes that field. Applying it must
preserve other edits, unknown properties, comments, source metadata and
independent fields changed since submission. Compare typed values, including
missing vs empty. Validate structured fields as a unit. Do not combine
separate reviewers’ suggestions automatically.

## Decision algorithm

1. Route a key and the version displayed to the workspace. Resolve the live
   editor or sheet in either pane, including retained documents. Complete
   pending input and checked saves for involved targets. Use the existing
   save-both flow when necessary. On conflict, failed save or changed
   suggestion, leave the decision pending and show **Review again**.
2. Reload the exact open suggestion and current target. Check the actual
   stored content, permissions and placement. Never use the displayed
   excerpt, a visible row number or a cached file path as write authority.
   Rejection only records a decision. It works when the target is missing.
3. For text, require an unambiguous match to the original expected quote
   or insertion context. For a field or multi-field change, require every
   touched value to match its base and pass current schema checks. Merge
   into the latest document and preserve untouched values. For whole record
   replacements require a matching base. Changed targets show **Original**,
   **Current**, **Suggested** and a chance to create a new suggestion after
   inspecting the source. Disable unsafe acceptance. If already identical,
   allow **Mark as accepted** without rewriting content.
4. Validate the entire operation first, including dependencies, supporting
   scenes, target identity, type and references. Checkpoint record changes
   before writing if History is enabled. Stop if checkpointing fails.
   Recheck against disk immediately before writing. Save via the normal
   domain methods so events, mentions, language dictionaries, provenance,
   staleness and derived facts follow ordinary edits. Feedback alone must
   never change entry provenance. Preserve protected provenance on agent
   changes and use ordinary writer ownership rules for writer edits.
5. For a scene keep the accepted edit and decision together in editor
   undo/redo. For a saved record write the target first, then the decision.
   If the second write fails, report the saved target and pending decision.
   Compare the intended result on retry, including insertion context.
   Never insert twice. If identity cannot be proven, show both versions for
   review. Keep the existing partial-success reports for a multi-record batch.
6. Refresh counts, rows, inline marks, inspector, open or retained editors
   and Progress together. Rejecting leaves other edits and related issues
   intact. **Undo agent task…** stays separate from these decisions.

Exercise each decision from both the page and source. A useful regression
case is two pending suggestions on different fields of the same entry, followed
by a third on an overlapping field. The first two should work in either order.
The third must show a conflict when its base no longer matches.
