# Version control

Every project is a git repository, managed through `gix`. The writer doesn't
need to know git is there, and it still works with normal git tooling.

- [In the app (milestone 9)](milestone-9.md): the History view, undoing an
  agent task, remotes, adding images and the list of large files.

**Automatic commits** happen:
- when a session ends or the app closes;
- after N minutes idle following edits;
- before and after each agent task (`begin_task` / `end_task`, or after an
  idle timeout in the MCP server);
- before a change that deletes or replaces files: deleting, replacing all,
  restoring a version, undoing an agent task, accepting a proposal. If that
  commit fails, the change isn't made (`Workspace::commit_first`). A
  document with edits that can't be saved asks about those before it is
  deleted (`ask_to_delete`), since the commit wouldn't have them;
- on demand ("Checkpoint…", with an optional message).

Before each web source change or excerpt deletion in either root, flush
observations and verify the exact previous page at HEAD. An unchanged
checkpoint qualifies only when the blob matches byte for byte. Missing
History, omitted pages and failed saves stop the change and leave the
proposal available for retry. Each excerpt retains its local source
snapshot. Recover structured changes through History and prose edits
through Undo. Creation and all structured writes schedule idle and close
commits.

Deletion confirms one excerpt ID against the reviewed snapshot. A failed
checkpoint leaves the confirmation available for retry. Once the write
publishes, consume the confirmation even if verification fails. Report the
conflict and require a reload before another deletion.

Git and project archives include the entire bookmark page, including
private addresses and quotations. The attachment record travels separately.
Show a line diff of the complete page. Restore the selected bytes at the
current path, retaining current attachments. Offer an independent project
copy for damaged blocks, incompatible page kinds or uncertain identity.
Merge observations by line and keep each header intact. Require a choice
when both sides changed the header differently. Validate the selected page
before installation. Web addresses do not count as linked media.

Commit messages are readable ("Edited 3 scenes: dockside, …").
Agent commits have the agent as their author, which makes them easy to spot
and to revert.

**History UI**: a per-scene history with diffs, restore, and "undo this agent
task".

**Remotes**: optional, set up in project settings. When a remote is
configured, Longhand can push on demand and, if enabled, automatically after
commits. Push failures are reported without interrupting your writing.

Push and Check for changes **run the system `git` binary**. Local saves and
history use `gix`. This way remotes use the writer's own SSH config, SSH agent and
credential helpers, with no authentication code of Longhand's own. If `git` isn't
installed, remotes are disabled and the settings screen explains why.

[Snapshots and backups](../improvements/snapshots-and-backups.md) adds
named drafts, independent copies and backup status in milestone 31.
[Research and history](../improvements/research-and-history.md) adds the
research browser and earlier paths in milestone 39.
[Fetch and merge](../improvements/fetch-and-merge.md) adds Check for changes in milestone 40.

## Images and large files

In format 14, Git tracks reference records and editable pages. See
[History and backups](../improvements/notes-and-research/files.md#history-and-backups).
Manuscript artwork keeps its existing size checks.

**Adding images.** Copy offers conversion. Link and Move preserve
the original bytes. When copying an image, Longhand asks two
**separate** questions, because a writer may accept one and not the other:

1. **Format**: keep it as is, or convert to WebP or JPEG.
   - The default keeps the original. WebP keeps transparency.
   - Converting an image with transparency to JPEG shows a warning first.
2. **Resolution**: keep it as is, or scale it down to a chosen maximum size
   (e.g. 1920 px or 1280 px on the long edge). Images are never scaled up.

The dialog shows the original and estimated sizes for each choice, for example
"`map.png`: 3840×2160, 24 MB → WebP 1280×720, ~180 KB". It also states that
only the project's copy is affected.

Both answers can be remembered: "always do this" or "don't ask again" sets
defaults in the config, and these can be changed later.

```toml
# ~/.config/longhand/config.toml (also overridable per project)
[images]
convert = "ask"          # ask | keep | webp | jpeg
downscale = "ask"        # ask | keep | <max long edge in px>, e.g. 1920
quality = 85
```

Vector formats (SVG) and PDFs aren't converted.

**Size limits.** Binaries are committed like everything else, as long as they
stay within limits set in `longhand.toml`: one for a single file and one for
the total size of all binaries. The defaults are to be decided, around 10 MB per
file and 200 MB in total.

The check runs **before a file is first committed**, because shrinking a file
after it has been committed doesn't make the repository smaller; the
original stays in git history.

- Files that exceed a limit are **held back from automatic commits**, and the
  writer sees a list of the largest files.
- For each one the options are: shrink it (images only, the same two
  questions as above), commit anyway, or exclude it with `.gitignore`. An
  excluded file stays in the folder and travels with a project archive.
  Snapshots and pushes leave it out.

**Repositories inside the project** (a clone in `research/`) are versioned as
plain files, without their `.git`: git allows no such name in a tree, and one
would make every commit fail.
