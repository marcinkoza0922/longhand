# Files and version control
<!-- keywords: git, backup, storage -->

Move or copy the whole `.longhand` folder to keep your writing, research
and history together. Longhand recognizes a project by the `longhand.toml`
file inside, even if you rename the folder. For a single file you can
send or back up, [export a project archive](export.md#project-archives).

New projects use **format 13**. Issues live in `issues/` and suggestions in
`suggestions/`. A text suggestion keeps the original passage alongside
its current position, so you can check a change even after editing the scene.

Longhand opens formats 4 through 17. Opening a project or changing your
screen font leaves the format alone. Saving an issue, suggestion or text
suggestion upgrades an older project to format 13.

To read a scene in a browser, open its HTML file in `manuscript/scenes/`.
Keep the project folder together so the browser can find the images and
`manuscript/longhand.css`. Change shared styles in Longhand. If you edited
the stylesheet elsewhere, move it aside and reopen the project to generate
a fresh copy from your project styles.

Formats 4 and 5 use HTML scenes, with [series](structure.md#writing-a-series)
support in format 5. Format 6 adds [draft formatting](writing.md#draft-formatting),
format 7 adds [templates](structure.md#templates) and format 8 added
planning fields. Format 9 stores events and facts under `codex/events/`
and `codex/facts/`. Format 10 added roles for documents and folders.
Format 11 adds [collation hints](structure.md#levels) and exclusions.
Format 12 adds manuscript images. Assigning the **Section** collation hint
upgrades the project to format 17.

If an older development project contains `findings/` or `proposals/`,
close it and convert a copy from the Longhand source checkout.

```sh
cargo xtask upgrade-review Harbour.longhand Harbour-copy.longhand
```

Open the new folder. The copy includes project history and saved feedback.
It leaves exports and local Git settings, including remotes, in the source
folder. The conversion keeps earlier review logs and
removes the named pass settings.

## The project folder
<!-- keywords: folder structure, directory layout, where is my novel saved -->

| Path | What it holds |
|---|---|
| `longhand.toml` | The project's title, author and settings (see [Configuration](configuration.md#longhandtoml)). Opening this file opens the project. |
| `related.toml` | [Related items](notes.md#related-items) for scenes and Codex entries, from format 16. |
| `manuscript/structure.toml` | The order of [parts, chapters and scenes](#the-manuscripts-structure). |
| `manuscript/scenes/<id>.html` | One scene per file: its details (title, POV, status, …) at the top, then the prose. |
| `codex/types/<type>.toml` | Overlays for the 16 built-in Codex types (icon, visibility, `hidden_fields`, custom fields) and definitions of [subtypes](codex.md#subtypes) (with `parent` and optional `shown_fields`). |
| `codex/<plural>/<id>.md` | Codex entries, such as `codex/characters/mara-voss.md`. |
| `codex/calendars/<id>.toml` | Your calendars. |
| `codex/events/<id>.md` | Events (first-class Codex entries: YAML frontmatter + prose notes). |
| `codex/facts/<id>.toml` | Tracked facts: who knows what, and from when. |
| `threads/<id>.toml` | Plot threads. |
| `issues/<id>.toml` | Problems found in the story: contradictions, plot holes, loose ends (see [Issues](story.md#issues)). |
| `annotations/<scene>.jsonl` | Comments, suggestions, link overrides, reminders, cuts and scene versions, one per line. |
| `entry-annotations/<entry>.jsonl` | Comments and text suggestions on a Codex entry, its fields or Notes. |
| `suggestions/<id>.toml` | Proposed changes to the Codex and Story, including accepted and rejected changes. |
| `stats/sessions.jsonl` | Your writing sessions, one per line. |
| `stats/reviews/<scene>.jsonl` | Dated decisions to [finish or reopen a review](revision.md#reviewing-a-scene), with a hash of the reviewed text on completion. The last valid decision wins, including earlier lines with a pass ID. |
| `snapshots.jsonl` | [Named drafts](#snapshots-and-backups), one per line, with each draft’s ID, date, commit and omitted files. |
| `submissions/` | [Recorded exports](export.md#submissions-and-reader-copies), including the exported passages and the revision they came from. |
| `exports/` | Files you exported (see [Import and export](export.md#the-exports-folder)). It is in `.gitignore`, so exports aren't versioned. |
| `notes/` | Your [notes](notes.md), in Markdown or plain text, in folders as you like. |
| `research/` | Reference material, in any format. Longhand keeps editable pages in History. Use [Import](#adding-research) to add pages and reference files. The binder shows Research below Notes once it contains files. |
| `AGENTS.md`, `CLAUDE.md`, `.mcp.json` | Instructions and settings for AI agents (see [Agents](agents.md#connecting-an-agent)). |
| `.agents/`, `.claude/skills/`, `.codex/config.toml`, `.pi/mcp.json`, `opencode.json` | Skills and server settings added when you prepare an [external tool](agents.md#tools-and-settings). |
| `.gitignore` | Files version control leaves out. |
| `.git/` | The project's history. |

<!-- m7: check against implementation -->
`stats/sessions.jsonl` is written as you write; see
[Writing sessions](goals.md#writing-sessions).

**Start writing…** creates one chapter holding one scene, the Codex's 16
built-in top-level types (plus Main, Supporting and Minor character subtypes)
and its first commit.

Order is kept in `manuscript/structure.toml`, never in file names, so
moving a scene changes one file.

### The manuscript's structure
<!-- keywords: structure.toml, parts file, chapter file -->

`manuscript/structure.toml` lists documents and folders in reading order.

```toml
[[section]]
id = "act-one"
title = "Act One"
level = "folder"
hint = "act"

[[section]]
id = "arrival"
title = "The Arrival"
level = "folder"
in = "act-one"

[[section]]
id = "dockside"
title = "At the docks"
level = "document"
in = "arrival"
scenes = ["dockside"]

[[section]]
id = "set-aside"
title = "Set Aside"
level = "folder"
excluded = true
```

`excluded = true` excludes an item and its subtree from the active draft.
`hint` gives an optional non-enforcing [collation hint](structure.md#levels).
`author` optionally overrides the author for a folder and its descendants.
`level` stores `folder` or `document` on new items, and `in` gives the
parent folder's ID. A document lists its prose file's ID in `scenes`. A scene
file outside the order is an unplaced scene.

## Ids
<!-- keywords: slugs, file names, identifiers -->

Every scene, chapter, part, entry, type, event, fact, thread and calendar
has an **id**: lowercase letters and digits joined by hyphens, such as
`mara-voss` or `the-wedding`. It is the file's name and is also written
inside the file. Ids are made from the title when you create something
("Mara's Letter" becomes `maras-letter`), with `-2`, `-3` added if the id is
taken.

Everything refers to everything else by id: a scene's POV, an event's
participants, a link from the prose. So:

- **Renaming** (changing the title) doesn't change the id, and nothing else
  needs to change.
- **Change ID…** ({workspace::ChangeItemId}) changes the id and the file
  name, and updates every reference to it across the project.
- **Deleting** something leaves references to it in place, and tells you
  how many there are. If what you delete has edits that couldn't be saved,
  Longhand asks about those first, since the history wouldn't have them.

## Editing files outside Longhand
<!-- keywords: external editor, text editor, sync, conflicts, broken file, errors -->

You can edit any file in the project with another program while Longhand
is open; it follows the change. See
[When files change outside Longhand](agents.md#when-files-change-outside-longhand).

If an edited file disappears, choose **Recover edits…** in the status bar.
**Save a copy** writes your edits in a new `Recovered-` folder at the
project root. Project archives include these folders.

A file Longhand can't read (a typo in a TOML file, say) is left as it is
and reported: the status bar counts "file problems"; click the count for
the list of files and what is wrong with each (the terminal Longhand was
started from has them too). Fix the file and Longhand reads it again.

Keys Longhand doesn't know in a file are kept when Longhand saves it.
Comments in TOML files are not: when Longhand writes `longhand.toml`, a
type, an event, a fact or a thread, it rewrites the file in its own layout.
Calendars are the exception; they are saved exactly as you typed them.

## Outside the project
<!-- keywords: config folder, app data, cache -->

Longhand keeps a little outside the project folder:

| Where | What |
|---|---|
| `~/.config/longhand/config.toml` | Your settings (see [Configuration](configuration.md#configtoml)). |
| `~/.config/longhand/keymap.toml` | Your own key bindings (see [Keyboard](keyboard.md#keymap-files)). |
| `~/.local/state/longhand/<project id>/ui.toml` | What was open, where the cursor was, which panels were shown, recent items. Losing it is harmless. |
| `~/.local/state/longhand/<project id>/backups.toml` | When and where Longhand last saved, archived and pushed on this device. |

`<project id>` is the `id` in `longhand.toml`, so moving or renaming the
project folder keeps your place.

## Version control
<!-- keywords: backup, versions, snapshots -->

Every project is a git repository. You don't need to know anything about git
to use Longhand: it commits your work for you. If you do know git, the
project works with all the usual tools. The commands for it are under **File
› Version Control**.

### When Longhand commits
<!-- keywords: autosave, auto commit, snapshot, backup -->

- after you stop writing for five minutes. If either pane has an unsaved
  Codex entry, the entire commit waits until you save or discard the edit.
- when you quit, or open another project;
- before deleting a scene, an entry, a type, an event, a fact, a thread or a
  calendar, and before replacing all, restoring a version or accepting an
  agent's suggestion, so what was there stays in the history (if that commit
  fails, nothing is changed and the status bar says so);
- when you change an ID, rename a note or move a note or folder, so you
  can follow each change of path in History,
- whenever you run **Checkpoint…** ({workspace::Checkpoint}), with an
  optional message describing the moment ("Finished the first draft").

Each commit holds the whole project as it was. Its message says what
changed ("Edited scene dockside; added scene first-night; updated 2 other
files"), or is your checkpoint message, followed by the list of files. The
status bar shows the last commit.

A folder in the project that is a git repository of its own, such as a clone
in `research/`, is versioned as plain files: its own history isn't included.

Commits are attributed to the git name and email you have configured, or
otherwise to the project's `author`. Agents' work is committed separately,
under the agent's name (see [Agents' commits](agents.md#agents-commits)).

### History
<!-- keywords: versions, undo, revert, roll back, diff, older version -->

Choose **History** on the status bar or press {workspace::ShowHistory}
to open it in the editor area. Press the same keys to go back. History lists
the project's commits, newest first: when, who, and what. An agent's
commits carry an **agent** badge.

In a narrow pane the comparison takes the full width. Use **Back to
list** or `Backspace` to browse and click a commit or press `Enter` to
see the comparison again. The **Snapshots** menu holds both snapshot commands.

- **This document** lists the commits that changed the open scene, entry,
  type, event, fact, thread, calendar, note or research file. **Whole project** lists every
  commit. Switch with the buttons above the list, or `s` in History.
- Beside the list, This document shows what the selected commit changed
  in the document (**Changes in this commit**), or how that version
  differs from the document now (**Compared with now**); `d` switches.
  Whole project lists the files the commit added, changed and deleted;
  click one to open it.
- **Restore this version** ({workspace::RestoreVersion}) restores the open
  document from the selected commit. Longhand saves the current version
  in History first so you can restore it later.
- History follows commits made outside the app, such as an agent's, while
  it is shown. It lists the latest 1,000 commits.

### Finding a version under an earlier name
<!-- keywords: renamed, moved, earlier ID, restore, ambiguous -->

A title change keeps the same file. After **Change ID…** or a folder move,
look in **This document** for both paths at the change. **Compared with now**
uses the current ID. For a research file you can compare sizes and see
whether the contents are identical.

Longhand remembers moves you make in the app. For older commits or moves in a file
manager, it looks for a unique match in the same commit. If several
files match, History marks the last row it could trace. You can check
**Whole project** for earlier files. Reusing a deleted name starts a
new history.

Restoring keeps the current path and ID. If Longhand cannot verify the
document or its references, **Open as a copy…** lets you inspect that
revision in a [separate project](#snapshots-and-backups).

### Snapshots and backups
<!-- keywords: named draft, recover, compare drafts, copy, backup status, previous version -->

In History or **File › Version Control**, choose **Save snapshot…**
({workspace::SaveSnapshot}). Give the draft a name you’ll recognize,
such as “For Jo in April”. Longhand saves both panes and commits outstanding
changes first. You can give the same draft several names. You can also
name a draft [while exporting](export.md#the-export-dialog).

Open **Snapshots and backups…** ({workspace::ShowSnapshots}) to find
these drafts, newest first, even after they drop out of the last 1,000
commits. Check the list of held-back and ignored files under each name.
You’ll need another way to recover those files.

For a [recorded export](export.md#submissions-and-reader-copies), check
the book, chapters, word count and format. **Mark as sent** saves
your confirmation and the time. Longhand never sends the file.

- **Compare with current draft** saves your work, then groups added,
  moved, changed and removed scenes in reading order. Choose **Show diff**
  for the earlier text (−) and current text (+). A moved scene can have
  edits too. Changes to other files, including annotations, appear separately.
- **Open as a copy…** asks for a new folder outside the open project.
  Longhand checks the copy before opening it. It has the earlier prose,
  annotations and Codex, with the links between them intact. It gets
  its own project ID, local settings and history, with no remote or
  inherited snapshots. The original project stays in its folder.

The top of the dialog shows this device’s **last local save**, **last
project archive** and **last push** separately. Check the time, destination,
files left out and any later failure. Local saves write to your project
folder. A push sends only committed versions. A snapshot depends on the
history in that folder, so losing the folder can cost you all its drafts.

For your first backup, choose **Export project archive…**, turn on
**Include history** to keep earlier drafts, and save on a different
drive. An archive beside the project may be on the same disk. Use
**Open project archive…** to [unpack it in another folder](export.md#opening-an-archive)
and check it. The recovered project keeps its identity. If a draft
says **History unavailable**, open the original project or an archive
that includes its history.

### Undoing an agent's task
<!-- keywords: revert ai, undo ai, roll back -->

Each agent task is one commit. To undo one, select it in History and use
**Undo this agent task** ({workspace::UndoAgentTask}). Longhand says what
will happen to each file before it changes anything:

- a file still as the agent left it goes back to how it was before the
  task, and a file the agent added is deleted;
- an annotations file is merged: the agent's comments go, and yours,
  including replies written since, stay;
- any other file you changed since is left as it is, and listed.

Your work is committed first, and the undo is a commit of its own, so the
agent's commit stays in the history.

### Remotes and pushing
<!-- keywords: gitlab, backup, sync, cloud, upload -->

To keep a copy of the project elsewhere (GitHub, a server, another
disk), open **Version control settings…** (the Version control page of
[Project settings](settings.md#manuscript-settings)) and enter a **Remote**: an
SSH URL such as `git@github.com:me/novel.git`, an HTTPS URL, or a folder;
it is set when you press Enter or leave the field. It is the repository's
`origin`, so git sees it too.

**Push** sends the project there. Turn on **Push after each commit** to push
whenever Longhand commits (`auto_push` in `longhand.toml`); agents' commits
go with your next push. The status bar shows "Pushing…", then "Pushed to
origin" or "Push failed", with git's message in its tooltip; pushing never
interrupts your writing.

Pushing runs `git` itself, so it uses your own SSH keys, agent and
credential helpers. It never asks for a password, a key's passphrase or
whether to trust a new host: set up a key (loaded in your SSH agent, if it
has a passphrase) or a credential helper first, and connect once with git
or ssh to accept a new host. Remotes need Git. You can always write and
save locally while offline.

### Check for changes
<!-- keywords: git, fetch, pull, merge, rejected push, conflict, sync, origin -->

If a push fails because you worked on another computer, choose **File ›
Version Control › Check for Changes**. This fetches the same branch you
push to. It leaves the open documents alone. The preview includes local
edits already saved to disk, even between commits.

- **Local** is this computer. **Incoming** is the copy on the remote.
  The list shows what each changed and the commits on each side. Select
  a document or use the arrow keys to compare versions. Press `1` for
  the differences, `2` for the proposed result, `3` for the local version
  or `4` for the incoming version. On either version, **Save a copy…**
  writes a new file outside the project so you can inspect it separately.
- **Fast-forward** updates to the incoming revision when you have no
  changes of your own. If only this computer has new work, use
  **Checkpoint…** for any outstanding edits and **Push**.
- If both changed, read the **Proposed result**. Where changes overlap,
  choose **Keep local** (`L`) or **Take incoming** (`I`) for that
  document. Check the resulting text and scene order. The choice covers
  all disputed passages in the document. Separate edits to other
  paragraphs and separate comments are kept. If both computers added
  scenes in the same place, choose which group comes first.
- Choose **Apply merge** or **Fast-forward** (`Ctrl+Enter`) to confirm.
  **Close** or `Escape` cancels the preview. Automatic pushes pause
  during review. After merging, push the result if automatic pushes
  are off.

Longhand checks the combined project and saves both panes before applying.
If the files or either revision changed, close the preview and check
again. Move aside any untracked file occupying an incoming name. A
different project or unrelated history needs a different remote.

Find **Before update from origin** in **Snapshots and backups** on this
computer. This automatic snapshot stays with local Git history. You can
compare it or open a copy. If the app closed mid-update, reopen the
project to recover. If a file changed again during recovery, keep a
separate copy of that edit before restoring the expected version.

### Adding research
<!-- keywords: pictures, photos, attachments, references -->

Choose **File › Import › Document…** to bring in writing or **File › Import › Files…**
for images, PDFs, EPUBs, recordings and other files. You can also use **+ › Add files…**
or drop files onto Notes or Research. A folder receives files directly.
A page or file adds them to its parent folder. Check the destination and
the action for each file before adding it.

- **Copy** keeps the originals and adds independent copies. Markdown and plain text become editable pages. Plain text keeps punctuation literal. Files added through **Attach file…** remain references. A name already taken gets a number.
- **Link** keeps the originals in place. The chain marks linked files. Each computer needs its own permission to open them.
- **Move** removes the originals after copying and verifying them. Binder undo cannot return them to their old locations.

For Word, OpenDocument and Rich Text, Notes starts with **Convert to
editable page**. Research starts with your Copy or Link preference. Check
the Markdown preview and warnings. The page keeps its headings. Leave
**Attach original file** selected to keep an unchanged project copy beside
the page. Page edits never change the original. Snapshots and pushes omit
the reference file's contents. **Move unchanged files…** instead moves the
originals after a separate confirmation.

Select a Word, OpenDocument or Rich Text reference to preview it.
**Open file** uses the system application. **Create editable page…** can
attach the existing reference. **Import into manuscript…** asks for a
position and opens the split preview. Both leave the reference in place.

**Delete file…** deletes a project copy. **Remove link…** leaves the
external original in place. Check the warning for files History cannot
recover and for attachments or related links that will point to missing
items. To detach a file from just one page, use **Remove attachment**
on that page. The file stays in the binder.

Use **Cancel import** in the status bar to stop before the next file.
Longhand keeps completed imports. Under **Settings › Images**, choose
the preferred action and whether to confirm large drops.

If a drive has moved, open a missing link and choose **Locate folder…**.
Choose the folder that corresponds to the link's parent in the binder.
Review the matches and choose **Reconnect** to update every page that
uses those files. Unmatched links stay unavailable.

If History cannot save a move, choose **Retry commit** in the status bar.
Longhand checks the saved files and completes the move on reopening.

Enabling attachments or links upgrades the project to format 14. Save a
backup of each checkout before updating it. History keeps earlier commits.
New snapshots and pushes track page text, file names and attachments. Back up the
reference bytes separately or use a project archive.

**Research** appears below Notes in the binder. Use **+** on a folder to
add files there. The binder filter finds files and folders, including
those imported from Scrivener. You can move files in your file manager.
Longhand refreshes the list and skips symbolic links.

Icons beside binder items distinguish web pages, text, pictures, recordings,
PDFs, EPUBs and other files. Select a file for its format, location and size.
If Longhand can’t preview the file, a centred card shows these details
and grows to fit your notes. Choose **Open file** to use your system’s
default app for that file type. For a linked file, this opens the original.
Only open files you trust.
Choose **Add notes…**, write about the file and save. Use **Edit notes…**
to change or clear them. Longhand keeps these notes in the project and
leaves the original file untouched.

For pictures, audio and video, **Add notes…** or **Edit notes…** appears
beside the filename. The line below shows the format, size when available,
location and whether a snapshot can recover the file. For pictures it also
shows the dimensions and whether the picture serves as a cover.
If a cover moves outside Longhand, check
**Project settings › Export** to select it again. Right-click and choose
**Open in right pane** or **Open in left pane** to keep the draft in view. Use **Show in folder**
to find a PDF or any other file on disk.

The file view tells you whether a new snapshot can recover the file.
[Held-back](#large-files) and excluded files need a separate backup or
a [project archive](export.md#project-archives).

### Playing recordings

Select a recording in Notes or Research to load it paused. Press **Enter**
to focus the player or **Ctrl+Enter** to keep the draft beside it.
After reopening a project or returning with Back, choose **Load recording**.

For audio recordings, Longhand shows embedded JPEG or PNG album art
when available. The visualizer shows the last two seconds of sound as
you listen. Choose **More… › Hide visualizer** or **More… › Show visualizer**.
Longhand remembers the choice for this project on this device. With
reduced motion enabled, the visualizer starts hidden.

Click the video to play or pause it. A translucent play symbol appears
when paused. Use **−** and **+** beside **Volume** to change the level
by five percentage points, or click **Volume** to enter a value from
0 to 100. **No playable audio track** means the video has no sound
track or Longhand can’t decode it.

Video fits the available space without cropping. To keep small videos
at their original size, choose **More… › Original video size**. Choose
**More… › Fit video to pane** to enlarge them again.

Use the arrows beside Play to skip five seconds. You can play from the
beginning during **Checking recording…**. Longhand checks the contents
before offering a saved position or letting you save a new observation.
Position, volume and speed stay on this device. If you change the volume,
speed or position during the check, Longhand keeps your changes and
offers **Resume at** when there’s a saved position.

Longhand uses the sound device’s reported delay to time playback and
observations. If the device disconnects, check your sound output and
choose **Retry**. If the recording drive stops responding, copy any
unsaved observation before closing its form. Reconnect the drive and
choose **Retry**. Use **Locate…** if the file moved.

| With the player focused | Action |
|---|---|
| Space | Play or pause |
| Left, Right | Skip five seconds |
| Home, End | Go to the beginning or end |
| G | Go to time… |
| M | More… for volume, speed, subtitles and observations |
| A | Add observation… |
| I, O | Start and end a range |

Drag the seek bar to preview a time and release to jump. Escape cancels.
Click the elapsed time to enter seconds, minutes and seconds, or hours,
minutes and seconds. For example, `1:05.250` means 65¼ seconds.

Switch to the draft with **F6**. Keep listening even when a narrow
window or focus mode hides the recording. Use **Media** or
the command palette to control playback while writing. These commands
start without shortcuts. Assign them in **Settings › Keyboard**.
With two recordings open the active pane takes priority. Playing one
pauses the other. Closing the pane or replacing its document stops playback.

#### Observations and ranges

Choose **More… › Add observation…** to capture the current moment.
Correct the time if needed, enter the observation and press **Ctrl+Enter**.
For a passage, choose **Start range** and then **End range…**. Use
**Observations…** to search by text or time. Enter selects the observation
and pauses at its start. **Replay range** plays it once. **Loop range**
repeats a passage of at least half a second. Choose **Stop loop** to finish.
Use **More…** to edit or remove the selected observation.

#### Transcripts

Use **More… › Import transcript…** to preview a UTF-8 SRT or WebVTT file
up to 2 MiB and 10,000 cues. Use plain text without styling or cue settings.
Overlapping speech is fine. Confirm to keep one transcript per recording
version. The first import upgrades the project to format 15. Older versions
of Longhand cannot open it. **Transcript…** searches the text and jumps
to a cue. Choose the transcript under **More… › Subtitles…** to follow
along. Embedded plain text subtitles are available there too. Use **More…
› Remove transcript…** to remove the selected transcript.

Longhand stores observations in `item-links/` and transcripts in
`transcripts/`. Both enter History, pushes and archives, even when
you omit linked recordings. Import only material you want to share with
everyone who receives the project. Playback and transcript search run
locally. Removing text leaves earlier revisions in History. To retrieve
it, select an earlier revision in **History** and choose **Open as a copy…**.
Before deleting a recording, Longhand checks that History saved any
observations and transcripts that would be deleted with it. If the check
fails, review ignore rules and **Large files…** before trying again.
Back up recordings separately or include them in a project archive.

If a recording disappears, read and copy saved text in the file pane.
Use **Locate…** to reconnect it. For a local recording choose an
unassigned file inside Notes or Research. **Other versions** keeps text
from a different recording available without jumping to the wrong time.
You can still edit observation text offline.

#### Linux playback setup

If you build Longhand from source, use `cargo xtask run --release` to
build the editor and matching player together and start Longhand.

Install the matching `longhand-player` beside Longhand, Bubblewrap,
GStreamer with the base, good, bad and libav plugins, and the PulseAudio
client libraries. Use PulseAudio or PipeWire with PulseAudio support.
For H.264, install OpenH264 if your libav package omits that decoder.
Run `longhand-player --check` to find missing GStreamer components.
Playback needs permission
to create isolated user namespaces. Supported files include seekable
PCM WAV, MP3, FLAC, Ogg Vorbis, M4A with AAC, MP4 with H.264 and optional
AAC, MP3 or Opus, and WebM with VP9 and optional Opus or Vorbis.
On other platforms and when
playback is unavailable, you can still open the file details and saved text.

### Search within a reference

In Notes or Research, open a PDF, EPUB, DOCX, ODT or RTF file.
Choose **Find…** or press Ctrl+F. In Vim and Helix, press **/**.
Enter a word or phrase, then choose a result with the arrows and Enter.
Search ignores case. For DOCX, ODT and RTF, it searches the Markdown
preview and highlights the match.

Press F3 or Shift+F3 to move to the next or previous result.
In Vim and Helix, use **n** or **N**. The results wrap around.

### Reading EPUBs
<!-- keywords: EPUB, ebook, e-book, reader, chapters, contents, text size, find -->

Open an EPUB in Notes or Research. To read beside the draft, right-click
the book and choose **Open in right pane** or **Open in left pane**.
The text wraps to fit the pane. Section numbers follow the book’s reading
order and can include a cover, title page and other front matter.

- Choose **Previous** or **Next** (Left or Right) to change sections.
  Select the section number or press **G** to go to a section by number.
  Home and End open the first and last sections.
- Scroll with the wheel, Up and Down, or Page Up and Page Down. The page
  keys also cross section boundaries.
- Choose **Contents…** (**O**) to jump to a heading. **Find…**
  lists matching passages throughout the book. Choose one with the arrows
  and Enter. Escape clears the highlight. Drag across text to select it
  and press Ctrl+C to copy.
- Use **−** and **+** (keys **−** and **=**) to change the text size.
  Select the size or press **0** to reset it.

Longhand remembers your paragraph and text size on this computer.
Reopen a linked book to see changes. A changed book starts at the beginning.
Choose **File details and notes** for file actions and notes on the book.

The reader opens unprotected EPUB 2 and 3 books up to 128 MiB. It displays
text, basic formatting and embedded pictures. Large or unsupported pictures
may appear as descriptions. Scripts and external resources stay off.
For a fixed layout, the publisher’s styling or a book too large to display,
choose **File details and notes** and **Open file** to use your default app.

### Reading PDFs
<!-- keywords: PDF, page number, outline, scanned document, PDFium, annotations, highlights, OCR, Tesseract -->

Open a PDF in Notes or Research to read it directly. Choose **File details and notes**
for the location, snapshot coverage and notes about the whole document.
Choose **Hide details** to return to the full reader. To read beside the draft, right-click
the file and choose **Open in right pane** or **Open in left pane**.

- Use **Previous** and **Next** or Page Up and Page Down. Select the page
  number or press **G** to jump. Home and End go to the first and last
  pages. Page numbers include the cover and front matter.
  Longhand remembers the last page on this computer. A changed file
  starts on page one. Reopen a linked file to see external changes.
- Zoom with the wheel or **−** and **=**. Drag or use the arrows to pan.
  **Fit** (**0**) shows the whole page again.
- Choose **Outline…** (**O**) to jump to a heading, if the PDF has an
  outline. **Find…** lists pages containing a word or phrase.
  Choose a result with the arrows and Enter. Use **Page text…** (**T**)
  to select and copy text. Check quotations against the page, especially
  for columns.
- Choose **Annotate…** (**M**) to add a pin (**P**), rectangle (**B**),
  arrow (**A**) or **Highlight region** (**L**). Click the pin location,
  the two ends of the arrow or opposite corners of a region. With the
  keyboard, pan with the arrows and press Enter at each point. Escape
  cancels placement. Add an observation and press Ctrl+Enter to save.
  A highlight can be left without an observation.
- Save a named view with **V**. Use **Annotations…** (N in Standard) to find a
  view or mark across pages. Select a mark to edit its text (**E**) or
  remove it (**D**). **H** hides or shows marks. Longhand keeps these
  details in the project and leaves the PDF untouched. The first save
  may require upgrading to format 14. Marks from an earlier version
  remain in the list but stay off the new pages.
- For a scan, choose **OCR page…** (**X**) to recognize English text
  locally. Install Tesseract with English data and make sure Longhand
  can find `tesseract` on PATH. Check the result against the scan.
  **Page text…** shows the recognized text and **Find…** searches it
  alongside the PDF’s own text. Copy anything you want to keep before
  closing the file. Longhand keeps up to 8 MiB of OCR text in memory
  and drops lower-numbered pages when it needs space.

The PDF reader comes with Longhand on supported platforms.
Longhand makes a temporary copy up to 256 MiB and displays one page at
a time, up to 2,048 pixels along its longer edge. Search reads up to
8 MiB of text. For a locked or unusually large document, or to see finer
detail, use **Show in folder** and open it in a dedicated PDF reader.
For a missing link, use **Locate…**.

### Studying images

Select a picture in Notes or Research. Drag to pan or use the arrow keys.
Roll the wheel over a detail to zoom there. Use **−** and **+** (or the
**−** and **=** keys), **Fit** (**0**), **100%** (**1**) and **Rotate**
(**R**). **More…** (**M**) includes **Fullscreen** (**F**). Longhand
remembers your position on this device.

- Choose **More… → Add pin** (**P**) and click a detail. For **Add rectangle**
  (**B**) or **Add arrow** (**A**), click both corners or the start and tip.
  With the keyboard, pan to put each point in the center and press Enter.
  Escape cancels placement. Type your observation and press Ctrl+Enter.
- Select a mark to read it. **More…** lets you edit or remove the selected
  detail, or hide all marks (**H**). Select a rectangle and choose **More… →
  Save rectangle as crop** (**C**) to save a separate PNG in the same folder.
  The crop keeps its source name and region. Rotation and marks stay
  out of the saved pixels.
- Choose **More… → Save view…** (**V**) to name the current position.
  **Find…** (**/**) searches this image’s observations and views. Select a
  result to return to it. Longhand reloads an open project image when it
  detects a change on disk. If you replace a linked image, reopen it. Earlier
  observations remain readable but their marks stay hidden until the
  original bytes return.
- Right-click a folder and choose **Browse folder images…** or press **G**
  in an image. Use the arrows and Enter to open a thumbnail. Page Up and
  Page Down change pages.

The first saved detail can require the same format 14 upgrade as attachments.
Before deleting an image, PDF or folder, Longhand checks that History saved
the annotations and named views that would be lost. To recover them, select
the earlier revision in **History** and choose **Open as a copy…**.
Include the images and crops in a project archive
to back up their contents. The viewer shows the first frame and accepts up
to 128 MiB, 40 million pixels and 65,536 pixels per side. For larger files,
use **Show in folder** to open the original in another application.

### Image import settings

For images (PNG, JPEG, WebP, GIF, BMP, TIFF), Longhand asks two separate
questions, because images make the history large for good:

- **Format**: keep it as is, or convert it to **WebP** (smaller than JPEG
  at the same quality, and keeps transparency) or **JPEG** (transparency
  becomes white; the dialog warns you).
- **Resolution**: keep it, or scale it down to at most 2560, 1920 or 1280
  pixels on the long edge. Images are never made larger.

Each image's line shows its size before and after, such as `map.png:
3840×2160, 24 MB → WEBP 1920×1080, 380 KB`. **Don't ask again** saves an
answer as your default (`[images]` in `config.toml`, see
[Configuration](configuration.md#images)). Animated images, SVG and PDF
files are copied as they are.

### Large files
<!-- keywords: file size, big files, git lfs, too big, size limit -->

Large files, such as images in `research/`, would make the history big
forever once committed, so Longhand holds back files over a limit from its
commits:

- any file larger than `max_file_mb` (10 MB by default);
- binary files beyond a total of `max_binaries_mb` (200 MB by default).

Held-back files stay in the folder but aren't versioned. The status bar
says how many there are; click it, or run **Large files…**, to see them,
largest first, and choose for each:

- **Shrink…** (images): the image questions above, for the project's copy.
  If it's the e-book's cover, the cover setting follows its new name.
- **Commit anyway**: adds its path to `allow_large`.
- **Leave out** adds it to `.gitignore`. It stays in the folder and in
  project archives. Commits, snapshots and pushes leave it out.

Set size limits and **File size exceptions** under [Project settings](settings.md#manuscript-settings)
› **Version control** or in `longhand.toml`.

```toml
[versioning]
max_file_mb = 10
max_binaries_mb = 200
allow_large = ["research/harbour-map.png"]
```

A file that is already committed is never held back.
