# Usability walkthroughs

Use `cargo xtask ux` to try a writer's goal in the Linux app. The tester
works from screenshots. The observer has a trace, file changes and a separate
check for the goal. A successful scripted replay shows that one route works.
Only a fresh attempt can tell us whether somebody finds it.
The [first sweep](spikes/usability/README.md) includes the results,
recorded inputs and examples of misleading successes.

## Try a run

From the checkout, with nextest and the same renderer as `cargo xtask shot`:

```sh
cargo xtask ux list
cargo xtask ux run mouse compare
cargo xtask ux run standard first-line --size 900x640
cargo xtask ux smoke
```

The driver prints the goal and a PNG path. Open the image, submit one line
of input and inspect the next image. Leave the process running between turns.
The same window keeps its focus, selections and history. Notes print
`recorded` and leave the image unchanged. Finish with `done` or `stuck`
and a short explanation. Closing stdin earlier records an incomplete run.

Each session starts with private settings, state, data and home directories
and a fresh fixture. The goal determines whether you start on the welcome
screen, in a blank book or in [Harbour](design/sample-novel.md) at
Arrival. Harbour includes the sample's deliberately stale records and
orphaned feedback. Use `--out NEW_DIR` to keep evidence at a particular
path. An existing directory is refused. The default is a fresh temporary
directory retained after exit.

| Profile | Assume familiarity with |
|---|---|
| `mouse` | Desktop menus, hover, context menus, scrolling and dragging |
| `standard` | Common editor shortcuts, Tab, arrows, menus and command search |
| `vim` | Vim's modes, motions, commands and window management |
| `helix` | Helix's selection model, commands and key sequences |

The mouse profile runs Standard and refuses keys and text. Record a text
requirement as a boundary for this profile. Distinguish that from failing
to discover the action. The other profiles refuse pointer input. The
modal profiles begin with the preset active. Run the preset goal separately
to check discovery from Standard.

## Inputs

| Line | Effect |
|---|---|
| `click 100 258`, `right-click 100 258` | Click at screenshot coordinates measured from the top left |
| `move 100 258` | Hover, or drag while held |
| `press 100 258`, `release 100 230` | Hold or release the left button across frames |
| `scroll 500 350 -3` | Scroll down three lines. Positive goes up |
| `key ctrl-shift-p`, `key down down enter` | GPUI key names separated by spaces. Send a chord together |
| `text tide came in` | Type the literal characters after the first space |
| `wait 800` | Advance the app clock in milliseconds, from 1 through 10000 |
| `expect …` | Record the expected effect and visible clue before trying a control |
| `miss …`, `detour …`, `recover …`, `note …` | Record failed searches, wrong turns, recoveries and observations |
| `done …`, `stuck …` | Record the result, allow autosave and take a final frame |

Send separate lines when the intermediate screen matters. A series of keys
in one line has one screenshot at the end. The app clock advances in 20 ms
ticks during input and waits. Thinking time between actions is excluded.
Use a wait for tooltips or asynchronous work.

## Give a fresh agent one goal

Start an MCP client in an unrelated empty directory. Give the tester only
this stdio server, with its working directory set to the Longhand checkout.
For a client that supports TOML server entries:

```toml
[mcp_servers.walkthrough]
command = "cargo"
args = ["xtask", "ux", "serve", "helix", "alongside"]
cwd = "/absolute/path/to/longhand"
```

The server offers one tool, `walkthrough`. Its description contains the
task and profile. Send `{"input":"start"}`, then a single input line per
call, for example `{"input":"key tab"}`. The client must support image
results. Run `cargo xtask ux smoke` first so compilation won't delay the
first image. The evidence path goes to the operator on stderr. A completed
session cannot be restarted on the same connection.

Use a clean conversation without repository instructions, past attempts,
a shell, file access, web search or the project MCP. Don't give the tester
this guide, scripts, source, goal ids or rubrics. Suggested assignment:

> Use the walkthrough tool to get your task. You're familiar with the
> assigned input style and new to Longhand. Work only from what appears
> on screen. You can browse menus, hover and search for an action.
> Don't open the manual, look up shortcuts or use other tools. For a
> Longhand-specific shortcut, note where you saw it. Record what you expect
> before trying an unfamiliar control. Report wrong turns even if you
> recover. Stop after three failed approaches or a repeated loop. Describe
> what you actually see when you finish.

Use independent sessions for each goal and profile. Start with a small
cross-section such as `start`, `next`, `compare`, `flag`, `knowledge` and
`pdf`. Repeat a failure with another fresh tester before drawing conclusions.
Try the longer `session` goal for learning across tasks. Recheck difficult
layouts at 900 × 640. Keep a person's results separate from an agent's.

## Review and reproduce

```sh
cargo xtask ux report /path/to/run /path/to/another
cargo xtask ux report --summary /path/to/batch/*
cargo xtask ux replay /path/to/run
cargo xtask ux run vim compare --script /path/to/inputs.txt
```

The report lists frames in order, actions, input steps and self-reported
friction. Count a line of typed text as one action with several input steps.
Compare the first action and first wrong turn with a known route. Repeated
inputs can be legitimate navigation. Check what changed on screen before
counting them as confusion.

- **PASS** means the specified observations and file checks succeeded.
  The opening line, title and synopsis tasks check the saved scene.
  Navigation checks look for the requested document. The table task also
  checks the layout and a row for each scene. The editorial feedback
  task checks for open issues across the whole project. Comparisons require
  both panes visible together. Return journeys check the original document,
  writing focus and caret. The observer flags unexpected file changes and
  unsaved panes. Statistics and generated project ignore rules are reported
  separately from failures.
- **FAIL** means a claimed success missed a check. Inspect the frames and
  confirm the check itself before filing a bug.
- **REVIEW** gives the observer a specific check when the goal requires
  interpretation. Also review manual visits and preset changes. Shortcut
  lookup and use of outside knowledge require observation.
- **INCOMPLETE** includes stopped attempts and early EOF. Separate trouble
  with the tool from trouble with Longhand.

The folder holds `run.json` (goal, profile, size), `frames/`, `trace.jsonl`
(inputs, notes and observer state), `before.json` (file hashes),
`changes.json` (paths added, removed or modified) and the disposable files.
File comparison covers the fixture, default documents, app data and config.
Git internals are excluded. Review after exit so shutdown writes are included.
Treat typed text and screenshots as sensitive. Use only disposable data.

Replay takes the accepted lines from the trace and starts a new session
with the same profile and size on the **current** build. The four scripted
comparison routes in `smoke` fail the command if any check fails.
Their mouse coordinates assume the default window and fonts. Keep successful
routes separate from discovery sessions. Turn confirmed problems into
focused GPUI tests.

## Limits

The tool doesn't launch a model. The operator chooses a tester and supplies
the isolated client. This is a development tool for trusted local use.
Private defaults don't sandbox the app. Avoid external launches, real
paths and remote operations. Never replay untrusted input. Headless GPUI
uses simulated time, reduced motion and no live file watcher. Platform
quit is a no-op. Check native dialogs, desktop clipboard, real quit, window
management and assistive technology in a real window. Use human sessions to
judge comprehension, frustration and frequency.
