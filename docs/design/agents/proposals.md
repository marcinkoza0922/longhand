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
- **Accept** checks changed values against the original Codex sheet and
  applies them together, keeping unrelated edits. Whole records require
  a matching base. The app checkpoints before writing. A conflict or a
  failed checkpoint leaves the proposal pending. **Reject** works even
  when the target is missing. Both decisions set `status` and `decided_at`
  in the same file. See [Review records](../improvements/unified-review/records.md).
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
Planning decisions stay in `suggestions/`. The server exposes no tool
for accepting changes.
