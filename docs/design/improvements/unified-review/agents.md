# Agent tools

[Specification](README.md) · [Review records](records.md) · [Current MCP design](../../agents/README.md)

## Contract

Use the same core operations as the app. Breaking tool and argument changes
are allowed. Update `tools/list`, dispatch, descriptions, generated project
guidance, server initialization, prompts, examples and tests in one phase.
Do not leave obsolete tool aliases or instructions that mention them.

| Tool | Target contract |
|---|---|
| `project_info`, `list_structure` | Include project default and effective stage by book. In project_info report open comments, suggestions, issues and stale records separately. Include the agent’s own counts. Never imply a full-project language scan occurred. |
| `list_issues` | Replaces `list_findings`. Optional `scene`, `entry`, `kind`, `status` (open default, dismissed, resolved, all). Include all locations, IDs, changed or unplaced state, evidence, uncertainty, replies, linked suggestion keys and dismissal reason. |
| `add_issue` | Replaces `add_finding`. Require `kind`, `summary`, nonempty `locations`. Optional `records`, `evidence` and `uncertain`. Return the saved ID. |
| `update_issue` | Replaces `update_finding`. Require `id`. Allow the author to edit their open issue’s summary, kind, evidence, uncertainty, records, append locations or remove named location IDs. Omitted fields stay unchanged. A lone `withdraw: true` with ID may withdraw only an untouched open issue owned by this agent. |
| `reply_to_issue` | Require `id` and nonblank `body`. Append an attributed reply to any open issue. No decision or mutation of earlier replies. |
| `list_annotations` | Select one scene or entry, or list project-wide. Return targeted comments, replies and text suggestions with IDs, original and current context, slot, key and status. Preserve existing supported link queries. |
| `add_annotation` | Require `kind` and one document target. Use the location contract below for a root. A reply uses `scene` or `entry`, `kind: "comment"`, `reply_to` and `body` without a new anchor. Keep scene link and no-link options intact. |
| `resolve_annotation` | Select one scene or entry and local ID. Preserve ownership checks. Agents may resolve their own comment thread or withdraw their own open text suggestion. |
| `suggest_entry_change` | Require existing `entry`, nonblank `reason` and at least one of `fields`, `name`, `prose`. Optionally supply `issue`. Always records a pending change, including for agent-owned entries. |
| `list_suggestions` | Replaces `list_proposals`. Include both text and record variants. Support `scene`, `entry`, `issue` and `status` (open default, accepted, rejected, all). Return typed key, location, author, reason, task if present, requested change and applicability. |
| Existing upserts and `propose_view` | Keep schema checks, planning preview, dependency and provenance behavior. Report changes that need review as suggestions, returning the same keys as the list. |

All document selectors are mutually exclusive. Preserve additional existing
filters that still apply. The list tools above may overlap for a text
suggestion. Use exactly the same qualified key in both responses. Include
enough location data to invoke the next tool without guessing an ID.

### Inputs

- A location object contains either `scene` plus exact `quote`, or
  `entry` plus `slot` (`entry`, `notes`, `field`). Field requires `key`.
  Entry accepts no quote. Notes requires one. A field quote requires a text
  field. A text quote supports one-based `paragraph` and `occurrence`.
  Allow a location `note` on issues. Use these object fields directly in
  `add_annotation`. Leave the existing link-specific `target` and `field`
  arguments for scene links only.
- Comments need nonblank `body`. Text suggestions require `replacement`
  (empty means deletion) and a quote. For insertion allow `position`
  before or after a nonempty quoted reference. Resolve that to a point and
  retain context. Optional `body` explains the change, `issue` links it.
  Use `suggest_entry_change` for whole fields, including setting a missing
  value. Apply existing field conventions including null for removal.
- Use `add_locations` and `remove_locations` on update. Validate all
  arguments, including nested unknown fields, before writing. Reject
  empty final location sets, stale targets, invalid slots or types, missing
  references, ambiguous quotes and duplicate locations. Report candidates
  using the existing quote locator. Never silently choose the first match.

Example argument objects for `add_issue`, `add_annotation` and
`suggest_entry_change` in a project with custom field `eye_color`.
Use the actual returned issue ID where the example uses `eye-color`.

```json
{
  "kind": "contradiction",
  "summary": "Mara’s eye color differs between Arrival and the Codex.",
  "locations": [
    {"scene": "arrival", "quote": "her blue eyes"},
    {"entry": "mara", "slot": "field", "key": "eye_color"}
  ]
}
```

```json
{
  "kind": "comment",
  "entry": "mara",
  "slot": "notes",
  "quote": "returned to Calder",
  "body": "Was this before the shipwreck?"
}
```

```json
{
  "entry": "mara",
  "fields": {"eye_color": "Blue"},
  "reason": "Both published scenes describe blue eyes.",
  "issue": "eye-color"
}
```

## Permissions and attribution

Derive identity from the MCP client. Never accept an author, path, raw
record file, bypass flag or decision supplied by the client. Agents cannot
accept or reject as the writer, resolve or dismiss issues, change stages,
complete scene reviews, edit manuscript prose, or see or alter private
highlights, unsupported annotations, reminders or cuts. Keep the existing distinction
between direct Codex maintenance and review. Existing upserts may still
create records, maintain agent-owned records and refresh sources under
their established rules. An explicit review command never takes that path.

For automatic upsert suggestions keep same-agent composition on the same
unchanged base. Preserve unknown keys, identity and links. Never replace a
human’s suggestion or silently edit a suggestion the writer has decided.
Keep explicit suggestions independent from automatic upserts. A subsequent
writer decision must detect changes since preview. Do not withdraw a root
that contains someone else’s replies, attached locations or linked work.
Reject with a specific reason and suggest replying instead.

Extend duplicate detection to Codex targets using kind, locations and
observed evidence. Respect dismissed reasons and the content at dismissal.
For broad targets such as an entire entry distinguish separate problems by
normalized summary too. Preserve the existing scene duplicate rules. For
`find_problems` update terms and tools, consult prior decisions and report
issues only. The suggested fix above belongs to a separate explicit request.
A general review’s [stage guidance](stages.md) never overrides a narrower
request, expands its scope or grants writes.

## Code and verification

Update `longhand-core/src/agent/`, `agent.rs`, `generated.rs` and
`defaults/agents.md`. Use `Project::refresh_guidance` and
`sync_manuscript_guidelines`. Preserve hand-authored regions, with inline
instructions for one manuscript and indexed book files under
`editorial/manuscripts/` for several. Remove obsolete generated guidance on
a scope change without deleting user files.

In `longhand-mcp/src` inspect `tools.rs`, `tools/{reading,writing,findings,views}.rs`,
`read/{annotations,codex,overview,manuscript}.rs`, `write.rs`, `findings.rs`,
`prompts.rs` and `server.rs`. Refresh before calls and use `record_write`
for the exact changed paths. Group with existing task commits. Verify agent
task undo against subsequent writer edits and decisions in the same file.
Test the examples through JSON-RPC, tool discovery, stale and spoofed input,
author boundaries, reraising dismissed issues and reloading in a running GUI.
