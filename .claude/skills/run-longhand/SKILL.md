---
name: run-longhand
description: Launch the Longhand desktop app on a sample project and screenshot a scene, an entity sheet or an entity type editor, to check UI changes in the real window (KDE Wayland, no input injection).
---

# Running Longhand and looking at it

Longhand is a GPUI desktop app. Headless tests (`cargo nextest run --profile
agent`) cover behavior; this is for seeing the real window.

## The constraint

On this machine (KDE Plasma, Wayland) nothing can type or click into the
window: there is no `ydotool`/`xdotool`. So instead of navigating, each run
**starts the app on the item to look at**: Longhand reopens whatever its UI
state file says was open, so the tool writes that file first, under a
private `XDG_STATE_HOME` (the writer's own state is never touched).
Screenshots come from KDE's `spectacle`.

## Usage

```sh
cargo xtask shot                                   # the sample scene
cargo xtask shot scene:untitled-scene entity:mara-voss type:faction
cargo xtask shot --out /path/to/dir --view preview entity:mara-voss
cargo xtask shot --project ~/Novels/Mine entity:some-id
```

The tool is `crates/xtask` (`cargo xtask help`); extend it rather than
adding scripts.

- Each argument is a binder id: `scene:<id>`, `entity:<id>`, `type:<id>`.
  One launch and one screenshot per item; the tool prints each PNG path.
  **Read the screenshots**: a blank or welcome-screen frame means the item
  didn't open (wrong id, or the project failed to load: see `app.log` in
  the output dir).
- `--out` defaults to a new temp dir; pass the session scratchpad.
- `--view` is the editor view: `source`, `preview` or `rendered`.
- `--wait` (seconds, default 4) is how long the window gets before the shot.
- The tool builds `longhand` first and stops each app it starts. Don't
  stop leftovers with `pkill -f <project path>`: that matches the calling
  shell's own command line too.

## The sample project

`crates/xtask/sample/` is copied over a freshly created project, so it
always has the current default types (a test checks it opens cleanly). It holds:

- characters `mara-voss` (agent-generated, aliases incl. "Miss Voss"),
  `tobin-hale` and `admiral-hale` (both use the alias "Hale", so it's
  ambiguous), location `dockside`, faction `the-tide-guild` (a `members`
  reference);
- the scene `untitled-scene` ("Arrival"), POV Mara, with a goal and a
  synopsis, mentioning all of them.

That shows links, the ambiguous-name style, the inspector's scene form,
mentions and backlinks, an unreviewed sheet and a type with references.
Add files to `crates/xtask/sample/` when a feature needs more to show.
