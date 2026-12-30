# The sample novel

A novel under way, "Harbour": eight scenes in four chapters across two parts,
characters, a calendar of its own, events, facts, threads, findings,
comments, revision marks and six
weeks of writing sessions. A new writer can look around in it before they
have anything of their own (milestone 20).

On the corkboard, open **Part One** and drag **The Night Boat** to the
left half of **Port Calder**. Open the moved chapter and put **The Crossing**
before **The Passenger List**. Press `Backspace` to return to the chapter
cards. Undo twice to restore the original order.

- **Open the sample novel** (`longhand::OpenSampleNovel`) is on the welcome
  screen, in the Help menu and in the palette. The first time it makes the
  writer's copy; later it opens that copy as they left it.
- **The copy is the writer's to change.** It is an ordinary project in
  `$XDG_DATA_HOME/longhand/Harbour.longhand` (`~/.local/share`), so nothing asks where
  to put it, and it is listed in Open Recent like any other.
- **Reset sample novel…** (`longhand::ResetSampleNovel`, in
  the palette) asks, then replaces the copy with a new one, with a new
  history. The old copy is removed only once the new one is complete.
- **It looks current.** When a copy is made, its sessions are moved by whole
  days so the last is today, and its deadline is six months away.

## One source

Harbour uses format 16 for related items. The four files attached to
*Ideas* are original material for the novel. The quay video moves across
the existing Dockside illustration. The bell recording uses synthesised
sound. The pilot’s guide and the office register are fictional documents.
The scenes link to the two timed observations, the highlighted fare and
the full documents. Codex entries link back to the sources.

Its files are in `crates/longhand-core/sample/` and built into the app
(`longhand_core::sample`); a test checks that each file there is listed. The
project around them is made as New project makes one, so it always has the
current default types.

`cargo xtask shot` and `export` use the same files. They need something
wrong to show, so the files have two problems on purpose: an orphaned
comment, and an event and a fact that are stale. `sample::create`, which the
app uses, clears those up after making the copy; `sample::create_with_problems`
doesn't.
