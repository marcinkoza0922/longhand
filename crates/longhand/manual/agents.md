# Agents
<!-- keywords: assistant, llm, chatbot, artificial intelligence, Codex, Claude, Antigravity, Hermes, Pi, OpenCode, MCP -->

You can ask an AI agent, such as Claude Code, to help keep your Codex and
story up to date: read the manuscript, write up characters and places, build
the timeline, track who knows what, and leave you comments and suggestions.
When the agent uses Longhand’s MCP server, **the agent assists and you decide**.

- Agents never change your prose. To point something out or offer
  different wording, they leave a comment or a suggestion, which you apply
  or reject.
- Agents may freely change what they created themselves, until you review
  it. A change to anything you wrote or reviewed becomes a **suggestion** that
  waits for you.
- Everything an agent does is committed to the project's history under the
  agent's name, so you can see it and undo it.

## Connecting an agent
<!-- keywords: ai setup, integration, plug in -->

Choose **Open agent** in the status bar or **Story › Agent**.
On first use, choose an installed tool and its interface. Review the
project folder and the files Longhand will prepare. **Open** saves
your work and starts the tool there.
Sign in and ask your question in the other app. Try “Check the timeline
against the scenes I changed today.”

**Make default** is checked the first time. Next time, **Open agent**
opens that tool directly, preparing its files in the current project.
Use the arrow or **Story › Agent › Choose Agent…** to switch once.
Check **Make default** to keep the change. **Set up only** prepares
files without opening the tool or changing your default.

Review the tool’s permissions before trusting a folder. An external
tool can edit files directly, bypassing Longhand’s review rules, and may
send text to its provider. Ask it to check the project folder with
`project_info` before making changes. If it can’t connect or shows a
different folder, stop and check the setup.

### Tools and settings

Choose **Agent settings…** to change the default, hide the button,
choose a terminal or supply a program path. On Linux, **Terminal**
opens an external terminal. **Desktop** requires a compatible local app.
If a choice says **Setup only**, you can prepare the project here and
use **Copy project path** to open it yourself.

| Tool | Project settings and next steps |
|---|---|
| Codex | Trust this folder to use `.codex/config.toml`. Desktop needs a handler for Codex links. |
| Claude Code | Approve the `longhand` server in `.mcp.json`. Desktop uses the local Code tab. |
| Antigravity | Terminal and IDE use `.agents/mcp_config.json`. In Antigravity App, choose **New Project**, then **Add Folder**. |
| Hermes | Choose **Copy MCP settings**. Merge the entry under `mcp_servers` in `~/.hermes/config.yaml`. This profile also applies to other sessions. The folder follows your workspace. |
| Pi | Use a version that reads `.pi/mcp.json`. Pi GPUI is a third-party desktop client. |
| OpenCode | Uses v2 settings in `opencode.json` or an existing JSONC file. Turn on **OpenCode v1** for the older format. Desktop needs a handler for OpenCode links. |

For another tool, fill in **Program** and **Arguments** in **Settings ›
Agents**. Choose **Project setup** if it shares a format above, then
choose **Custom · Terminal** or **Custom · Desktop**. See
[Configuration](configuration.md#agents).

### Project files

Longhand keeps the setup in the project. It adds skills for updating the
Codex and checking continuity under
`.agents/skills/` or `.claude/skills/`. It keeps customized skills and
existing server entries. Review the file list before applying setup. Longhand
uses the saved manuscript instructions, stage and links to individual books.
It keeps your text outside the generated blocks.

If setup stops, correct the reported file and
choose **Retry**. Longhand leaves your agent’s profile alone.

Every project starts with three files.

- `.mcp.json` registers Longhand's agent server, `longhand mcp`, so an
  agent started in the folder finds it. If the `longhand` program isn't on
  your `PATH`, change the `command` in `.mcp.json` to its full path;
  Longhand keeps your entry.
- `AGENTS.md` explains to the agent how the project is laid out and what
  the rules are.
- `CLAUDE.md` contains only `@AGENTS.md`, for agents that read that file
  instead.

If the tool can’t find Longhand, **Copy MCP settings** gives you an
entry with the full program path. Review it before merging it into the
tool’s settings. A copied project path needs updating if you move the folder.

The agent works through `longhand mcp`, which runs without the app, so it
doesn't matter whether Longhand is open. If it is, it shows the agent's
changes as they happen. To run the server for another folder, use
`longhand mcp --project PATH`.

### Your own instructions
<!-- keywords: prompt, system prompt, custom instructions -->

Longhand refreshes its part of `AGENTS.md` each time it opens the project:
the text between `<!-- longhand:begin -->` and `<!-- longhand:end -->`.
Write your own instructions for agents above or below those markers ("Use
British spelling in the Codex", "Ask before creating new characters"); they
are kept. Longhand writes `CLAUDE.md` only if it is missing, and adds its
entry to `.mcp.json` only if there isn't one, so your changes to those files
stay too.

## What agents can do
<!-- keywords: permissions, tools, capabilities -->

Through `longhand mcp`, an agent can:

- **Read** the project: an overview (title, word count, how much of the
  Codex exists, what's stale, open comments, suggestions and issues), the parts, chapters
  and documents in order with their folder and document synopses, a document
  with its paragraphs numbered, the Codex's
  types and entries, which entries each scene mentions, comments and
  suggestions, the timeline, the knowledge tracker, the threads, the
  issues, and full-text search.
- **Write the Codex**: create and change entries (including time-spanned
  `changes` over dates, events, or scenes) and types. `read_entry` and
  `list_entries` can also resolve entries at a specific `at_scene`,
  `at_event`, or `at_date`.
- **Write the story**: events, facts (who knows what) and threads.
- **Comment and suggest** on scenes, Codex entries, fields and entry
  Notes. Agents can reply to open threads, resolve their own comments
  and withdraw their own open text suggestions. Scene links and “don’t
  link here” marks are also available.
- **Report issues** and reply to any open issue. An agent can edit its
  own open issues and withdraw one before anyone adds a location, reply
  or linked suggestion.
- **Work in tasks**: group a batch of changes into one commit.

They can't edit scenes, the manuscript's structure, calendars, your
settings, or annotations someone else wrote. Every write is checked: an
entry's fields must match its type, references must point to things that
exist, and times must make sense, or the write is refused with a message
saying what's allowed.

## Finding problems
<!-- keywords: plot holes, contradictions, continuity check, consistency check, critique -->

Ask an agent to check a chapter for contradictions, plot holes or loose
ends. It can link the passages and Codex fields that show the problem
in one [issue](story.md#issues).

In Claude Code, use `/mcp__longhand__find_problems`. In another tool,
look for Longhand’s prompts or ask “Find problems in chapters 3 to 5
and add them as issues.” The prompt asks for problems only. To get a
suggested correction, ask for it separately and give the issue ID.

The agent can read your dismissal reasons. Longhand checks the evidence
at dismissal before allowing a repeat. Only you dismiss, resolve or
reopen issues.

### Asking for specific feedback

- Use `list_issues` with `status: "all"` to check past decisions.
  `add_issue` takes a kind, summary and locations. Use `update_issue`
  with the location IDs from the list. `reply_to_issue` adds a reply.
- Use `add_annotation` for comments and suggested wording. Give a scene
  and exact quote, or an entry and a slot. Use `notes` for Notes, `field`
  with a field key, or `entry` for the whole entry. For an insertion,
  give a quote and choose `before` or `after`.
- Use `suggest_entry_change` with a reason to queue changes to fields,
  the name or Notes, even on an agent’s own entry. Give `issue` to link
  the suggestion. `list_suggestions` shows both wording and Codex changes.
  `list_annotations` includes the same key for a text suggestion.

## Provenance
<!-- keywords: who wrote this, ai written, authorship, attribution -->

Every entry, event, fact and thread says who it comes from, as its
`provenance`:

| Provenance | Meaning | An agent may… |
|---|---|---|
| `agent` | Written by an agent, not reviewed yet | Change it freely |
| `human` | Written or edited by you | Only propose changes |
| `confirmed` | Written by an agent and reviewed by you | Only propose changes |

Their forms show it in the header, and what an agent wrote that you haven't
reviewed is marked.

- **Editing** something that is `agent` yourself makes it `human`.
- **Approve agent item** ({workspace::MarkConfirmed}) makes it `confirmed`: it's
  right as it is, and agents should now ask before changing it. It applies
  to what is selected in the binder, or open. It is also in the binder's
  context menu.

## Suggestions
<!-- keywords: ai changes, suggested edits, pending changes -->

When an agent updates something you wrote or reviewed, Longhand saves
the change for your decision. Further updates by the same agent can
build on its pending suggestion while the original stays the same.
Explicit suggestions stay separate, so you can compare alternatives.

When an agent asks to delete a route, custom unit, travel mode or coordinate
frame, review the deletion in **Issues**. Longhand checks the file again
when you accept. If it has changed, ask for a fresh suggestion. Rejecting
the suggestion keeps the item.

## Reviewing suggestions
<!-- keywords: approve, inbox, ai changes, review proposals, comments and suggestions, project review -->

An explicit [stage](goals.md#stage) gives the agent a priority for general
reviews. Your instructions take precedence. For a specific task, describe the scope
and the feedback you want.

Choose **Story › Issues** ({workspace::OpenIssues}) and filter by
**Suggestions**. Select a change to compare the original and proposed
values. The comparison marks removals with `−` and additions with `+`.
Choose **Accept** or **Reject**. In Issues, press Ctrl+Alt+A or Ctrl+Alt+X
in Standard, or A or X in Helix and Vim. See [Issues](story.md#issues)
for discussion, navigation and filters.

- **Accept** saves any open edits first. For a Codex entry, Longhand applies
  the proposed fields and Notes together, keeping your edits to other fields
  intact. Accepting an edit to an unreviewed entry marks it as yours.
  Future agent edits to that entry need your review.
- If you changed a proposed value, check the comparison in Issues.
  Ask for a fresh suggestion when the changes conflict. For other changes,
  Longhand checks the whole original before accepting.
- With version control, Longhand saves the current version in History
  first. If that fails, nothing is accepted.
- If it no longer exists, the suggestion can only be rejected.
- **Reject** leaves the original alone. Longhand keeps both decisions with
  the suggestion and removes it from the pending list.

Use {workspace::NextReviewItem} and {workspace::PreviousReviewItem}
to step through open feedback.

## When something is stale
<!-- keywords: stale records, out of date, outdated -->

An agent says which scenes it based an entry, event, fact or thread on. When
one of those scenes changes, or is deleted, what it wrote is **stale**: it
may no longer match the text. It is marked "● stale" in the binder, listed
in the **Stale records** section of Issues, and its form and the inspector name the scenes
that changed.

You can:

- ask an agent to update what is stale: it can list it all, grouped by the
  scene that changed, re-read each scene once and fix what it wrote from it;
- check it yourself and run **Mark up to date** ({workspace::MarkUpToDate}),
  also a button on its form, if it's still right. This doesn't change its
  provenance.

Your own edits don't change what something is based on.

## Agents' commits
<!-- keywords: git history, undo agent, revert -->

An agent should group its work into a task ("Build the Codex for chapter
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

- The binder, the inspector, links, Issues and open views update.
- A document you have open that changed on disk is reloaded in place, with
  the cursor kept, if you have no unsaved edits there.
- If you do have unsaved edits, autosave stops, the status bar says
  "Changed on disk", and you choose: **Reload from disk** drops your edits
  since the last save and loads the file, **Keep mine** writes your
  version over the file. Both cover what you changed in the inspector too.
- Longhand merges comments and suggestions an agent adds while you
  write, even when you choose **Keep mine**. If saving an issue fails
  after the comments have been saved, you can retry without losing
  those comments.
- If the file disappears, a saved document closes with a notice.
  If you have unsaved edits, Longhand pauses saving and keeps the editor
  open. Choose **Recover edits…** in the status bar, press **Save** or
  try to leave the document.

Choose **Save a copy** to keep your edits in a new folder beginning with
`Recovered-` in the project. The status bar shows its location. The copy
includes scene annotations and each edited document in a combined Draft.
You can find it in the project folder and in future project archives.
**Discard** permanently drops the unsaved edits in that pane. **Cancel**
keeps the editor open so you can decide later.

Agents can't change scenes, so a conflict with an agent can only happen in
the Codex and the story: an entry, a type, an event, a fact or a thread.

## Reviewing fields and views
<!-- keywords: agency, chart proposals, evidence, planning assessments, custom views -->

An agent can propose a planning field, answers for individual scenes or sections, and a [custom view](story.md#custom-views). These stay in Issues until you decide. The agent can preview explicitly named pending changes without saving them to the manuscript.

In **Issues**, select a proposed view and choose **Preview**. Check the book, warnings and proposed data. Read the reason and supporting quotations for each answer. A subjective assessment explains how the agent interpreted the passage. A recorded detail reports something stated there.

Use **Select…** to choose changes by task, book, field or item. Toggle individual rows before accepting or rejecting the selection. Include a required field definition or accept it first. You can accept the chart while leaving answers pending or rejecting them. The saved chart uses only accepted values.

Longhand saves the open panes and checks the original field, answer and supporting scenes before accepting. A prose edit anywhere in a supporting scene or a newly filled cell blocks the selection. Ask for a fresh assessment or reject the old one. If a save stops partway through, check the reported count and review the remaining suggestions.

The inspector shows the accepted assessment and its evidence under the field. A different current answer is marked as edited since. The project keeps the assessment in `assessments/`. Use whole-project History to see earlier versions.
