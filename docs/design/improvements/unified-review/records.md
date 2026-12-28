# Review records

[Specification](README.md) · [Decision rules](suggestions.md) · [Format transition](implementation.md)

## Ownership and identity

Keep canonical data in project files. Build a single typed projection for
browsing. Keep existing text movement, schema validation and record preview
code behind it. Never persist a second copy of the Issues list.

Use a `ReviewKey` enum with a distinct variant for each row identity below.
Use the same key for UI selection, actions and refresh. The names in the
key column illustrate tuples. Avoid splitting arbitrary paths or rendered
labels to recover identity.

| Source | Key | Canonical location |
|---|---|---|
| Scene comment or text suggestion | Scene, scene slug, root annotation ID | `annotations/<scene>.jsonl` |
| Entry comment or text suggestion | Entry, entry slug, root annotation ID | `entry-annotations/<entry>.jsonl` |
| Issue | Issue, issue slug | `issues/<id>.toml` |
| Suggested field, entry or other record change | Record, suggestion ID | `suggestions/<id>.toml` |
| Language check | Document, text slot, rule, range and source revision | Memory only |
| Stale record | Stale, typed record reference | Derived from existing source hashes |
| Previous edit | Scene, scene slug, revision annotation ID | Existing annotation until decided |

A root produces one row. Replies and locations belong in detail. Group both
suggestion representations under **Suggestions** and use a single decision
interface. Keep record ID allocation collision-free across open and closed
files. Preserve annotation IDs within their file. The same bare ID in two
scenes or in a scene and an entry must be safe.

In `longhand-core`, add a `review` module for shared target, key, summary,
query, status and validation types. Expose operations through `Project`.
A summary carries the key, type, outcome, actor, creation and decision
times, title, excerpt, locations, availability and relevant flags. Resolve
large comparisons on selection. Return permitted actions from the same
policy used by write handlers. Revalidate permissions and revision on
execution. The UI can overlay unsaved values, the MCP server sees saved data.

## Locations

Use explicit target variants. Every new location has a stable ID unique
within its root. For scene issues keep the current `passages` array and
the existing passage movement algorithm. Extend the issue record with
`entries` for Codex locations. Keep existing `records` references for
additional context such as a thread. Deduplicate equivalent links.

| Target | Identity and validation |
|---|---|
| Scene passage | Scene slug and existing text anchor. A zero-width insertion is allowed for a suggestion. |
| Entry | Entry slug independent of type, name and directory. |
| Field | Entry slug and stable schema key. Resolve inherited fields through the current type. A missing value differs from a removed definition. |
| Entry text | Entry slug, slot (`notes` for the Markdown body or `field` plus key for text including summary), and anchor within that slot. |

Keep **name** addressable as a field. Structured controls such as Appearance,
aliases, references, dates, lists and Lexicon target the complete typed
field. Where a row lacks durable identity, include a human-readable excerpt
and compare the full field. Never address a value by row number. Disallow
targets on secrets, paths, provenance, source hashes or internal metadata.

For example, one issue file can contain both kinds of location.

```toml
id = "eye-color"
kind = "contradiction"
summary = "Mara’s eyes are blue in the scene and green in the Codex."
author = "human"
created = "2026-12-26T12:00:00Z"
status = "open"

[[passages]]
id = "loc-a"
scene = "arrival"
quote = "her blue eyes"
found = "her blue eyes"
hint = 0

[[entries]]
id = "loc-b"
entry = "mara"
slot = "field"
key = "eye_color"
observed = '"Green"'
```

Here `eye_color` is a custom text field. For a whole field, `observed`
holds a serialized JSON value or an explicit absent marker (`absent = true`).
For a whole entry store a deterministic digest of its reviewable content,
excluding provenance and bookkeeping. Text locations use the existing
`Anchor` and original quote. Preserve the original evidence when the live
anchor moves. An issue needs at least one scene passage or entry location.
Apply the rule in parsing, creation, editing, merging, MCP and display.
Support zero scene passages everywhere. Preserve the six issue kinds,
400-character summary limit, evidence, uncertainty, author, reason and dates.

## Feedback and outcomes

- Scene annotations retain the existing [record format](../../file-formats/annotations.md).
  Add an optional immutable `expected` anchor to text suggestions. Retain
  original returned-draft metadata and the optional `issue` slug on any
  linked suggestion. Set `decided_at` on new decisions. Continue reading
  stored `applied` as the outcome labeled **Accepted**.
- Entry annotations reuse comment, reply and suggestion fields. Each root
  has a `slot` and optional `key` as above. A whole-entry or whole-field
  comment has no anchor, which is valid. Text suggestions always have an
  anchor, expected anchor and replacement. Partition placement by slot
  before invoking the shared anchor code. A reply inherits its root’s
  location and takes no independent slot or anchor.
- Both annotation files use JSON Lines with one object per line. Keep
  unknown keys, unknown kinds and bad lines intact. Report problems.
  Never let the entry store enable unrelated scene annotation kinds.
- Each issue owns its discussion as `[[replies]]` with ID, author, created
  and body. Thread replies on a comment continue using `reply_to` at the
  root. **Resolve** closes the thread. **Reopen** restores it. Require an
  open thread to reply. Keep closed discussions readable.
- A suggestion stores at most one optional issue slug. Build reverse links
  by lookup. Several alternatives may link to one issue. Link or unlink
  on the suggestion only. A deleted issue leaves the suggestion usable
  with **Remove link**. Reserve referenced IDs against accidental reuse.
- Extend the current record change file with optional `issue`, `status`
  (absent means open, then accepted or rejected) and `decided_at`.
  Keep the exact base, requested change, task, reason and author. Write
  the decision in place. Replace the current accept-then-delete and
  reject-by-deletion paths, including planning changes. Pending lists,
  previews, same-agent updates and counts must explicitly select open
  records. Never overwrite a closed decision.
- Issue outcomes are resolved or dismissed. Only dismissal can carry a
  reason. Reopening clears the current decision. Editing a location or
  accepting a linked suggestion leaves the issue open until the writer
  decides. Rejecting a suggestion leaves the underlying text and fields
  untouched. Show the original outcome in Closed, with no repeat Accept.

## Movement, deletion and refresh

1. Resolve from current editor text when available. Keep UTF-8 boundaries
   in the actual source passed to the editor. Never use display indexes or
   offsets into serialized HTML or YAML. On external edits reattach within
   the same target using the existing quote and context rules. Mark
   uncertain or missing text **Unplaced**. Show **Changed since reported**
   using original evidence. Neither state counts as closed.
2. Show unavailable and hidden targets in detail, including the last known
   label and quote. **Place at selection** repairs a text location after
   confirmation. Changing a suggestion’s expected value requires creating
   a fresh suggestion. Never redirect the old change by matching a name.
3. Follow explicit ID changes through sidecars, issue locations, record
   targets, references and review logs. Validate destination collisions
   first. A type change rechecks field definitions. Preserve the original
   diff if the record no longer fits. During [split and merge](../../editor/split-and-merge.md)
   keep replies with roots and resolve ID collisions. Do not apply a
   suggestion split across both scenes to a truncated range.
4. Follow existing source deletion confirmation and History rules. Include
   affected feedback counts. Keep multi-source issues and record suggestions
   with missing targets visible. Retain entry sidecars as unplaced on
   deletion and reserve their IDs. Guard against reusing a missing ID
   for unrelated material. Recover on explicit restoration. External
   deletion must never trigger cascading deletion of review files.
5. Extend project open, saved snapshots, `Project::refresh`, disk cache,
   merge validation, History, task undo and archive tests for the new paths.
   Reattach after both scenes and entries load. Merge disjoint replies by ID.
   For competing edits to the same record surface the conflict and retain
   unsaved input. Use checked paths, checked writes and atomic replacement.
   Preserve the last known good data on read errors, flag it and block
   mutations until refreshed. See [conflicts](../../agents/conflicts.md).

Ignored occurrences use the owning document and text slot with an exact diagnostic anchor. The source revision validates actions at click time.
