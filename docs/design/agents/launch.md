# Open an external agent

**Linux desktop and terminal launcher**

While revising *Arrival*, the writer wants to check who knows about the
letter. They open their usual agent in *Harbour*, ask the question there,
and return to the same sentence in Longhand. If they ask for changes,
the existing [Project review](proposals.md) and [History](../version-control/milestone-9.md#history)
show the agent’s work through MCP.

Longhand prepares the project and opens the chosen tool on explicit request.
The external tool owns the conversation, sign-in, model, billing and
permissions. The launcher passes only the folder and launch options.
Longhand makes no model calls. Opening a novel, saving guidance or preparing
files never starts an agent. The [editorial guidelines](../improvements/editorial-guidelines.md)
are independent of launching a tool.

## One button for the project

Use a small, neutral split button immediately before **Panel** in the
[status bar](../ui/menus.md#smaller-additions). It stays in one place
with either pane active and the binder closed.

```text
524 words    Today 318 / 600                 2 proposals    Open agent ▾    Panel
```

1. **First use** opens a short chooser. Show the project name and folder,
   installed choices first, each with its interface, such as **Claude Code ·
   Terminal** and **Claude · Desktop**. Show which files will be added and
   any manual step. **Open** remembers the tool and interface as the default
   for this device. **Set up only** prepares the files without changing
   the default, even if the client is on another computer.
   **Cancel** leaves files and preferences alone.
2. **Next click** opens the saved tool directly in the current project.
   The tooltip names both, for example “Open Claude Code in a terminal in
   Harbour”, and shows the assigned key. The arrow opens **Choose agent…**
   for a one-off switch. **Make default** explicitly changes future launches.
3. **Settings › Agents** holds the default, terminal choice, executable
   overrides and custom tools in the writer’s [settings](../ui/settings.md).
   Never take the launch command from a novel. Allow hiding the button here.
   Keep **Open agent** and **Choose agent…** in **Story › Editorial** and
   the command palette as bindable workspace actions.

Use existing ghost buttons and menu focus behavior. Keep the two targets
separately named for keyboard and assistive access. Escape returns focus.
Hide the button on Welcome, in Focus mode and in Reader mode. Give save
errors and conflict actions priority in a crowded bar. If the button no
longer fits, keep the menu and palette paths.

## Terminal and desktop targets

Treat the tool and interface as a pair. One registry describes discovery,
how to pass the folder, and which project files the client reads. Detect
installed programs and registered URL handlers without running them.
Check desktop support separately from CLI availability. Start with Linux.

The registry offers **Open** when it finds the command and any required
desktop registration. Otherwise the choice says **Setup only**.
Folder handoff depends on the installed version. Verify each desktop
route on cold and warm starts. Never silently switch tools or start an
installer.

| Tool | Terminal in project root | Desktop route to verify | MCP setup |
|---|---|---|---|
| Codex | [`codex`](https://learn.chatgpt.com/docs/cli/reference) | [`codex://new?path=…`](https://learn.chatgpt.com/docs/reference/commands?surface=app) where a compatible handler is installed | [`.codex/config.toml`](https://developers.openai.com/codex/mcp/) under `mcp_servers.longhand` in trusted projects |
| Claude | `claude` | [`claude --desktop`](https://code.claude.com/docs/en/cli-reference) with a compatible local Code tab | Existing [`.mcp.json`](https://code.claude.com/docs/en/mcp) under `mcpServers.longhand` |
| Antigravity | [`agy`](https://antigravity.google/docs/customization-discovery/) | Test [App and IDE](https://antigravity.google/docs/getting-started/) separately. Offer **Add Folder** guidance for App until direct opening is verified. | [`.agents/mcp_config.json`](https://antigravity.google/docs/mcp/) under `mcpServers.longhand` |
| Hermes | [`hermes --in <folder>`](https://hermesagent.com/docs/reference/cli-commands) | [`hermes desktop --cwd <folder>`](https://hermesagent.com/docs/user-guide/desktop) | [Copy profile settings](https://hermesagent.com/docs/user-guide/features/mcp) |
| Pi | [`pi`](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/cli.md) | Offer [Pi GPUI](https://github.com/bytesbay/pi-gpui) as a named third-party choice, `pi-gpui <folder>` | [`.pi/mcp.json`](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/mcp.md) under `mcpServers.longhand` on versions with native MCP |
| OpenCode | [`opencode`](https://opencode.ai/docs/cli/tui) | Test [`opencode://open-project?directory=…`](https://github.com/anomalyco/opencode/issues/35225) on cold and warm starts | [`opencode.json(c)`](https://opencode.ai/docs/config/) with [v2 `mcp.servers.longhand`](https://opencode.ai/docs/mcp-servers/), local command array. [v1](https://opencode.ai/docs/migrate-v1) uses `mcp.longhand`. |

For an unsupported version or missing folder handoff, offer **Copy project
path**, **Copy MCP settings** and an explicit terminal choice. In
**Settings › Agents**, **Custom tool** has a program and separate arguments.
`{project}` stands for the absolute directory. Both custom choices can
reuse a known setup format. Leave unknown formats to the writer.

## What travels with the novel

Keep the [existing generation rules](milestone-5.md). Refresh only
Longhand’s block in `AGENTS.md`, create `CLAUDE.md` with `@AGENTS.md` if
missing and keep any existing `longhand` server in `.mcp.json`.
Add extra files only for tools the writer
chooses to set up. Explain on first use that clicking **Open agent** in
another novel will prepare that tool there, too. Do the same checks before
every launch, quietly when nothing needs attention. Preparing several
clients in one novel keeps all their files. The additions travel in
project history and archives.

- Keep the shared rules and the writer’s text in **Agent instructions**.
  Retain the enabled check index and links to standing instructions and the
  style sheet. Replace the assumption that every tool uses `.mcp.json`.
  Ask the agent to check the project folder with `project_info` and stop
  before writing if MCP is unavailable or points elsewhere. Drop the
  current suggestion to make changes by hand.
- Ship short Markdown skills for **Update the Codex**, **Check continuity**
  and **Run editorial checks**. Start from the tasks already in
  `crates/longhand-core/src/defaults/agents.md`. Use the existing tools,
  evidence rules and explicit [review scope](../improvements/editorial-checks.md).
  Group writes with `begin_task` and `end_task`. Guide clients without
  MCP prompt support through the equivalent tool calls.
  Keep the essentials in `AGENTS.md` for clients without skills.
  Generate `<name>/SKILL.md` from one source per task with a stable
  `longhand-` prefix. Use [`.agents/skills/`](https://developers.openai.com/codex/skills/)
  for compatible clients, including [Hermes](https://hermesagent.com/docs/user-guide/features/skills),
  [Pi](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/skills.md)
  and [OpenCode](https://opencode.ai/docs/skills/). Use
  [`.claude/skills/`](https://code.claude.com/docs/en/skills) for Claude.
  Check that clients scanning both see each task once.
- Register the existing stdio server as `longhand mcp`. It finds the novel
  from its working directory. If `longhand` is missing from the launcher's
  search path, include the installed binary’s directory on the child’s
  `PATH` where supported. For clients with independent environments offer
  a copyable command with the full executable path and `mcp --project
  <folder>`. Keep machine paths out of generated project files. Never run
  commands found in a project as a setup check.
- Merge missing entries only. Preserve other servers, customized entries,
  comments, unrelated settings and writer-owned skills. Refresh a generated
  skill only if it matches a previously shipped version. Skip unchanged
  writes. Refuse linked paths, malformed files, ambiguous versions and
  concurrent changes. Name the file, explain what was kept and offer
  **Retry** or **Copy MCP settings**. Reuse checked atomic writes so a
  partial setup can safely resume.

**All automatic client changes stay inside the project.** For a
profile-only client show where the writer can paste a snippet. Never edit
the profile, enable trust, install extensions or store secrets. For
Hermes, offer this entry for `~/.hermes/config.yaml`, merging under an
existing `mcp_servers` key. Its
[`workspaceFolder` variable](https://hermesagent.com/docs/reference/mcp-config-reference)
avoids pinning the profile to one novel.

```yaml
mcp_servers:
  longhand:
    command: longhand
    args: ["mcp", "--project", "${workspaceFolder}"]
```

Explain that profile settings may apply to unrelated sessions. The writer
handles any client trust prompts. MCP protects manuscript prose and routes
changes to reviewed entries through proposals. An external tool with file
access can bypass those rules and may send text to its provider. Say this
at setup and in the manual.

## Build and verify

1. **Prove the handoff.** In `crates/longhand`, resolve the active
   `Project::root()` at launch and recheck it after a chooser. Use an
   absolute folder and separate arguments, encode URL values and avoid
   shell command strings. Give a CLI an interactive external terminal
   with a tested directory option. Try [xdg-terminal-exec](https://github.com/Vladimir-csp/xdg-terminal-exec)
   and direct launchers such as Konsole and kitty. Test with a Rust
   stand-in recording its arguments and working directory. Include spaces,
   Unicode, quotes and shell punctuation.
2. **Prepare files independently.** Extend `longhand_core::generated`
   with a preview and apply step per client. Test fresh, existing, moved,
   read-only and customized novels, two clients together, broken markers,
   links escaping the project and a second run with no Git diff. Check that
   setup leaves all client profiles alone. No project format change.
3. **Connect the controls.** Use `Workspace::save_both` before launch.
   Preserve explicit-save editorial drafts and stop on unresolved edits.
   Prevent duplicate starts during handoff. Report launch errors with
   **Choose agent…**. A spawned process alone never earns a “Connected”
   status. Keep the external session independent when Longhand closes.
4. **Check each combination.** Record OS and client version. From a cold
   start and with a different novel open, confirm the folder, instructions,
   skills and `project_info`. Use a sample novel to verify a proposal in
   Project review, attribution in History and unchanged prose. Repeat after
   declining trust and after removing the default executable. Check keyboard
   access, Escape, narrow windows, both themes and both panes. Update the
   Agents, Files and Configuration manual chapters and the design references
   when the feature ships.
