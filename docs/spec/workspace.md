# Workspace and preferences

## Launch and return

### UI-001

An explicit project path MUST take precedence over automatic
reopening. Without a path, startup MUST show Welcome by default or try the
most recent project if the writer chose that option. Clearing Recent projects
MUST leave the projects themselves intact.

### UI-002

Welcome MUST offer Start writing, Customize project, Import,
opening a project or archive, an editable sample, recent projects and help.
Enter on the initial Start writing action MUST ask for confirmation before
creating files. A successful quick start MUST put the writer in the first
document even when their usual startup view is different.

In **Customize project**, Tab and Shift+Tab MUST reach the structure,
world and genre controls in visual order. Arrow keys MUST select a
structure or genre. Space MUST toggle the world setting. Enter on any
of these controls MUST stay in setup without creating files.

### UI-003

On an ordinary open, resolve the initial destination in this
order. **Settings › Startup › Startup view** MUST describe and apply the
writer's preference across all projects. An old project `[startup]` table
MUST NOT override it.

| First applicable condition | Destination |
|---|---|
| Active next-time reminder | Its scene, the passage if placed, and the reminder dialog |
| Explicit startup view | Progress, Timeline, Issues, Corkboard or Outline as selected |
| Startup set to None | Leave the primary workspace without an initial document |
| Last position with an available item | Restore the item and the saved caret and scroll for editable prose |
| Last position without an available item | First document in manuscript order, or an empty workspace |

### UI-004

Closing the reminder dialog MUST keep the reminder active.
Dismissing the reminder MUST remove its mark and preserve the copy in
the Inbox. The reminder text MUST stay out of manuscript prose.

Evidence for UI-001 through UI-004 includes [launch tests](../../crates/longhand/src/app/tests.rs),
[enter_on_welcome_asks_before_creating_anything](../../crates/longhand/src/app/welcome/tests.rs),
[startup](../../crates/longhand/src/workspace/startup.rs),
[startup_ignores_project_startup_table](../../crates/longhand/src/workspace/tests/settings.rs)
and [reminder_follows_edits_and_leaves_a_copy_after_dismissal](../../crates/longhand/src/workspace/tests/returning.rs).

## Binder and undo

### UI-005

The binder MUST provide Manuscript, Codex and Notes tabs, filtering
across tabs, and a separate Issues destination. Opening a row's context menu
MUST leave the current page in place. A menu action MUST target that row.

The binder MUST show numbered hints alongside titles and status labels
and recalculate on structural changes. Manuscript settings MUST offer
**Numbering scope** with **Whole manuscript** and **Direct parent**.
Changes MUST refresh the binder immediately and support binder undo.

The row menu for a folder or placed document MUST offer **Item settings…**
with **Title**, **Collation hint**, **Opening**, **Show in contents** and
**Include in draft**. **Save** MUST apply the changes together as one binder
undo step. **Cancel** MUST leave the item untouched. A failed save MUST
retain the edits for correction and avoid partial changes. A folder requires
a title. A blank document title restores the unnamed scene.

The inspector MUST offer the same settings for the inspected folder or
document. **Title** and **Collation hint** MUST come first, followed by the
existing metadata, then **Opening** and the two toggles. The inspector MUST
show an info icon with a tooltip beside **Collation hint**, **Threads**,
**Opening**, **Show in contents** and **Include in draft**. Inspector changes
MUST refresh the binder and open views and support binder undo. **Opening**
MUST offer **Use edition default**, **Continue**, **New page**, **Recto**
and **Reveal after page turn**. Unrelated changes MUST preserve legacy roles.
Quick rename and the individual palette commands MUST remain available.
The merge preview MUST warn about losing interior openings.
Placed scenes MUST offer **Make break visible** or **Use edition break**
with binder undo.
See the [binder tests](../../crates/longhand/src/workspace/tests/collate.rs).

### UI-022

New document and folder prompts MUST suggest a strict majority among
the direct siblings' effective Volume, Book, Part, Act, Chapter, Scene
and Section hints. Files and folders count equally. Specials, Group, unset
hints and independent manuscripts abstain. A manual choice MUST survive
destination changes.

**Assign collation hints…** MUST preview missing hints for the active
manuscript using special titles, the local majority and Auto. The writer
MAY adjust individual suggestions or keep Auto. Cancel MUST leave the
binder unchanged. Apply MUST preserve effective existing hints, check the
reviewed structure and create one binder undo step.

See [drafting rules](../../crates/longhand-core/src/project/drafting.rs)
and [hint review](../../crates/longhand/src/workspace/drafting/review.rs).

### UI-014

An explicit folder toggle SHOULD turn the chevron and reveal or cover the
children together, keeping the folder in place unless scrolling must clamp.
Disclosure, selection and keyboard navigation MUST use the new tree immediately.
Scrolling, moving into the branch, dragging, replacing the tree or enabling
reduced motion MUST settle the transition. Filtering, restoring state,
revealing ancestors and opening a folder during a drag MUST be immediate.

See the [binder mouse and keyboard tests](../../crates/longhand/src/workspace/tests/binder_mouse.rs).

### UI-006

When the binder has focus, a group without a Delete action or an
empty filter result MUST NOT let Delete act on the open document. A command
in a planning view can act on its selected item even when a binder filter
hides that item. In [Threads](story.md#story-008), the selected item MUST
take precedence over the folder that sets the view’s scope.
An inspector edit in progress MUST remain bound to the item
where it began when selection changes.

### UI-007

A drop MUST show its destination before release. Escape MUST cancel.
Filtered binder drops MUST target a valid container. Between-row drops
use the [insertion feedback rules](planning.md#plan-014).

### UI-008

Binder undo MUST operate on the latest recorded binder change,
independently of prose undo except for the [cursor split](editor.md#edit-021). It MUST stop on an unsaved conflict, failed
preparation of history or a reused path that would overwrite new data. A
failed restore MUST leave the change available to retry. A restored scene
hidden by a binder filter MUST be [revealable](arrival.md#ui-023).

Evidence for UI-005 through UI-008 includes [target selection](../../crates/longhand/src/workspace/binder_panel.rs),
[a_group_or_empty_filter_cannot_delete_the_open_scene](../../crates/longhand/src/workspace/tests/binder.rs),
[drag and context menu tests](../../crates/longhand/src/workspace/tests/binder_mouse.rs),
[insertion motion test](../../crates/longhand/src/workspace/tests/binder_mouse/motion.rs),
[binder undo](../../crates/longhand/src/workspace/binder_undo.rs) and
[a_reused_path_blocks_the_whole_restore](../../crates/longhand/src/workspace/tests/quality.rs).

## Panes and navigation

### UI-009

The workspace MUST support at most two panes. Splitting MUST work
on the first document with no navigation history. Opening an item already
displayed as the other pane's document MUST activate that pane. Each pane
MUST retain its own save state and navigation history. Closing one MUST
honor the [save and leave rules](persistence.md).

### UI-010

Keyboard focus in a pane MUST make it the source for the shared
inspector, status and ordinary navigation. A selection in the other pane
MUST NOT supply a passage for an annotation. Controls with an explicit
target, such as a formatting toolbar for the adjacent scene, act on that
target.

### UI-011

The active pane's Back and Forward buttons MUST show only arrows. Their
tooltips MUST show the command name and its shortcut when bound.

Back and Forward MUST restore the visited document and caret when
available. A new destination after Back MUST clear Forward. Browsing binder
previews MUST NOT fill this history. Previous and next document buttons MUST
open at the beginning even if a previous visit saved another position.
Paging within prose MUST preserve selection.

### UI-012

A narrow window MAY display one pane at a time. Both destinations
MUST remain accessible. Focus mode MUST temporarily hide the second pane,
panels and navigation controls. Leaving it MUST restore the prior arrangement
and preserve the editing position. A window already fullscreen MUST stay
fullscreen. Focus mode itself MUST NOT persist across runs.

### UI-013

Hiding a panel MUST move keyboard focus out of it. Reopening the
project MUST retain chosen panel sizes subject to available space.
Dragging a panel past its collapse threshold and back before release MUST
cancel the collapse.

Evidence for UI-009 through UI-013 includes [pane ownership](../../crates/longhand/src/workspace/pane.rs),
[a_document_is_in_one_pane_at_a_time](../../crates/longhand/src/workspace/tests/panes.rs),
[Back and Forward tests](../../crates/longhand/src/workspace/tests/places.rs),
[document_buttons_reset_scroll_but_an_ordinary_open_resumes_it](../../crates/longhand/src/workspace/tests/panes/navigation_tests.rs),
[Focus mode tests](../../crates/longhand/src/workspace/tests/focus.rs)
and [panel tests](../../crates/longhand/src/workspace/tests/panels.rs).

## Configuration and access

### UI-014

On initial load, missing writer settings MUST use defaults.
An invalid configuration MUST be reported and allow startup with defaults.
If a running session reloads invalid settings, it MUST keep its last working
configuration. Settings search MUST offer a route to manual search for an
unmatched query.

### UI-015

For the same keys and context, apply bindings in this order,
later overrides winning. Start with Standard and its menu keys where
applicable, apply the writer's Standard overrides, then the selected modal
preset (Helix or Vim) and its overrides, then the writer's unscoped sections.
A binding of `false` MUST unbind. A bad individual binding MUST be reported
and skipped. Cancelling a change in the binding editor MUST leave existing
keys intact. Shortcut guidance MUST reflect active bindings.

### UI-016

Longhand MUST offer only bundled themes and MUST ignore local theme files.
With Follow system, changing system appearance MUST select the
configured light or dark theme, defaulting to Longhand Light or Dark.
A fixed theme MUST take precedence. An unknown name MUST produce a diagnostic
and fall back to the built-in theme for the appearance. Cancelling a theme
preview MUST restore the previous theme.

Evidence for UI-014 through UI-016 includes [configuration](../../crates/longhand/src/config.rs),
[live reload](../../crates/longhand/src/settings/watch.rs),
[sections_apply_after_their_preset](../../crates/longhand/src/keymap/layers.rs),
[conflicts_are_shown_and_escape_saves_nothing](../../crates/longhand/src/settings/bindings/tests.rs),
[theme selection](../../crates/longhand/src/theme.rs)
and [local_files_cannot_override_bundled_themes](../../crates/longhand/src/theme/tests.rs) and
[following_the_system_appearance](../../crates/longhand/src/theme/tests.rs).

## Manual

### UI-017

If the chapter list would impair readability, the article or search
results MUST fill the pane. **Chapters** MUST offer all chapters and
the current chapter’s sections. Resizing MUST preserve the section,
search and navigation history, plus the scroll position within the
section when chapter list visibility stays unchanged.

See [manual tests](../../crates/longhand/src/workspace/tests/manual.rs)
and the [split-pane review](../design/ui/ux-review/checks.md).

### UI-018

Explicit toggles SHOULD briefly slide the binder or inspector between
its chosen width and rail, or the bottom panel between its chosen height
and status bar. Sidebar reflow MUST preserve the editor’s reading position.
Closing MUST remove panel controls from interaction immediately.
Closing the inspector MUST also clear the Review connector and passage
highlight immediately. Returning focus to the document on close SHOULD
let the slide finish. Panel focus commands MUST immediately
reveal the focused control. Automatic visibility changes and reduced
motion MUST settle immediately. Dragging to collapse MUST follow the
pointer without another transition on release.

See [panel tests](../../crates/longhand/src/workspace/tests/panels/motion.rs).

### UI-019

When both panes fit, a successful split or close SHOULD move the divider
from or toward the affected outer edge over 150 ms. From frame one, surviving
prose MUST retain its reading position at final width. Focus and keyboard
input MUST immediately follow the destination. Only the drawing of a
closed pane may remain during the transition. Reduced motion, layout
changes and single-pane fallback MUST settle immediately. Switching
focus or replacing a document MUST NOT start motion.

See [pane tests](../../crates/longhand/src/workspace/tests/panes/motion.rs).

### UI-020

Explicit toggles of **Related Material**, Story sections or Review groups
SHOULD reveal or cover rows and the gap below the heading together. Toggling again
SHOULD reverse from the current height. The saved choice MUST change
immediately. Closing MUST immediately exclude rows from keyboard
navigation and hit testing. Reduced motion, subject changes and tab
switches MUST settle immediately.

Review SHOULD reveal groups top-down with one moving edge. It MUST
preserve individual scroll targets and clear preview and selection
on group collapse.

See [inspector tests](../../crates/longhand/src/inspector/tests/review.rs)
and [section tests](../../crates/longhand/src/workspace/tests/panes/related.rs).

### UI-021

Pane headers, controls, work areas, scrollbars and the open bottom panel
SHOULD follow both fitted sidebar edges through reversals. The divider
and hit area MUST move together, respecting minimum pane widths.
The bottom panel MUST span both panes. Changing the visible pane count
MUST settle sidebar motion immediately. Sidebar toggles MUST preserve
saved widths and split preference.

On document switches, formatting and editorial tools MUST immediately
use the pane width. Switching between Editing and Suggesting SHOULD
reveal or cover formatting tools over 100 ms and fade compact Notes
controls both ways. Modes and commands MUST change immediately. During
sidebar and mode transitions, toolbars SHOULD interpolate measured
heights even when controls wrap. Reduced motion MUST settle both immediately.

See tests for [panels](../../crates/longhand/src/workspace/tests/panels/motion.rs),
[document switching](../../crates/longhand/src/workspace/tests/kept.rs),
[split and planning panes](../../crates/longhand/src/workspace/tests/panes/motion.rs)
and [Suggesting](../../crates/longhand/src/workspace/tests/annotations/suggesting.rs).

## Design history

The project override in the [early startup design](../design/ui/README.md#startup)
was superseded by the [manuscript settings change](../design/improvements/manuscript-settings.md)
in `8deaa34a`. UI-003 follows the tested preference order.
