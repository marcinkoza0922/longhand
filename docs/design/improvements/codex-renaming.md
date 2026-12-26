# Updating the manuscript from the Codex (milestone 38, redesigned)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

When the writer edits a Codex entry and clicks **Save** (or presses `Ctrl+S`
/ `Ctrl+E`, renames an entry in the binder, or accepts an agent proposal that
modifies a Codex entry), Longhand diffs the pre-edit snapshot against the
draft entry before writing it to disk. If any altered data has linked
occurrences in the manuscript — whether automatic name/alias links or manual
field-level links such as `born` — the **Update manuscript** dialog opens
first. Dismissing the dialog with **×** or `Escape` returns to editing
without saving or making other changes. If no manuscript occurrences are
affected, **Save** writes the entry and returns cleanly to View mode with no
interruption. Keep **Change ID** separate.

The old bottom rename bar (`rename-offer`) and **Story › Review Mentions…**
command are removed.

## Decide which occurrences qualify

Capture the entry's `EntityMeta` and active `Linker` when entering Edit mode
(Codex entries are never autosaved while editing) or right before a binder
rename or accepted proposal.

- **Field-level diffs:** Track changes to `first_name`, `last_name`, `name`,
  renamed or removed `aliases`, and any other Codex field with manual links
  (dates, text, quantities, enums, references, etc.). Adding or reordering
  aliases alone needs no review.
- **Composed full names:** Because full names like "Michael Reinford" decompose
  into adjacent `first_name` + `last_name` mentions, editing only `first_name`
  updates `"Michael"` everywhere while leaving `"Reinford"` untouched. When
  both `first_name` and `last_name` change on the same full name, adjacent
  hits merge into a single clean occurrence (`"Mara Calder" → "Marina Kader"`).
- **Structured fields:** Date replacements match whether the prose omitted the
  year (`"April 10" → "June 3"` vs `"3 June 1990"`). Any occurrence's
  replacement text can be edited inline (`E`) in the dialog before applying.
- **Timed changes:** Skip scenes where an active time-spanned change keeps the
  effective field value unchanged.
- **Safety:** Respect manual links, links to other entries and **Don’t link
  here**. Skip ambiguous names. A general entry link (`field: None`) with
  different wording, such as `"the captain"`, stays untouched.
- **Formatting and scope:** Keep possessives, capitalization, punctuation and
  inline draft runs around each occurrence. Group results by book and scene,
  with unplaced scenes separate. Start with the active book selected (for
  occurrences with a proposed replacement) and provide a **Select all / Select
  none** toggle (`A`).

## Review and apply

Check or uncheck individual occurrences, a scene, a book, a changed field, or
all occurrences at once. Recheck the entry, prose and overrides on disk before
making a change; flag any stale scene and offer **Review again** (`R`). Apply
selected updates in one History checkpoint with one undo step per open scene,
reusing [Replace all](../editor/find-replace.md#replace). Leave notes, other
entries, proposals and saved cuts alone. Offer **Find in project** (`F`) for
unlinked uses. Choosing **Skip** leaves the manuscript untouched; any manual
field link left out of sync shows a drift notice and **Update** button on hover.
