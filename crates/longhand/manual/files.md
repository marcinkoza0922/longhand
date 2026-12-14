# Files and version control

A Longhand project is an ordinary folder of text files. Everything that
matters is in it, in formats you can read and edit with any text editor,
and Longhand keeps it all under version control so nothing is lost.

## The project folder

| Path | What it holds |
|---|---|
| `longhand.toml` | The project's title, author and settings (see [Configuration](configuration.md#longhandtoml)). Opening this file opens the project. |
| `manuscript/structure.toml` | The order of chapters and scenes. |
| `manuscript/scenes/<id>.md` | One scene per file: its details (title, POV, status, …) at the top, then the prose. |
| `bible/types/<type>.toml` | Entity types: the fields each kind of entity has. |
| `bible/<plural>/<id>.md` | Entity sheets, such as `bible/characters/mara-voss.md`. |
| `timeline/calendars/<id>.toml` | Your calendars. |
| `timeline/events/<id>.toml` | Events. |
| `knowledge/<id>.toml` | Facts: who knows what, and from when. |
| `threads/<id>.toml` | Plot threads. |
| `annotations/<scene>.jsonl` | Comments, suggestions and link overrides for a scene, one per line. |
| `proposals/<id>.toml` | Changes agents proposed to your records, waiting for review. |
| `stats/sessions.jsonl` | Your writing sessions, one per line. |
| `exports/` | Files you exported (see [Import and export](export.md#the-exports-folder)). It is in `.gitignore`, so exports aren't versioned. |
| `notes/`, `research/` | Your own notes and reference material, in any format. Longhand creates these folders and versions what you put in them, but doesn't show them in the app yet. |
| `AGENTS.md`, `CLAUDE.md`, `.mcp.json` | Instructions and settings for AI agents (see [Agents](agents.md#connecting-an-agent)). |
| `.gitignore` | Files version control leaves out. |
| `.git/` | The project's history. |

<!-- m7: check against implementation -->
`stats/sessions.jsonl` is written as you write; see
[Writing sessions](goals.md#writing-sessions).

A new project starts with one chapter holding one scene, the default entity
types (character, location, item, faction and concept) and its first
commit.

Order is kept in `manuscript/structure.toml`, never in file names, so
moving a scene changes one file.

## Ids

Every scene, chapter, entity, entity type, event, fact, thread and calendar
has an **id**: lowercase letters and digits joined by hyphens, such as
`mara-voss` or `the-wedding`. It is the file's name and is also written
inside the file. Ids are made from the title when you create something
("Mara's Letter" becomes `maras-letter`), with `-2`, `-3` added if the id
is taken.

Everything refers to everything else by id: a scene's POV, an event's
participants, a link from the prose. So:

- **Renaming** (changing the title) doesn't change the id, and nothing else
  needs to change.
- **Change ID…** ({workspace::ChangeItemId}) changes the id and the file
  name, and updates every reference to it across the project.
- **Deleting** something leaves references to it in place, and tells you
  how many there are.

## Editing files outside Longhand

You can edit any file in the project with another program while Longhand
is open; it follows the change. See
[When files change outside Longhand](agents.md#when-files-change-outside-longhand).

A file Longhand can't read (a typo in a TOML file, say) is left as it is
and reported: the status bar counts "file problems", and the details are
printed in the terminal Longhand was started from. Fix the file and
Longhand reads it again.

Keys Longhand doesn't know in a file are kept when Longhand saves it.
Comments in TOML files are not: when Longhand writes `longhand.toml`, an
entity type, an event, a fact or a thread, it rewrites the file in its own
layout. Calendars are the exception; they are saved exactly as you typed
them.

## Outside the project

Longhand keeps a little outside the project folder:

| Where | What |
|---|---|
| `~/.config/longhand/config.toml` | Your settings (see [Configuration](configuration.md#configtoml)). |
| `~/.config/longhand/keymap.toml` | Your own key bindings (see [Keyboard](keyboard.md#keymap-files)). |
| `~/.local/state/longhand/<project id>/ui.toml` | What was open, where the cursor was, which panels were shown, recent items. Losing it is harmless. |

`<project id>` is the `id` in `longhand.toml`, so moving or renaming the
project folder keeps your place.

## Version control

Every project is a git repository. You don't need to know anything about
git to use Longhand: it commits your work for you. If you do know git, the
project works with all the usual tools.

### When Longhand commits

- after you stop writing for five minutes;
- when you quit, or open another project;
- before deleting a scene, an entity, an entity type, an event, a fact, a
  thread or a calendar, so it stays in the history;
- whenever you run **Checkpoint…** ({workspace::Checkpoint}), with an
  optional message describing the moment ("Finished the first draft").

Each commit holds the whole project as it was. Its message says what
changed ("Edited scene dockside; added scene first-night; updated 2 other
files"), or is your checkpoint message, followed by the list of files. The
status bar shows the last commit.

Commits are attributed to the git name and email you have configured, or
otherwise to the project's `author`. Agents' work is committed separately,
under the agent's name (see [Agents' commits](agents.md#agents-commits)).

### Large files

Large files, such as images in `research/`, would make the history big
forever once committed, so Longhand holds back files over a limit from its
commits:

- any file larger than `max_file_mb` (10 MB by default);
- binary files beyond a total of `max_binaries_mb` (200 MB by default).

Held-back files stay in the folder but aren't versioned. The status bar
says how many there are, and the terminal lists them. To commit one anyway,
add its path to `allow_large`; to keep it out for good, add it to
`.gitignore`. Both settings are in `longhand.toml`:

```toml
[versioning]
max_file_mb = 10
max_binaries_mb = 200
allow_large = ["research/harbour-map.png"]
```

A file that is already committed is never held back.

### Going back

Longhand doesn't have a history view yet. To see or restore an earlier
version of a file, use git: `git log` in the project folder lists the
commits, and any git tool can show and restore older versions.
