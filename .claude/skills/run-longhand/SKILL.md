---
name: run-longhand
description: Screenshot the Longhand desktop app without opening a window, on a sample project: a scene, an entity sheet, an entity type editor, a story record sheet, a calendar, a story view (timeline, knowledge matrix, thread graph, findings), Progress, the manual or the Export dialog, with keys, clicks, hovering and dragging, to check UI changes by eye.
---

# Running Longhand and looking at it

Longhand is a GPUI desktop app. Tests (`cargo nextest run --profile agent`)
cover behavior; this is for seeing what it looks like.

## How it works

`cargo xtask shot` runs the app under GPUI's test platform with the real
text system and renderer, drawing into a PNG
(`crates/longhand/src/headless.rs`). **No window opens**, so nothing comes
up in front of the writer; it takes about three seconds once built. The app
is the whole app, at 1280 × 820, and follows keys and the pointer.

Each run **starts the app on the item to look at**: Longhand reopens
whatever its UI state file says was open, so the tool writes that file
first, under a private `XDG_STATE_HOME` (the writer's own state is never
touched).

What isn't in such a shot: the title bar, the desktop's scaling and
animations. For those, `--window` opens a real window and shoots it with
KDE's Spectacle. It interrupts whoever is at the machine, so use it only
when the window itself is what you are checking.

## Usage

```sh
cargo xtask shot                                   # the sample scene
cargo xtask shot scene:untitled-scene entity:mara-voss type:faction
cargo xtask shot --out /path/to/dir --view preview entity:mara-voss
cargo xtask shot --project ~/Novels/Mine entity:some-id
cargo xtask shot --new                             # a new novel, with nothing in it
```

The tool is `crates/xtask` (`cargo xtask help`); extend it rather than
adding scripts.

- Each argument is a binder id: `scene:<id>`, `entity:<id>`, `type:<id>`,
  `note:<path in notes/>` (`note:Ideas.md`),
  `event:<id>`, `fact:<id>`, `thread:<id>`, `finding:<id>` (the Findings
  view with it selected), `calendar:<id>` (`gregorian`
  is the built-in one), or `view:timeline`, `view:knowledge`,
  `view:threads`, `view:findings`, `view:progress`, or
  `manuscript:corkboard`, `manuscript:outline`, `manuscript:reading`, or
  `section:<id>` (a part or chapter to read); or `manual:<chapter>[#<section>]` for the manual there
  (`manual:keyboard.md#pickers`; `manual:` alone for its start), or
  `settings:` for Settings (`settings:"Key bindings"` at that page; with
  `--config FILE` for a broken file).
  One launch and one screenshot per item; the tool prints each PNG path.
  **Read the screenshots**: a blank or welcome-screen frame means the item
  didn't open (wrong id, or the project failed to load: see `app.log` in
  the output dir).
- `--out` defaults to a new temp dir; pass the session scratchpad.
- `--view` is the editor view: `source`, `preview` (the default) or `rendered`.
- `--wait` (seconds, default 4) is how long the app gets before the shot, on
  its own clock, which runs fast.
- `--scale 2` draws two pixels for each, to see details.
- `--size 900x500` shoots a smaller (or larger) window than 1280x820.
- `--annotation <id>` shows that annotation of the open scene with its hover
  card (the app reads `LONGHAND_SHOW_ANNOTATION`), wherever it is in the text;
  `--annotation finding:<id>` goes to a finding's first passage.
- `--collapse <keys>` starts those inspector sections collapsed (`scene`,
  `mentions`, `ambiguous`, `annotations`, `orphaned`, `closed`;
  `+closed` expands one), to bring lower sections into view.
- `--keys '<keys>'` presses keys a second after opening (the app reads
  `LONGHAND_KEYS`): keystrokes separated by spaces, text in double quotes
  with `\n` for Enter. E.g. the comment dialog with text in it:
  `--wait 12 --keys 'ctrl-alt-m "Two\nlines"'` (typing takes ~60 ms a key,
  so give it time). Standard keymap keys. On the welcome screen too:
  `welcome --keys f1` shoots the manual there.
  The pointer is in the same script: `click:X,Y`, `right-click:X,Y`,
  `move:X,Y`, and to drag, `press:X,Y move:X,Y release:X,Y` (leave out
  `release:` to see the drag under way). E.g. the binder's menu on a row:
  `--keys 'right-click:60,192'`. Places are pixels from the top left of the
  shot (with `--window`, of the window under its title bar): take one shot
  to find them.
- `--hover X,Y` then puts the pointer there, to see what lights up (the app
  reads `LONGHAND_HOVER`). `--hover 115,16` is the Format menu.
- With `--window`, if shots with `--keys` or `--hover` look as if nothing
  happened, the display may be off (`cat /sys/class/drm/*/dpms`): KWin then
  draws only a window's first frame.
- `--export FORMAT` opens the Export dialog (`ctrl-shift-x`, before any
  `--keys`) with that format chosen: `docx`, `odt`, `epub`, `pdf` or `md`;
  `pdf:manuscript` for a PDF in the manuscript layout. To look at the
  exported files themselves, `cargo xtask export <format>` writes one
  headlessly and prints its path.
- `--import SOURCE` starts an import without the file dialog (the app reads
  `LONGHAND_IMPORT`). A `.scriv` folder opens the Scrivener preview on the
  welcome screen (fixtures: `crates/longhand-core/tests/fixtures/scrivener/
  Harbour.scriv`, `Lighthouse.scriv`); a `.docx`, `.md` or `.txt` file opens
  Import manuscript's split view in the sample project; `sample-md` or
  `sample-docx` generates an eight-chapter manuscript (the DOCX through the
  app's own exporter, with its cover page) and opens it. `--keys 'end'`
  scrolls the result, `--keys 'ctrl-enter'` imports it. Keys don't run on
  the welcome screen. Shots are named `import-<file>-<ext>.png`.
- `--config FILE` starts the app with FILE as its `config.toml`, in a
  private `XDG_CONFIG_HOME` (so the writer's config is neither read nor
  written): e.g. `[focus]\nfullscreen = false` with `--keys 'ctrl-alt-z'`
  to see focus mode in the window, `[editor]\ntypewriter = true`, or a
  Vim/Helix `[keymap] preset`.
- `--external PATH=FILE` (repeatable) writes FILE's contents to PATH in the
  project two seconds after opening, as an agent would (temp file, then
  rename), so the shot shows the app following a change from outside (the
  folder watcher): e.g. an edited `codex/characters/mara-voss.md` with
  `entity:mara-voss` open, or an extra line in
  `annotations/untitled-scene.jsonl` with the scene open.
- `--hide-panels` starts with the binder and the inspector hidden (more
  room for a story view); `--view-state KEY=VALUE` (repeatable) sets what
  a `view:` item remembers, e.g. the thread graph's
  `--view-state event=mara-arrives --view-state thread=smuggling-ring
  --view-state scroll_x=600`, or the timeline's `--view-state order=both`
  / `lanes=pov`. Surer than `--keys`, which are pressed a second after the
  workspace opens and may not show in the first frame.
- `--theme NAME` (repeatable) shoots each item in that color theme (e.g.
  `--theme "Longhand Dark" --theme "Solarized Light"`), set through a
  private `XDG_CONFIG_HOME`, so your own `config.toml` isn't read; the
  file name ends in the theme's slug.
- With `--window`, the tool makes the app's window the active one (a KWin
  script through `qdbus`) and shoots the *active* window: if another
  Longhand is up and that fails, it may be the wrong one, so check the shot.
  Spectacle handles one shot at a time; while another is pending, yours can
  take minutes, or write nothing (the tool retries that a few times).
- The theme follows the desktop only with `--window`; otherwise it is the
  light one unless `--theme` or `--config` says.
- The tool builds `longhand` first and stops each app it starts. Don't
  stop leftovers with `pkill -f <project path>`: that matches the calling
  shell's own command line too.

## The sample project

The sample novel (`longhand_core::sample`, files in
`crates/longhand-core/sample/`; the app's **Open the sample novel** makes the
same one without its deliberate problems) is written over a freshly created
project, so it always has the current default types (a test checks it opens cleanly). It holds:

- characters `mara-voss` (agent-generated, aliases incl. "Miss Voss"),
  `tobin-hale` and `admiral-hale` (both use the alias "Hale", so it's
  ambiguous), location `dockside`, faction `the-tide-guild` (a `members`
  reference);
- five scenes: chapter 1 "Port Calder" has `untitled-scene` ("Arrival",
  POV Mara, with a goal and a synopsis, mentioning all of them) and
  `the-lantern`; chapter 2 "The Admiralty" has `the-summer-house` (a
  flashback to 1157, POV the admiral), `the-audience` and `the-letter`
  (timed relative to an event);
- story records, dated in the project's own calendar `calder`
  (`[timeline] calendar = "calder"`; its epoch lines it up with the
  Gregorian): 8 events (one undated, one relative, fuzzy ones), threads
  `the-inheritance` and `smuggling-ring` (the latter agent-written), facts
  `admiral-is-maras-father` (states for several characters and the
  reader) and `tobin-owes-the-guild`. Event `mara-arrives` and fact
  `tobin-owes-the-guild` are **stale** on purpose (their `source_hashes`
  don't match the scenes), for the stale marks, Review's Stale section and
  Mark up to date;
- Arrival's annotations (`annotations/untitled-scene.jsonl`): comments `c1a7f3`
  (an agent's, with a reply) and `c3d401` (several lines), suggestion `s2c9e1`, a `no-link`
  on the second "Hale", an orphan `o5f312` and a resolved comment. E.g.
  `cargo xtask shot --annotation s2c9e1 --collapse scene,mentions,+closed`;
- goals (`[goals]`: 60,000 words, a deadline six months from today, 600 a
  day, sessions of 500) and 38 writing sessions over six weeks
  (`stats/sessions.jsonl`), moved by whole days so the last one is today,
  for `view:progress`;
- revision passes `trim` ("Pass 1 – trim") and `dialogue` ("Pass 2 –
  dialogue") in `longhand.toml`, and marks of both in Arrival: `v1a004`
  (changed), `v1a003` (empty: deleted text), `v2b001` (added), `v2b002`
  (changed). `--pass dialogue` starts with that pass active (status bar).

That shows links, the ambiguous-name style, the inspector's scene form,
mentions and backlinks, an unreviewed sheet and a type with references.
Add files to `crates/longhand-core/sample/`, and to the list in
`crates/longhand-core/src/sample.rs`, when a feature needs more to show.
Writers see them too.
