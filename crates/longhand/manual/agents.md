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
  it. A change to anything you wrote or reviewed becomes a **proposal** that
  waits for you.
- Everything an agent does is committed to the project's history under the
  agent's name, so you can see it and undo it.

## Connecting an agent
<!-- keywords: ai setup, integration, plug in -->

Choose **Open agent** in the status bar or **Story › Editorial**.
On first use, choose an installed tool and its interface. Review the
project folder and the files Longhand will prepare. **Open** saves
your work and starts the tool there. Save any Editorial drafts first.
Sign in and ask your question in the other app. Try “Check the timeline
against the scenes I changed today.”

**Make default** is checked the first time. Next time, **Open agent**
opens that tool directly, preparing its files in the current project.
Use the arrow or **Story › Editorial › Choose agent…** to switch once.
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
Codex, checking continuity and running editorial checks under
`.agents/skills/` or `.claude/skills/`. It keeps customized skills and
existing server entries. If setup stops, correct the reported file and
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

## Editorial guidelines
<!-- keywords: style sheet, editorial, standing instructions, conventions, AGENTS.md -->

Open **Story › Editorial**.
Each item opens in a pane. To see a convention alongside your prose,
choose **Split pane › Style sheet**. You can also find these documents
by name in Go to anything or return to them with Back and Forward.

Use **Preview** to read your Markdown and **Edit** to return to the
text. **Save**, {workspace::Save} or Ctrl+Enter writes the open document
in place. Switching panes leaves an unsaved draft intact. Before
replacing it or closing the project, choose **Save**, **Keep editing**
or **Discard changes**. Escape keeps the draft. Longhand keeps saved
guidance in project history and archives and leaves it out of the book.

- Use the **Style sheet** for spellings, punctuation and exceptions. For
  instance, write “Always use harbourmaster as one word.” Use **Save a
  copy…** to share the current text alone. Choose
  `exports/` or a folder outside the project. For spelling and grammar
  settings, choose **Language settings**. Writing a convention here
  leaves the checker and draft unchanged.
- **Standing instructions** apply to every task. An example is “The
  narrator misremembers dates. Keep the inconsistencies.” Agents receive
  these instructions when connecting and through `project_info`. For
  editorial work they can read the style sheet with `get_style_sheet`.
  Neither document can grant an agent permissions.
- **Agent instructions** shows the complete `AGENTS.md`. Edit your own
  text in the boxes above and below Longhand’s read-only section. If
  the markers are broken, correct them in a text editor and choose
  **Retry refresh**. Keep exactly one pair in the order shown above.

If a file changes while you edit it, Longhand stops the save. Copy
your edits before leaving the document. Reopen it to see the new
version. You can use these documents without connecting an agent.

## Editorial checks
<!-- keywords: review brief, evidence, questions, read_editorial_check -->

Open **Story › Editorial › Checks and Review Brief**. Each check asks a question of a reader. Use
**New check** or choose an example, then write your instructions,
examples and exceptions together. Saving a new enabled check selects it
for the brief. **Edit** lets you change its name, disable it or delete
it. Renaming keeps its ID. Its findings remain available after removal.

Use **Duplicate** to start another check from one you already have.
To bring one to another project, choose **Copy check** and then **Paste
check** in that project. If the same ID is in use, compare the two and
save the copy with a new ID.

Select one or more checks, then choose individual scenes, whole
sections or books, or the whole project. The scene you came from is
marked **Current**. In a narrow pane, switch between **Questions**
and **Scope**. Confirm the books and scene count.
**Copy brief** puts the saved instructions, style sheet,
questions and scene list on the clipboard for a reader. To make your own
finding, select text in the scene before opening Checks, select one check
and choose **New finding from selection…**. Check the quoted passage
before adding it. If it changed, select it again and reopen Checks.

For an agent, specify checks and a scope with the `editorial_review`
prompt. Use IDs from `list_editorial_checks` and `list_structure`. For
example, ask for `voice, earth-references` over `section:chapter-1`.
Use `scene:` or `section:` to disambiguate a shared ID. Only `all`
explicitly asks for the whole project. The agent can read the full
questions with `read_editorial_check`. Listing checks starts no review.

In **View › Findings**, filter by check. The inspector shows the
question, evidence references and any uncertainty. A change to the
check is marked separately from a change in its supporting passages.
Two checks can flag the same line independently. Dismissing one saves
your reason and leaves the other alone.

## What agents can do
<!-- keywords: permissions, tools, capabilities -->

Through `longhand mcp`, an agent can:

- **Read** the project: an overview (title, word count, how much of the
  Codex exists, what's stale, open notes and proposals), the parts, chapters
  and scenes in order, a scene with its paragraphs numbered, the Codex's
  types and entries, which entries each scene mentions, comments and
  suggestions, the timeline, the knowledge tracker, the threads, the
  findings, and full-text search.
- **Write the Codex**: create and change entries (including time-spanned
  `changes` over dates, events, or scenes) and types. `read_entity` and
  `list_entities` can also resolve entries at a specific `at_scene`,
  `at_event`, or `at_date`.
- **Write the story**: events, facts (who knows what) and threads.
- **Annotate scenes**: add comments, suggestions, links to entries and
  "don't link here" marks; reply to comments; resolve their own comments and
  withdraw their own suggestions.
- **Note problems in the story** as findings, and change or add passages to
  findings it made (`list_findings`, `add_finding`, `update_finding`).
- **Work in tasks**: group a batch of changes into one commit.

They can't edit scenes, the manuscript's structure, calendars, your
settings, or annotations someone else wrote. Every write is checked: an
entry's fields must match its type, references must point to things that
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
raise them again. Only you dismiss, resolve or reopen a finding. Open
findings appear in [Project review](#project-review) and in the
[Findings view](story.md#the-findings-view).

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
- **Mark reviewed** ({workspace::MarkConfirmed}) makes it `confirmed`: it's
  right as it is, and agents should now ask before changing it. It applies
  to what is selected in the binder, or open. It is also in the binder's
  context menu.

## Proposals
<!-- keywords: ai changes, suggested edits, pending changes -->

When an agent wants to change something that is `human` or `confirmed`, or
one of your types, its change is saved as a **proposal** instead, with the
agent's reason. Nothing changes until you accept. An agent has at most one
open proposal for each entry, type, event, fact or thread; proposing again
replaces it.

The status bar counts open proposals ("2 proposals"); click it to review
them.

## Project review
<!-- keywords: approve, inbox, ai changes, review proposals, comments and suggestions, bottom panel -->

Choose **Story › Project Review** ({workspace::ShowReview}) to work through
feedback across the project in the bottom panel. For one scene, open
[Scene review](structure.md#the-inspector) in the inspector.

{workspace::ToggleBottomPanel} shows or hides the panel and
{workspace::FocusBottomPanel} moves the keyboard into it.

1. **Proposals**: what it would change, the agent, when, and the agent's
   note. The selected proposal's changes are shown beside the list: fields
   one per row, prose line by line, with removed text in red with `−`, added
   text in green with `+`, and changed words underlined.
2. **Findings**: open story findings (plot holes, loose ends, contradictions
   and editorial checks) across the project.
3. **Comments & suggestions**: open comments and suggestions on your scenes
   that someone else wrote (a [reader](export.md#comparing-a-returned-draft),
   an agent or the spelling and grammar checker), by scene in reading order.
   Open the passage to **Reply** to or **Resolve** a comment, or **Apply**
   or **Reject** a suggestion. See [Annotations](annotations.md#comments-and-suggestions).
4. **Spelling & grammar** lists [live issues](annotations.md#spelling-and-grammar)
   in the open document. Press {workspace::ShowDiagnostics} to open
   **Project review** at the first issue.
5. **Stale** lists items whose source scenes changed or were deleted.
   Open an item to [check it against its sources](#when-something-is-stale).

In the panel, `Up` and `Down` (`j` and `k` in Helix and Vim) move through
the list, `Enter` opens the selected item, `Left` and `Right` (`h` and `l`)
switch tabs, and `Escape` returns to the editor.

In a narrow panel you see one item at a time. Choose **Back to list**
or press `Backspace` to browse. Click a row or press `Enter` to read its
details at full width, then **Open** to visit the item.

To accept the selected proposal, press {workspace::AcceptProposal} or click
**Accept**; to reject it, {workspace::RejectProposal} or **Reject**. Both
are also under **Story › Proposals**.

- **Accept** replaces the current version with the proposed one and keeps
  its provenance. If it is open with unsaved edits, they are saved first.
- If the original has changed, Project review compares the proposal with the
  current version. Choose **Replace current version** to overwrite later edits.
- With version control, Longhand saves the current version in History
  first. If that fails, nothing is accepted.
- If it no longer exists, the proposal can only be rejected.
- **Reject** discards the proposal; nothing else changes.

From anywhere, {workspace::NextReviewItem} and
{workspace::PreviousReviewItem} go to the next and previous thing to
review: a note opens in its scene, a proposal is selected in the panel.

## When something is stale
<!-- keywords: stale records, out of date, outdated -->

An agent says which scenes it based an entry, event, fact or thread on. When
one of those scenes changes, or is deleted, what it wrote is **stale**: it
may no longer match the text. It is marked "● stale" in the binder, listed
in the **Stale** section of Project review, and its form and the inspector name the scenes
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

- The binder, the inspector, links, Project review and open views update.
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

Agents can't change scenes, so a conflict with an agent can only happen in
the Codex and the story: an entry, a type, an event, a fact or a thread.

## Reviewing fields and views
<!-- keywords: agency, chart proposals, evidence, planning assessments, custom views -->

An agent can propose a planning field, answers for individual scenes or sections, and a [custom view](story.md#custom-views). These stay in Project review until you decide. The agent can preview explicitly named pending changes without saving them to the manuscript.

In **Project review**, select a proposed view and choose **Preview**. Check the book, warnings and proposed data. Read the reason and supporting quotations for each answer. A subjective assessment explains how the agent interpreted the passage. A recorded detail reports something stated there.

Use **Select…** to choose changes by task, book, field or item. Toggle individual rows before accepting or rejecting the selection. Include a required field definition or accept it first. You can accept the chart while leaving answers pending or rejecting them. The saved chart uses only accepted values.

Longhand saves the open panes and checks the original field, answer and supporting scenes before accepting. A prose edit anywhere in a supporting scene or a newly filled cell blocks the selection. Ask for a fresh assessment or reject the old one. If a save stops partway through, check the reported count and review the remaining proposals.

The inspector shows the accepted assessment and its evidence under the field. A different current answer is marked as edited since. The project keeps the assessment in `assessments/`. Use whole-project History to see earlier versions.
