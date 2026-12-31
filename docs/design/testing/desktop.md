# Desktop regression testing

Plan three increments around one writer task. Open a scene, move to the
binder, change the visible panels, return to the scene and type. A screenshot
can catch a clipped row, a keyboard test can catch input going to the wrong
pane, and a long session can expose a failure that takes many switches to
trigger. Keep the evidence for each question separate.

## 1. Compare rendered views automatically

**Status.** The [comparison runner](../../../crates/xtask/src/shot/compare.rs)
checks the destination and binder selection, then compares decoded RGBA
pixels. Run `cargo xtask shot compare` for all seven cases. To prepare
references locally, run `cargo xtask shot compare --update narrow dark`
with the cases to update. Each update requires ten identical captures.
The runner prints the artifact directory and records the font fingerprint,
capture parameters and sample date. The seven reviewed references in
`crates/xtask/visual/` each matched ten clean launches. The welcome
screen uses a fixed commit label in comparison builds. Corkboard and
Outline select Part One, and Issues highlights its separate button.
Pinning the Linux runner and enabling required comparisons remain open.

Comparison launches use Mesa Lavapipe through `VK_DRIVER_FILES`. Install
Mesa Vulkan drivers or set `LONGHAND_LAVAPIPE_ICD` to the manifest path.
The runner looks for the architecture-specific `lvp_icd` manifest first,
then `lvp_icd.json` in the system Vulkan directories. All seven existing
PNGs matched Lavapipe pixel for pixel. The JSON files record that verified
renderer.

Extend [xtask shot](../../../crates/xtask/src/shot.rs) with a Rust comparison
runner. Start with the [conformance examples](../../spec/conformance.md#reproduce-the-visual-baseline)
for Welcome, a scene, Corkboard, Outline and Issues at 1280×800. Add a narrow
scene with the binder focused and a dark theme case with a selected row.
Check the destination and selection before comparing pixels so a failed
navigation step has its own diagnostic.

Use a fresh *Harbour* copy per project case, isolated preferences and state,
a fixed sample date and a known caret blink phase. Record the fixture
revision, input steps, clock advances, theme, size and scale alongside each
reference PNG. Pin fonts, locale and renderer on one Linux runner. The
[headless renderer](../../../crates/longhand/src/headless.rs) uses real text
layout and rendering. Keep real-time file watching out of this comparison.
Use settled frames for the first cases and leave intermediate motion checks
to the existing frame capture helpers.

1. Capture each case ten times from clean starts. Compare decoded pixels
   exactly. Investigate changing regions before adopting a reference.
   Keep unstable cases advisory and record the reason. Avoid blanket
   tolerances that could hide a missing one-pixel focus ring.
2. Store reviewed references in the repository. On mismatch, report the
   changed pixel count and bounding rectangle, and retain the expected
   image, actual image, highlighted difference, log and reproduction command.
   Report missing references and incompatible environments explicitly.
3. Require an explicit local update for named cases. Review each change
   beside the relevant requirement or intended design change. CI never
   rewrites the references.

Make stable cases required on the pinned runner once a deliberate missing
focus ring fails comparison and an unchanged rerun passes. Keep native
title bars and compositor scaling in a separate desktop check using
[window capture](../../../crates/xtask/src/shot/window.rs) on KDE.

## 2. Check keyboard routes and accessibility

**Status.** The [binder route](../../../crates/longhand/src/workspace/tests/panes/desktop.rs)
activates the GPUI test adapter and checks the AccessKit tree, selection,
expansion, focus and subsequent typing. The existing
[setup route](../../../crates/longhand/src/app/welcome/tests.rs) covers
Tab, Shift+Tab, arrows, Space and Enter. The
[remapped picker test](../../../crates/longhand/src/workspace/tests/panes/navigation_tests.rs)
checks dispatch and shortcut guidance. Extend accessibility checks to
the remaining routes, larger text and mixed scripts. The two-pane test
reopens the project and checks the saved annotation and its range.
Vim and Helix tests switch panes before entering insert mode. Screen reader
verification remains a manual release check.

Build on the [workspace focus tests](../../../crates/longhand/src/workspace/tests/focus.rs).
Send actual keystrokes through GPUI, drain ready work, draw and inspect the
focused control after each step. Verify the effect of the next key as well.
Use a distinctive text fragment to detect edits leaking into another pane.

| Route | Checks |
|---|---|
| [Customize project](../../spec/workspace.md#ui-002) | Traverse both ways with Tab and Shift+Tab. Use arrows and Space to change choices. Enter stays in setup and creates no files. |
| [Two panes](../../spec/workspace.md#ui-010) | Select text in one scene, focus the other and check inspector ownership and the source of a new annotation. |
| [Hidden panels](../../spec/workspace.md#ui-013) | Hide the focused binder, verify focus moves immediately and confirm the hidden tree no longer receives navigation keys. |
| [Pickers](../ui/style-guide.md) | Open a picker over a dialog. Escape dismisses one layer at a time and restores focus to the trigger or its logical successor. |

Repeat at larger text sizes with long titles and mixed writing systems.
Inspect layout bounds for clipped labels, overlapping controls and actions
that cannot be reached even by scrolling. Include empty and populated views.

Repeat the writing route with Standard, Helix and Vim, entering insert mode
where needed. Change one binding and verify both dispatch and shortcut
guidance against [UI-015](../../spec/workspace.md#ui-015).

First prove the GPUI test window can produce a populated AccessKit tree
through `Window::debug_a11y_tree_json`. Use the vendored GPUI component
alert accessibility tests as a starting point.
If activation needs a platform adapter, add a test adapter and report missing
trees as a coverage gap until it works. Assert names, roles, enabled state,
selection, expansion and focus for the controls on each route. Ignore
generated node IDs. Pair these assertions with focused screenshots to
check visibility. Before release, repeat the routes in a real window with
a screen reader and record platform, reader version, announced changes and
any unreachable controls.

Run deterministic routes in nextest. Demonstrate failures for a missing
accessible name and a wrong focus destination independently before marking
both checks covered.

## 3. Exercise long, reproducible sessions

**Status.** The [session driver](../../../crates/longhand/src/workspace/tests/panes/desktop/session.rs)
uses a disposable two-scene project with the GPUI test platform. Run
`cargo nextest run -p longhand --profile agent panes::desktop` for the
100-step seed and binder route. For 10,000 steps, set
`LONGHAND_SESSION_SEED` and run
`cargo nextest run -p longhand --profile session --run-ignored ignored-only panes::desktop::session::watchdog::long_session`.
Set `LONGHAND_SESSION_TRACE` to the retained `steps.jsonl` to replay
a failure. The watchdog stops the worker after 1,800 seconds by default.
Override the limit with `LONGHAND_SESSION_TIMEOUT` in seconds. Set
`LONGHAND_SESSION_REDUCE=1` to try removing chunks while preserving the
same panic location. Each checkpoint reports live windows and Linux
resident memory. A forced four-second timeout preserved 20 input steps.
Replaying them in a fresh process passed the first save and reopen check.
The reducer shortened a deliberately invalid undo trace from three
steps to one while preserving the panic location.
Scheduling and failure screenshots remain open.

Reuse the [persistent walkthrough](../../../crates/longhand/src/headless/walkthrough.rs)
input primitives in a separate Rust test driver. Preserve the walkthrough's
screenshot-only interface and separate keyboard and pointer modes. Give the
new driver state assertions and mixed input. Restrict it to disposable
projects and isolated settings with external launches and networking disabled.

Start with fixed seeds of 100 steps in nextest. Schedule 10,000-step runs
with rotating seeds and a wall-clock watchdog. Choose actions from the
current state, weighting panel changes, pane switches, typing, undo,
picker cancellation, pointer selection and resize. Advance virtual time
across autosave boundaries. Count completed transitions so a session stuck
in one dialog cannot look successful.

Track expected prose independently for a small set of plain-text edits.
After each step check focus visibility, document ownership and the untouched
scene. Periodically save, reopen and compare persisted prose to the model.
Sample memory and live windows after repeated open and close cycles. Report
growth trends until repeated runs establish a useful threshold.

Write each action and clock advance before dispatch. Keep the seed, fixture,
configuration, last successful checkpoint, failure screenshot when available
and log. Replay the recorded sequence from a clean start, then remove chunks
that preserve the same failure. Promote the shortest reliable reproduction
to a focused nextest case. Accept the driver once it can reproduce a seeded
wrong-pane edit and retain a usable trace after a watchdog timeout.
