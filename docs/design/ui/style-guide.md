# Longhand visual and interaction style guide

Use this guide for new UI and when changing existing surfaces. It sets
defaults across features. The [UI index](README.md) covers individual
workflows and the [audit](style-audit.md) records fixes and regression checks.
When a task calls for an exception, explain it in the feature's design doc.

## What should stand out

A writer returning to **Arrival** should see the words and the caret first.
The binder answers “Where am I?” and the inspector answers “What else do I
know about this scene?” Neither should compete with the draft. In Timeline,
the event names take the place of the prose. In Issues, the writer
needs the proposed change and its context before deciding whether to accept it.

Start each view by naming the object, the decision and the shortest keyboard
path through it. Keep the object visible while the writer decides. Put
occasional controls behind **More** or a named menu. Keep the current choice
and any error visible when the group closes.

## Color and surfaces

| Role | Treatment |
|---|---|
| Draft | A continuous sheet on the desk, with a single hairline on either side and no shadow. Use the shared page geometry. |
| Planning, Settings and the manual | Fill the pane with the content background. Use space and headings to group related rows. |
| Binder, inspector and toolbars | Use the panel surface. Give each boundary one owner and one themed separator. |
| Menus, pickers and dialogs | Use the kit's themed overlay surfaces and elevation. Reserve the strongest shadow for the top layer. |
| Repeated objects | Use cards when position or grouping carries meaning, as on the corkboard. Use a list for scanning and a table for comparing fields. |

Resolve colors through the [theme](themes.md). In GPUI use
`foreground` for working text, `muted_foreground` for context,
`border` for divisions and the matching foreground for each filled control.
Use `primary` for the default commitment. Use `danger` for destructive
results and errors, `warning` for conditions that need attention.
Check actual text against its selected, hovered and resting backgrounds.

Keep binder color on the section and its icon. Use indentation and weight
for depth. Use Longhand's semantic palette for threads, revisions and
knowledge states. Pair the color with a name, symbol or pattern. For example,
the question mark and “suspects” must still work without yellow. Keep
writer-selected ink and Reader paper choices local to their content.

## Type and icons

| Role | Default |
|---|---|
| Draft | Source Serif 4 at 17 px, line height 1.6. Honor the writer's [type and measure](themes.md) and [prose zoom](page-and-panels.md#zoom). |
| Page title | Platform UI family, `text_lg`, semibold. Give the active object one title at a given level. |
| Group or section | `text_sm`, semibold. Use sentence case and leave room above the group. |
| Row identity, field value, explanation | `text_sm`, regular. Keep the main value in the foreground color. |
| Compact tabs, field labels, counts, shortcuts and hints | `text_xs`. Use muted text only for secondary information. Avoid smaller fixed text for words a writer must read. |

Keep the title on the writing page in the prose family. Interface text
follows the UI scale independently of manuscript formatting. Reserve
monospace for literal identifiers, keys and code where it aids recognition.
Align comparable numbers on the right.

Use the same GPUI Kit icon for the same command in each location. Size it
with the control and center it in a stable slot. Label unfamiliar actions.
Give every icon-only control an accessible name and show its action, scope
or current key binding in a tooltip where useful.

## Spacing, shape and density

Use GPUI scale helpers. The numbers below illustrate the relationships at
a 16 px base. Change density for a whole group. The parent owns the gap
between children, each child owns its padding.

| Relationship | Example helper | Reference |
|---|---|---|
| Optical adjustment, tightly paired marks | `gap_0p5` | 2 px |
| Label and field, compact icon and text | `gap_1` | 4 px |
| Neighboring controls, dialog actions | `gap_2` | 8 px |
| Form rows, horizontal toolbar inset | `gap_3`, `px_3` | 12 px |
| Groups in a section, page inset | `gap_4`, `p_4` | 16 px |
| Separate sections | `gap_6` | 24 px |
| Major regions on the welcome screen | `gap_8` | 32 px |

Use standard controls in forms and dialogs, small controls in toolbars and
inspectors, and extra-small controls for dense repeated actions. Keep the
kit's hit area, padding, icon and type together. The current 36 px inspector
and story headers and 30 px standalone tab strips are alignment references
at default scale. A header with a hide button needs more room than a tab strip.

Keep panes square. Use the theme's small radius for compact rows and choices,
medium for grouped surfaces, and the kit defaults for fields and overlays.
Join segments into one outline with rounded outer ends. Clip inner fills to
the corners while keeping the focus ring visible.

Line up headers, rows, empty states and inline editors on the same leading
edge. Reserve space for optional icons and trailing actions in repeated rows.
Place the scrollbar at the edge of the region that actually scrolls.

## Controls and states

| Intent | Pattern |
|---|---|
| Commit a decision | One primary button at most per decision. Match the default key action where applicable. |
| Run an ordinary command | Default or outline button. Use ghost for a familiar toolbar or inline action. Use links and a pointing hand for external destinations. |
| Change the visible panel | Tabs with a selected fill, semibold label and separate keyboard focus ring. Keep the current tab recognizable after focus moves. |
| Change order, scope or filter | A segmented choice with the selected surface and stronger text. Use a dropdown for long lists. Keep the selected value visible. |
| Choose one item from a mutually exclusive list | Use radio buttons. For exactly two choices, use a single toggle. Standalone toolbar toggles use the Editing/Suggesting switch icon and active fill. Label both states if the opposite is unclear. |
| Combine independent options | Use checkboxes. Split separate filters into their own menus. Include an **Any** choice to clear one radio group while keeping the others. |
| Select a row or cell | Use `list_active` and add `list_active_border` for keyboard focus. Preserve selection by item identity when sorting. |
| Delete or discard | Prefer undo for reversible work. For permanent loss, name the item, scope and recovery limits. Pair **Cancel** with the specific destructive action. |

At rest, show how to start the task. Use `list_hover` for pointer feedback
on available rows. Give immediate press feedback and keep a menu trigger
active while open. Disabled controls explain the prerequisite, have no
active hover treatment and cannot change state through pointer or shortcut.
Read-only values remain legible and selectable where useful.

Use the same action and enabled condition in the toolbar, menu, palette
and keymap. Follow visual order with Tab, navigate a collection with arrows
and activate with Enter. Keep a visible focus indicator. Escape dismisses
the top layer and returns focus to its trigger or the next logical item.
Preserve the editor's selection across temporary tools.

## Forms and feedback

- Use the [shared vocabulary and casing](README.md#one-word-per-thing).
  A command requiring another step takes an ellipsis. **Open project…**
  asks for a folder. **Open the sample novel** acts immediately.
- Give fields visible labels. Mark required fields with an asterisk.
  Say what a blank value inherits. Show a missing value on submission,
  reveal the field and keep the writer's input. Distinguish an invalid
  value being edited from a required field left untouched.
- Use [empty states](README.md#empty-places) for the first useful action.
  When a filter hides every result, offer a way to clear it. Keep errors
  separate from empty results and explain how to retry.
- Keep search bars consistent across the app in style and behavior, to the
  extent practical. For page-level views with a sidebar rail (Settings,
  Project settings, the manual), place a single cleanable `.small()` search
  `Input` on the left side of the header beside the `text_lg` semibold title
  (`gap_4`, `w(px(360.))`). Use ranked fuzzy matching across the whole view,
  highlighting matched characters in result titles with bold `blue`, and
  show an empty-results state with a **Clear search** action. Support
  consistent keyboard flow: `Down`/`Up` move between the search field and
  results, `Enter` opens or activates the result, and `Escape` clears the
  search before leaving the view.
- During a wait, keep context visible and prevent duplicate submissions.
  Show the outcome near the action. Reserve dialogs for decisions.
  Use motion only to clarify a change and respect reduced motion.
- After a [jump](../../spec/arrival.md#ui-023), tint the destination beneath its
  text and controls. Use the same primary-color cue over selected surfaces
  and neutral ones.
- Fade a decided [suggestion's underline](../../spec/review.md#review-032)
  on the resulting text. Keep the decision immediate and leave no fade with
  reduced motion.
- When a [committed field edit](../../spec/planning.md#plan-016) reaches a
  connected view, tint that field for 300 ms.

## Review a change

1. Open the [sample novel](../sample-novel.md). Compare the changed surface
   with a peer at normal and narrow widths, in light, dark and high contrast.
   Use the [audit commands](style-audit.md#reproduce-the-review) for examples.
2. Keep the main object identifiable as space shrinks. Drop key hints,
   then redundant labels. Move secondary actions to a menu. Reflow metadata
   before sacrificing names. In a matrix, keep a complete active cell and
   its headers visible. Scroll the overflowing region locally.
3. Try a split pane, long titles, larger text and display scaling. Check
   shared edges, focus rings, readable selections and reachable actions.
   Verify a fresh project, filtered results and a recoverable error.
4. In a real window, complete the task with the keyboard alone, then with
   the pointer. Check dismissal, focus restoration, disabled actions and
   whether the resulting state matches the label. Capture any remaining
   differences with a reproducible example.
