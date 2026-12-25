# Editorial guidelines (milestone 45)

> **Superseded.** Style Sheet, Checks and Review Brief, and Rules and Prose
> Statistics were removed in favor of [Manuscript settings](manuscript-settings.md)
> and [Editorial cleanup and Language Codex category](editorial-cleanup-and-languages/README.md).
> Kept here for historical links.

The narrator remembers the summer of 1157 differently each time. The
writer wants an editor to preserve the inconsistencies and an agent to
keep them in mind when comparing scenes. They also want a list of
spellings to send to the copyeditor.

## One place for editorial decisions

Offer **Editorial** in the binder, collapsed until used, with commands
in Revise and the palette. Create files on first save. Keep them in
project history and archives, outside the compiled book. These decisions
belong to the writer. Editing them requires no agent.

| Document | What goes there | Project file |
|---|---|---|
| Style sheet | Conventions, terminology, spelling, punctuation and exceptions for a human editor or agent | `editorial/style.md` |
| Standing instructions | Guidance for work on this project, such as how to treat the narrator's memory | `editorial/instructions.md` |
| Agent instructions | The writer's own text around Longhand's managed section | `AGENTS.md` |
| [Checks](editorial-checks.md), from milestone 46 | Individual questions to ask on request | `editorial/checks/<id>.md` |
| [Rules](local-rules.md), from milestone 47 | Explicit patterns and counts Longhand can check locally | `editorial/rules.toml` |

The style sheet and standing instructions are ordinary Markdown. Provide
an editor, preview and **Save a copy of the style sheet** for sharing
just that document. A sentence about spelling does not change Harper,
the dictionary or the draft. Offer a link to the existing
[language settings](../editor/language-tools.md) and a way to turn a
convention into an explicit local rule in milestone 47.

### Working beside the manuscript

The five destinations open as documents in the active pane. Use the
same binder IDs in Go to anything, Recent, Back and Forward and the
[second pane](../ui/side-by-side.md). Each pane keeps its own draft.
Changing focus does not publish it. Show the file path and save state
for guidance. Save in place on Save, Ctrl+S or Ctrl+Enter. An external
edit blocks the write and leaves the draft available to copy.

Replacing a dirty document, closing its pane or leaving the project asks
whether to **Save**, **Keep editing** or **Discard changes**. Escape
always keeps the draft. Continue navigation only after a successful save
or explicit discard. Check forms and local rules share these protections.

## What an agent sees

Add **Editorial guidelines** inside the [generated section](../agents/milestone-5.md)
of the novel's `AGENTS.md`. Point to standing instructions for every task
and the style sheet for editorial work. List available checks by name
and stable ID as they are added. Explain how to request one. Leave long
instructions in their project files so the writer edits each in one
place. A list of available checks never starts a review.

Expose the style sheet with `get_style_sheet` and include the standing
instructions in the guidance returned by the MCP server. Keep the
manuscript read-only through MCP. Editorial text cannot grant new tools
or permissions. Editing guidelines never starts an agent. Only
[Open agent](../agents/launch.md) launches an external tool, passing
the project folder. That tool controls what it sends to its provider.

Show the complete `AGENTS.md` in the app. Allow editing before and after
the managed block and show where to change its generated contents.
Preserve both writer-owned regions verbatim across regeneration. Keep
`CLAUDE.md` pointing to `AGENTS.md` on creation and preserve existing
client files.

Refresh on opening and when the list of enabled checks changes, including
changes made outside Longhand. Write only if the generated content
changed. Read the latest disk version first. Report conflicting edits
and incomplete, duplicated or out-of-order markers without overwriting
the file. A failure to refresh leaves the editorial documents usable
and offers a retry.

## Check

Start with an existing novel with instructions on both sides of the
markers. Edit the style sheet, save a separate copy and open it without
the novel. Verify the generated text survives reopening without a new
diff. Try an external edit during a save, a broken marker and a project
without editorial files. Check the MCP output and verify the exported
book contains none of the guidance.
