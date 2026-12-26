# Proposals

When an agent changes a `human` or `confirmed` record, the change is stored as
a proposal. The writer reviews it as a diff in the **Project review** tab and accepts
or rejects it. Manuscript suggestions show up both in the editor and in the
same panel.

**In the app** (milestone 5):

- A proposal is a file, `suggestions/<id>.toml` (files are canonical, and
  proposals are versioned like everything else):

  ```toml
  id = "p-3fa2"
  author = "agent:claude"
  created = "2026-12-14T10:02:00Z"
  task = "Codex pass over chapter 3"          # optional: the task it was made in
  note = "Her eyes are grey in scene 12."     # the agent's reason, shown in Project review
  target = { kind = "entity", id = "mara-voss" }   # kind: entity | entity-type
  path = "codex/characters/mara-voss.md"
  base = '''…the file as it was when proposed…'''
  proposed = '''…the whole file as the agent wants it…'''
  ```

- Proposals are only for records that exist and are `human` or `confirmed`
  (entities) or for existing entity types, which are always the writer's
  templates. Creating a record never needs one. An agent has at most one
  open proposal per record: proposing again replaces it.
- **Accept** writes `proposed` over the file (through the same checks as a
  save from the app: the id and type can't change) and deletes the
  proposal; **Reject** deletes it. The record keeps its provenance. If the
  file no longer matches `base`, Project review says so, diffs against the current
  file, and Accept asks first. Either way the app commits before it
  writes, so what is replaced is in the history, and accepts nothing if
  the commit fails. A proposal whose record is gone can only be rejected.
- The diff shows changed fields one per row and the prose line by line,
  with word-level highlights inside changed lines.
- Below 620 px of panel width, show a full-width comparison with
  **Back to list** (Backspace). Clicking a row or pressing Enter in
  the list shows its details. Up and Down move between items in either
  layout.

## Planning changes

[Field and view proposals](../improvements/agent-views.md) can also
create records. The target identifies a field by target and key, a
field value by target, item ID and key, or a view by ID. Each assessment
has its own proposal. A blank base represents a missing answer. A field
value is a JSON scalar, list or date object. The file never contains a
replacement copy of a manuscript scene. Field definitions and views use
TOML. The review data retains the schema, named dependencies, book,
reading, quotes and hashes of supporting scenes.

Project review checks the complete selection on a private snapshot before
checkpointing. It applies fields before values and views, stopping at
the first error. A changed supporting scene requires fresh evidence.
Accepted values retain the proposal under `assessments/` for inspection
and whole-project History. Rejecting a proposal deletes only its pending
file. The server exposes no tool for accepting changes.
