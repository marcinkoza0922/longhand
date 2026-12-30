# Agents

These rules govern Longhand's launcher, generated instructions and MCP
server. An external program with independent filesystem access can bypass
MCP and may transmit text to its provider.

## Project setup and launch

### AGENT-001

On project creation and normal open, Longhand MUST prepare
`AGENTS.md`, create a missing `CLAUDE.md` containing `@AGENTS.md`, and add
a missing `longhand` server running `longhand mcp` to `.mcp.json`. It MUST
keep existing server entries and writer files, skip unchanged writes and
report generation problems without preventing access to the novel.

### AGENT-002

Guidance refresh MUST replace only the region delimited by
`<!-- longhand:begin -->` and `<!-- longhand:end -->`, preserving outside
bytes. With neither marker it MUST append the block. With a missing,
reversed or duplicated marker it MUST leave the file alone and report why.

### AGENT-003

Refresh MUST render effective style, agent instructions and
explicit stage guidance inline for zero or one manuscript. With several,
it MUST index nonempty guidance in `editorial/manuscripts/<id>.md`. It
MUST update and prune only files bearing the generation marker and report
a conflicting writer file. Instructions MUST direct agents to verify the
folder via `project_info`, use MCP, respect the requested scope and treat
Notes as noncanonical. Guidance MUST NOT grant permissions.

### AGENT-004

**Open agent** MUST use the device default or show a chooser
on first use. **Choose agent** MUST allow a one-off choice. Cancel MUST
leave setup and preferences untouched. **Set up only** MUST work without
a runnable client and MUST NOT launch or change the default.

### AGENT-005

Setup MUST preview project-local changes, keep customized
skills and settings, and recheck the project identity, preferences and
plan before applying. It MUST reject linked setup paths, malformed
configuration, ambiguous OpenCode files and changes to planned inputs.
Setup MUST NOT alter profiles, install clients or enable trust.

| Client | Additional server setup | Skills |
|---|---|---|
| Claude | Uses `.mcp.json` | `.claude/skills/` |
| Codex | `.codex/config.toml` | `.agents/skills/` |
| Antigravity | `.agents/mcp_config.json` | `.agents/skills/` |
| Pi | `.pi/mcp.json` | `.agents/skills/` |
| OpenCode | JSON or JSONC, selected v1 or v2 format | `.agents/skills/` |
| Hermes or portable | Manual configuration | `.agents/skills/` |

### AGENT-006

Setup MUST supply the Codex and continuity skills for the
selected format. **Open** MUST resolve the chosen program and interface
from device settings, save both panes and finish setup before starting.
It MUST pass the project directory as literal data, guard against duplicate
starts, report handoff failures and remember a requested default only
after the initial launch check succeeds. Background setup MUST NOT
launch a client.

## Server and discovery

### AGENT-007

`longhand mcp` MUST serve one project headlessly, using
`--project PATH` when supplied, otherwise the nearest `longhand.toml` at
or above the working directory. It MUST fail startup if the project cannot
be opened. Standard output MUST contain only newline-delimited JSON-RPC
responses. Diagnostics go to standard error.

### AGENT-008

The server MUST echo request IDs, process calls sequentially,
include only responses in a batch reply and ignore blank lines,
notifications and client responses. `initialize` MUST advertise tools and
prompts and return version `2025-06-18` unless the client requests
`2025-03-26` or `2024-11-05`, in which case it MUST echo that version.
`ping` MUST return an empty object.

### AGENT-009

`tools/list` MUST expose names, descriptions, object schemas,
required arguments and access hints. The server MUST distinguish parse
errors (−32700), invalid requests (−32600), unknown methods (−32601) and
invalid call parameters including unknown tool names (−32602). A known
tool MUST report rejected operations as text with `isError` true, including
unknown top-level arguments and missing or null required arguments.

### AGENT-010

Before a known tool call or prompt retrieval, the server MUST
refresh saved project state and refuse access during installation or
pending recovery of a project update. Attribution MUST derive from the
slug of `clientInfo.name`, falling back to `agent`. Feedback MUST use
`agent:<slug>`. Client names identify authors by convention and provide
no authentication.

### AGENT-011

`project_info` MUST return the folder, project identity,
manuscript and Codex counts, progress, task, current guidance, read
problems and separate open comment, suggestion, issue and stale counts
including the client's share. Both overview and `list_structure` MUST give
default and effective manuscript stages. Structure MUST include reading
order, synopses and unplaced documents.

### AGENT-012

`read_document` MUST accept a document ID as `scene` and
return metadata, context, mentions and prose, optionally numbering runs
of nonblank lines from one. The server MUST expose search, mentions,
[Codex](codex.md) types and entries including point-in-time reads,
[story](story.md) timeline, knowledge, threads, staleness, travel
estimates and audits.

### AGENT-013

[Dataset](datasets.md) discovery, description and query
MUST be read-only.
`list_views` MUST expose supported graphics and saved definitions.
`preview_view` MUST evaluate saved data in memory, returning scope,
warnings, samples and a PNG when marks exist. `propose_view` MUST queue
a validated definition for writer review. Both MUST reject unsupported
pending references, including proposals for removed manuscript fields.

## Write authority

### AGENT-014

MCP MUST NOT offer direct changes to manuscript prose,
structure, stage, scene reviews, calendars, settings or the writer's
decisions. Annotation listings MUST exclude private highlights, previous
edits, reminders, cuts and versions. The following rules govern upserts.

| Target | Permitted result of a validated change |
|---|---|
| New entry, event, fact or thread | Create with `agent` provenance |
| Existing `agent` record | Any agent may update directly |
| Existing `human` or `confirmed` record | Queue substantive changes as suggestions |
| New subtype under an existing type | Create directly |
| Existing Codex schema | Queue changes for review |
| Routes, custom units, travel modes and frames | Direct maintenance including deletion |

### AGENT-015

A writer edit to an unreviewed record MUST make it `human`.
**Approve agent item** MUST change an unreviewed record to `confirmed`.
Source refresh alone MUST preserve provenance. A changed or missing
source document MUST make the dependent record stale. **Mark up to date**
MUST check saved sources, refresh hashes and drop missing sources.

### AGENT-016

Entry and story upserts MUST validate supplied fields,
references and times, keep omitted fields, support clearing ordinary
optional values with null and reject an entry type change. Creation
without an ID MUST avoid existing IDs and refuse duplicate names within
the type or titles within the record kind, ignoring case. Supplied entry
prose and timed changes each replace their respective whole value.

### AGENT-017

Supplied source IDs MUST stamp current prose hashes, drop
named deleted sources and preserve unmentioned sources. Unknown IDs
outside the recorded sources MUST fail. Source-only updates MAY apply
directly to protected records. A pending substantive change MUST carry
its proposed hashes until acceptance.

### AGENT-018

Automatic entry and story suggestions MUST compose with
the same author's pending change against an unchanged base and reuse
its ID. Reverting that change to the saved content MUST withdraw it.
`suggest_entry_change` MUST require a reason and an actual change to
an existing entry's name, fields or prose. It MUST reject source or
timed updates and create an independent suggestion on success, even
on an unreviewed record.

### AGENT-019

[Feedback](review.md) tools MUST distinguish scene and entry
selectors and share qualified suggestion keys between listings. Text
targets MUST identify one exact nonblank quote, with optional one-based
paragraph and occurrence. Entry targets MUST specify whole entry,
Notes or a keyed field. Insertions MUST use before or after a reference
quote. Only scenes accept link and no-link annotations through MCP.

### AGENT-020

Agents MAY reply to open discussions. `resolve_annotation`
MUST only resolve the client's own open root comment or withdraw its own
open text suggestion. Issue edits MUST be limited to the client's open
issues and preserve writer-added locations. Withdrawal MUST fail if
feedback is unreadable or replies, linked suggestions or locations of
other or unknown authorship exist.

### AGENT-021

An agent issue MUST have valid locations and record
references. A same-kind overlapping scene report MUST fail for an open
issue or unchanged dismissed passage. For Codex evidence the duplicate
test MUST compare location and observation, also requiring matching
case- and whitespace-normalized summaries for unquoted targets. Resolved
issues MUST NOT block new reports.

### AGENT-022

`prompts/list` and `prompts/get` MUST offer `find_problems`
with optional scope and kinds, both defaulting to all. The server MUST
reject ambiguous or unknown selectors and expand sections in reading
order. The prompt MUST direct the client to consult prior decisions,
group work in a task and report problems without suggesting fixes.

## Task transitions

### AGENT-023

`begin_task` MUST reject nesting and blank titles, collapse
whitespace and attempt separate commits of prior agent work then
outstanding writer work. If the first fails it MUST skip the writer
commit and retain prior work in the task. Either failure MUST be
reported and still leave the task active.

### AGENT-024

Writes MUST take effect when saved. `end_task` MUST require
an active task, attempt one commit of its recorded paths with the task
title, agent author and writer committer, and report size exclusions.
No eligible change means no commit. On commit failure the task MUST
remain open for retry. On success it MUST close.

### AGENT-025

Outside tasks the server MUST attempt a commit after
120 seconds without a write and retry failures after another idle delay.
Session shutdown MUST attempt to commit pending work including unfinished
tasks and log failures.

## Observations

[Setup](../../crates/longhand-core/src/generated/setup.rs) applies the
base guidance template. Generated manuscript details may disappear until
the next [refresh](../../crates/longhand-core/src/generated.rs).
[Path commits](../../crates/longhand-core/src/vcs.rs) take current file
contents, so concurrent edits to the same path may share attribution.
[Travel tools](../../crates/longhand-mcp/src/world.rs) accept deletions
despite the shared [discovery hint](../../crates/longhand-mcp/src/tools.rs)
that operations are nondestructive.
The [view tool descriptions](../../crates/longhand-mcp/src/tools/views.rs)
still advertise pending inputs. [Selection](../../crates/longhand-core/src/agent/planning.rs)
admits only field and value proposals, both rejected during
[validation](../../crates/longhand-core/src/project/planning.rs).

## Evidence

| IDs | Implementation and named tests |
|---|---|
| 001–006 | [Generation](../../crates/longhand-core/src/generated.rs) `agents_md_keeps_the_writers_text`, [setup tests](../../crates/longhand-core/src/generated/setup/tests.rs) `linked_parent_inserted_after_preview_is_refused`, [launcher](../../crates/longhand/src/workspace/agents.rs) and [tests](../../crates/longhand/src/workspace/agents/tests.rs) `remember_only_after_open_and_guard_against_a_second_click` |
| 007–013 | [Transport](../../crates/longhand-mcp/src/lib.rs), [server](../../crates/longhand-mcp/src/server.rs), [protocol tests](../../crates/longhand-mcp/src/tests/protocol.rs) `protocol_errors` and `lists_the_tools`, [view tests](../../crates/longhand-mcp/src/tests/views.rs) `headless_layered_preview_of_existing_data_needs_no_proposals` |
| 014–018 | [Upserts](../../crates/longhand-core/src/agent/entities.rs), [entry tests](../../crates/longhand-core/src/agent/tests/entities.rs) `proposing_again_replaces_and_builds_on_the_earlier_proposal`, [source tests](../../crates/longhand-mcp/src/tests/story/stale.rs) `the_staleness_loop` |
| 019–022 | [Issues](../../crates/longhand-core/src/agent/findings.rs), [review tests](../../crates/longhand-mcp/src/tests/review.rs) `invalid_inputs_leave_no_partial_feedback`, [prompt tests](../../crates/longhand-mcp/src/tests/findings.rs) `find_problems_is_offered_as_a_prompt` |
| 023–025 | [Tasks](../../crates/longhand-mcp/src/write.rs), [task tests](../../crates/longhand-mcp/src/tests/tasks.rs) `writes_that_couldnt_be_committed_are_not_committed_as_the_writers` and `serve_commits_on_idle_and_at_the_end` |
