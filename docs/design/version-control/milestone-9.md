# Version control in the app (milestone 9)

How the parts of [Version control](README.md) that milestone 1 left out
work in the app: the History view, undoing an agent task, remotes, adding
images and the list of large files.

## History

**History** opens in the editor area from the status bar or keyboard
(`Ctrl+Shift+H`, `leader H` in the modal keymaps). It lists commits, newest
first, one row each: when (relative today, a date before that), who, and
the summary. An agent's commits show the agent's name with an "agent"
badge (an author whose email ends in `@agents.longhand.invalid`, see
`Author::agent`), so the agent isn't told by color alone.

- **Two scopes**, switched with `s` in History (or the buttons above
  the list): **This document**, the commits that changed the open
  document's file (a scene, an entity sheet, an entity type, a story
  record, a calendar), and **Whole project**, every commit. With nothing
  open that has a file, "This document" says so. The scope is kept in UI
  state. [Milestone 39](../improvements/research-and-history.md#history-across-names)
  adds earlier names and checks the current identity before restoring.
- History is walked from HEAD through all parents, newest first, in the
  background, up to 1,000 commits ("Older commits aren't listed" after
  that). It is reread after each of the app's commits, after the folder
  watcher sees a change, when the view is shown, and when HEAD moves: while
  History is shown, HEAD is checked every 3 seconds, because agents commit
  from the MCP server's process without changing a file then. (Watching
  `.git` made the watcher fire on the app's own commits too.)
- **The detail beside the list.** In This document: a diff of the file,
  drawn like a proposal's (fields, then prose; `diff::entity` for Markdown
  with frontmatter, `diff::record` for story records, by line otherwise).
  `d` switches between **Changes in this commit** (its parent's version
  → this one) and **Compared with now** (this version → the file as it is
  on disk now). In Whole project: the full message and the files the commit
  added, changed and deleted.
- A pane under 620 px wide uses the full width for the diff. **Back
  to list** (Backspace) shows commits and Enter returns to the selected
  comparison. Snapshot actions share one menu.
- **Restore this version** (This document; `Ctrl+Alt+R`, `r` in the modal
  keymaps; a button in the detail). It saves and commits first, so nothing
  is lost, then writes the file as it was in that commit and commits it as
  the writer ("Restored scene dockside to 12 Dec 2026, 14:03"). An open
  scene or sheet reloads in place, as for a change made outside the app.
  Restoring is itself a commit, so it can be undone by restoring again.
- Activating a row in This document toggles the diff's mode; in Whole
  project, it opens the first file the commit changed that the app can
  open.

## Undo this agent task

On an agent's commit (either scope; `Ctrl+Alt+U`, `u` in the modal
keymaps; a button in the detail). An agent task is one commit
([milestone 5](../agents/milestone-5.md)), so undoing it reverses that
commit's changes, file by file, in a new commit by the writer ("Undid
agent task: Build the Codex for chapter 1"):

- A file **as the agent left it** gets its version from before the task;
  a file the agent added is deleted.
- An **annotations file** changed since is merged by id
  (`SceneAnnotations::merge`, with the agent's version as the base): the
  agent's comments go, the writer's replies and newer comments stay, and
  a comment the agent resolved is open again.
- **Any other file changed since** is left as it is. The confirmation
  lists what will happen to each file before anything is written, and the
  status bar reports what was left.

It saves and commits first, as Restore does. The agent's commit stays in
the history.

## Remotes

**Version control settings…** (command palette) is a small dialog:

- **Remote**: a URL (`git@github.com:me/novel.git`, an `https://` URL or a
  path), or empty for none. It is the repository's `origin`, kept in its
  git config, not in `longhand.toml`, so it can also be set with git.
- **Push after each commit** (`auto_push` in `[versioning]`, off by
  default).
- The two size limits (`max_file_mb`, `max_binaries_mb`).

Without `git` on `PATH`, the remote fields are disabled and the dialog
says why ("Remotes need git, which isn't installed"); the limits still
work.

**Push** (command palette, `workspace::Push`) runs `git push
--set-upstream origin HEAD` in the background, with no terminal (stdin
closed, `GIT_TERMINAL_PROMPT=0`, and ssh in batch mode with a connect
timeout unless the writer set an ssh command of their own), so a missing
credential, a passphrase or an unknown host fails instead of waiting: ssh
asks on `/dev/tty`, which closing stdin doesn't stop. The status bar says "Pushing…", then "Pushed to origin" or "Push
failed", with git's message in the tooltip; writing is never interrupted.
A push asked for while one runs waits for it, and only one waits. A
rejected push directs the writer to [Check for changes](../improvements/fetch-and-merge.md).

With `auto_push`, the app pushes after each of its own commits that
created one. Agents' commits go with the writer's next push.

## Adding images

**Add research…** (command palette) picks files; dropping files on the
window does the same. Each is *copied* into `research/`, never moved: a
name already taken gets `-2`, `-3`… before its extension.

Images (PNG, JPEG, WebP, GIF, BMP, TIFF) go through **one dialog** for all
those added at once, with the two separate questions:

- **Format**: Keep as is · WebP (the default) · JPEG. Choosing JPEG for an
  image with transparency shows a warning in the dialog (it is filled with
  white). An animated GIF is always kept as is.
- **Resolution**: Keep as is · at most 2560, 1920 (the default) or 1280
  px on the long edge. Images are never scaled up.
- Each image has a line with its size before and after, such as
  "`map.png`: 3840×2160, 24 MB → WebP 1920×1080, 380 KB". The sizes after
  are exact: each image is converted in the background with the current
  choices, and its line says "…" until that is done.
- "Only the project's copy is changed; the original stays as it is."
- **Don't ask again**, one per question, saves that answer as the default
  in `config.toml`'s `[images]` (`convert`, `downscale`); `longhand.toml`
  can override them per project. When neither question asks, no dialog
  opens.

Conversion uses the `image` crate to decode and resize (Lanczos3), and
`webp` (libwebp, the reference encoder) for lossy WebP at `quality`; JPEG
comes from `image`. A WebP keeps transparency. A converted file gets the
new extension.

Other files, and SVG and PDF files, are copied as they are. The status
bar reports what was added. [Milestone 39](../improvements/research-and-history.md#research-in-the-binder)
adds the Research section to the binder.

## Large files

The status bar's count of held-back files is a button; **Large files…**
(command palette) opens the same dialog. It lists the held-back files,
largest first, with their size and which limit they exceed, and three
actions for the selected file:

- **Shrink** (images only): the image dialog for that one file, which
  converts the project's copy in place. If that changes the name of the
  picture in `[export] cover`, the setting is changed too.
- **Commit anyway**: adds the path to `allow_large`.
- **Leave out**: adds the path to `.gitignore`.

Each action commits again, which updates the list.

## Settled while building it

- *Confirmations.* Restore and Undo this agent task ask first, in an alert;
  the undo's lists what happens to each kind of file and which files are
  kept. Activating a commit in This document switches the diff (`d`).
- *Commit messages.* Adding research commits at once, as "Added map.webp
  to research" (two names, or a count beyond that).
- *Large files* acts on a row's buttons; the dialog follows the
  workspace, so each action's commit updates the list.

- *Crate choice.* `zenwebp` (pure Rust) is AGPL; the other pure-Rust lossy
  WebP encoders are young. `webp` builds libwebp from source with `cc`.
- *What converting leaves alone* (`longhand_core::research`). An image
  that would keep its format and size (Keep, or JPEG to JPEG, WebP to
  WebP, with nothing to scale down) is copied byte for byte rather than
  re-encoded. A camera's orientation (EXIF) is applied before converting,
  since the new file has no EXIF to carry it, and the sizes shown are the
  image as it is displayed. Keeping the format while scaling down a WebP
  re-encodes it lossy, at `quality`.
- *Names.* "Taken" is per file name: adding `map.png` converted to WebP
  next to `map.png` gives `map.webp`, not `map-2.webp`.
