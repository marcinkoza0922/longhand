# Agents
<!-- keywords: assistant, llm, chatbot, artificial intelligence -->

You can ask an AI agent, such as Claude Code, to help keep your story bible
and story records up to date: read the manuscript, write character and
place sheets, build the timeline, track who knows what, and leave you
comments and suggestions. Longhand is built so that **the agent assists and
you decide**:

- Agents never change your prose. To point something out or offer
  different wording, they leave a comment or a suggestion, which you apply
  or reject.
- Agents may freely write records they created themselves, until you
  review them. A change to anything you wrote or reviewed becomes a
  **proposal** that waits for you.
- Everything an agent does is committed to the project's history under the
  agent's name, so you can see it and undo it.

## Connecting an agent
<!-- keywords: ai setup, integration, plug in -->

Every project is ready for agents. Longhand writes three files into the
project folder:

- `.mcp.json` registers Longhand's agent server, `longhand mcp`, so an
  agent started in the folder finds it. If the `longhand` program isn't on
  your `PATH`, change the `command` in `.mcp.json` to its full path;
  Longhand keeps your entry.
- `AGENTS.md` explains to the agent how the project is laid out and what
  the rules are.
- `CLAUDE.md` contains only `@AGENTS.md`, for agents that read that file
  instead.

To work with an agent, start it in the project folder (for Claude Code:
open a terminal there and run `claude`) and ask it for what you want:
"Build the story bible for chapter 1", "Check the timeline against the
scenes I changed today".

The agent works through `longhand mcp`, which runs without the app, so it
doesn't matter whether Longhand is open. If it is, it shows the agent's
changes as they happen. To run the server for another folder, use
`longhand mcp --project PATH`.

### Your own instructions
<!-- keywords: prompt, system prompt, custom instructions -->

Longhand refreshes its part of `AGENTS.md` each time it opens the project:
the text between `<!-- longhand:begin -->` and `<!-- longhand:end -->`.
Write your own instructions for agents above or below those markers ("Use
British spelling in sheets", "Ask before creating new characters"); they
are kept. Longhand writes `CLAUDE.md` only if it is missing, and adds its
entry to `.mcp.json` only if there isn't one, so your changes to those
files stay too.

## What agents can do
<!-- keywords: permissions, tools, capabilities -->

Through `longhand mcp`, an agent can:

- **Read** the project: an overview (title, word count, how much of the
  bible exists, what's stale, open notes and proposals), the chapters and
  scenes in order, a scene with its paragraphs numbered, the entity types
  and sheets, which entities each scene mentions, comments and
  suggestions, the timeline, the knowledge tracker, the threads, the
  findings, and full-text search.
- **Write the story bible**: create and change entity sheets and entity
  types.
- **Write story records**: events, facts (who knows what) and threads.
- **Annotate scenes**: add comments, suggestions, links to entities and
  "don't link here" marks; reply to comments; resolve their own comments
  and withdraw their own suggestions.
- **Note problems in the story** as findings, and change or add passages to
  findings it made (`list_findings`, `add_finding`, `update_finding`).
- **Work in tasks**: group a batch of changes into one commit.

They can't edit scenes, the manuscript's structure, calendars, your
settings, or annotations someone else wrote. Every write is checked: an
entity's fields must match its type, references must point to things that
exist, and times must make sense, or the write is refused with a message
saying what's allowed.

## Finding problems
<!-- keywords: plot holes, contradictions, continuity check, consistency check, critique -->

An agent can read the manuscript for contradictions, plot holes, loose
ends and things left unexplained, and note each as a
[finding](story.md#findings) with the passages it is about. Longhand gives
agents a prompt for this, `find_problems`. In Claude Code, type
`/mcp__longhand__find_problems`; in another agent, look for Longhand's
prompts, or ask: "Find problems in chapters 3 to 5 and add them as
findings."

The agent sees the findings you dismissed and your reasons, and doesn't
raise them again. Only you dismiss, resolve or reopen a finding. Findings
aren't in Review: go through them in the
[Findings view](story.md#the-findings-view).

## Provenance
<!-- keywords: who wrote this, ai written, authorship, attribution -->

Every entity, event, fact and thread records who it comes from, as its
`provenance`:

| Provenance | Meaning | An agent may… |
|---|---|---|
| `agent` | Written by an agent, not reviewed yet | Change it freely |
| `human` | Written or edited by you | Only propose changes |
| `confirmed` | Written by an agent and reviewed by you | Only propose changes |

Sheets show their provenance in the header, and records an agent wrote that
you haven't reviewed are marked.

- **Editing** an `agent` record yourself makes it `human`.
- **Mark reviewed** ({workspace::MarkConfirmed}) makes an `agent` record
  `confirmed`: it's right as it is, and agents should now ask before
  changing it. It applies to the record selected in the binder, or the one
  that's open. It is also in the binder's context menu.

## Proposals
<!-- keywords: ai changes, suggested edits, pending changes -->

When an agent wants to change a record that is `human` or `confirmed`, or
one of your entity types, its change is saved as a **proposal** instead,
with the agent's reason. The record itself doesn't change until you accept.
An agent has at most one open proposal per record; proposing again
replaces it.

The status bar counts open proposals ("2 proposals"); click it to review
them.

## Review
<!-- keywords: approve, inbox, ai changes -->

The **Review** tab of the bottom panel collects everything waiting for
you. Open it with {workspace::ShowReview}; {workspace::ToggleBottomPanel}
shows or hides the panel and {workspace::FocusBottomPanel} moves the
keyboard into it.

It lists, in order:

1. **Proposals**: the record, its kind, the agent, when, and the agent's
   note. The selected proposal's changes are shown beside the list: fields
   one per row, prose line by line, with removed text in red with `−`,
   added text in green with `+`, and changed words underlined.
2. **Notes**: open comments and suggestions on your scenes that someone
   else wrote (an agent, or the spelling and grammar checker), by scene in
   reading order. Activating one opens the scene at it, where you apply,
   reject, reply or resolve as usual (see
   [Annotations](annotations.md#comments-and-suggestions)).
3. **Stale**: records based on scenes that changed since (see
   [Stale records](#stale-records)). Activating one opens the record.

In the panel, `Up` and `Down` (`j` and `k` in Helix and Vim) move through
the list, `Enter` opens the selected item, `Left` and `Right` (`h` and `l`)
switch tabs, and `Escape` returns to the editor.

To accept the selected proposal, press {workspace::AcceptProposal} or click
**Accept**; to reject it, {workspace::RejectProposal} or **Reject**.

- **Accept** writes the proposed version over the record and keeps its
  provenance. If the record is open with unsaved edits, they are saved
  first.
- If the record changed since the agent proposed, Review says so and the
  changes are shown against the record as it is now. Accepting then asks
  first, since your later changes would be replaced.
- Before anything is replaced, the record as it is now is committed, so it
  stays in the project's history. If that fails, nothing is accepted.
- If the record no longer exists, the proposal can only be rejected.
- **Reject** discards the proposal; the record stays as it is.

From anywhere, {workspace::NextReviewItem} and
{workspace::PreviousReviewItem} go to the next and previous thing to
review: a note opens in its scene, a proposal is selected in the panel.

The **Diagnostics** tab ({workspace::ShowDiagnostics}) lists the open
document's spelling and grammar issues; see
[Spelling and grammar](annotations.md#spelling-and-grammar).

## Stale records
<!-- keywords: out of date, outdated -->

Records an agent writes remember which scenes they were based on. When one
of those scenes changes, or is deleted, the record is **stale**: it may no
longer match the text. Stale records are marked "● stale" in the binder,
listed in Review's Stale section, and their sheets and the inspector name
the scenes that changed.

You can:

- ask an agent to update the stale records: it can list them, grouped by
  the scene that changed, re-read each scene once and fix what it based on
  it;
- check a record yourself and run **Mark record up to date**
  ({workspace::MarkUpToDate}), or click **Mark up to date** on its sheet,
  if it's still right. This doesn't change its provenance.

Your own edits to a record don't change what it is based on.

## Agents' commits
<!-- keywords: git history, undo agent, revert -->

An agent should group its work into a task ("Build the bible for chapter
1"). When it starts one, Longhand first commits your own outstanding
changes ("Before agent task: …"); when it ends, the files the agent wrote
are committed as one commit, with the task's title and a list of what
changed. Changes an agent makes outside a task are committed after two
minutes without further changes, and when it stops.

Agent commits are authored by "*name* (agent)", for example "claude-code
(agent)", and include only the files the agent wrote, so your own edits
made at the same time are never mixed in. That makes an agent's work easy
to find in History, and to undo (see
[Undoing an agent's task](files.md#undoing-an-agents-task)).

## When files change outside Longhand
<!-- keywords: external editor, sync, dropbox -->

Longhand watches the project folder, so it follows changes made by agents,
by other programs and by you in a text editor:

- The binder, the inspector, links, Review and open views update.
- A document you have open that changed on disk is reloaded in place, with
  the cursor kept, if you have no unsaved edits there.
- If you do have unsaved edits, autosave stops, the status bar says
  "Changed on disk", and you choose: **Reload from disk** drops your edits
  since the last save and loads the file, **Keep mine** writes your
  version over the file. Both cover what you changed in the inspector too.
- Comments and suggestions are merged, never overwritten, so a note an
  agent adds while you are writing in the same scene is kept.
- If the open document is deleted outside, it closes and the status bar
  says so.

Agents can't change scenes, so a conflict with an agent can only happen on
an entity sheet, an entity type or a story record.
