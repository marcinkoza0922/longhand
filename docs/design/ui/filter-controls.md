# Filter controls

Design for [Issues](../improvements/unified-review/issues-page.md) and other
collection views. Follow the [style guide](style-guide.md).

A writer looking for Alex’s closed comments should be able to tell what
they’re seeing, change one condition and see the result without leaving the
list. Today **Open** can read as a command. A name like **Alex** gives no
clue whether it refers to the author or the subject. The centered picker
explains the choice only after the writer clicks.

## Issues

Keep search and the number of matches beside the title. Put the order
beside the results count, away from the conditions that change it.

```text
Issues   [Search feedback…       ×]    3 items   Order [Newest first ▾]   Report issue…

Filter by   Scope             Type           Author        Status
            [Whole project ▾] [Comments ▾]   [Alex     ▾]  [Closed  ▾]   Clear filters
──────────────────────────────────────────────────────────────────────────────────────
▾ Feedback · 3                         │ Comment · Arrival
```

Align **Filter by** and **Clear filters** with the fields. Use small,
quiet labels above compact input frames. Keep the selected value and
chevron visible at rest. Clicking anywhere in the field opens the choices
against that field. Keep the page undimmed and the list in place. Reserve
buttons for actions such as **Report issue…** and **Clear filters**.

- **Scope** and **Author** open searchable lists. Show the parent chapter
  or Codex type alongside duplicate names. Searching here only narrows
  choices. Keep the current selection until the writer picks another.
- **Type** puts **All types** first and groups the six specific issue kinds
  under **Issues**. Allow choosing **Issues** itself. Keep shortcut values
  like **Spelling and grammar** legible even when set from outside the page.
- **Status** opens a short list with **Open**, **Closed** and **All** first.
  Separate specific outcomes below. Explain **Decided** with the detail
  “Accepted or rejected” in the list.
- **Order** has three choices. Give **Stage priority** a short explanation
  of which groups come first for the current stage. Keep the saved order
  when clearing filters.

Mark the selected option with a check. Distinguish keyboard focus from
selection. Let the list open above the field when needed and scroll within
the window. Show full values in the list if the field truncates them.

Selecting applies immediately and closes the dropdown. Keep the selected
item if it still matches. Count all matching items before group collapse,
including closed items. Today the heading counts only open rows, so three
closed comments can appear under “0 open items”. Keep the binder’s open
count independent.

Each field’s default is available first. **Clear filters** restores
**Whole project**, **All types**, **Everyone** and **Open**, clears search
and removes **This import**. Show it whenever it would change anything.
Keep individual removal for the import and the search box. With no matches,
keep the controls and offer **Clear filters**. A deleted scope still needs
an explicit new choice or reset.

## When space is tight

Use available pane width at the current text size. Before the fields crowd
out the results, switch to a disclosure with a readable summary.

```text
Issues   [Search feedback…   ×]   3 items
▸ Filters · 3                     Clear filters
Comments · Alex · Closed
Order [Newest first ▾]
```

Count changed filter fields and the temporary import once each. Search and
order stay visible and separate. At defaults show **Filters** with the
summary **Whole project · Open**. Always include status and any specific
scope. Keep **This import ×** removable in the summary. Expanding reveals
the same labeled fields inline in two columns or one. Replace the summary
with those fields. Keep results reachable at small heights by scrolling
the expanded fields if needed.

## Keyboard and focus

Tab follows visual order. Enter or Space opens a field, arrows move the
highlight, Enter chooses, Escape cancels and returns focus. Clicking
elsewhere dismisses without applying a highlighted choice. The open list
gets first use of navigation keys and Escape, including during text input.
A dropdown must never trigger Back or open an issue underneath it.

From the Issues list, keep **s** to cycle status and **i** to toggle
document scope. **t** opens Type at its field, expanding Filters if needed.
Return to the list after a shortcut invocation. Give each control an
accessible name, current value and visible focus ring.

## Rollout and checks

1. Prototype Issues in `story/issues_view/filters.rs` with GPUI Kit
   `Select` and the searchable `ChoiceDelegate` used in Progress. Keep
   `IssuesView` responsible for filters and order. Synchronize fields on
   shortcuts, navigation, model refresh and reset. Check the page’s capture
   handler in `render.rs` with an open dropdown.
2. Test finding Alex’s closed comments by mouse and keyboard, searching
   scope without changing page search, canceling, clearing zero matches
   and returning from a source. Check a split pane, long names, zoom and
   both side panels at 900 × 640 in light, dark and high contrast themes.
   Review the rendered controls and update the Issues manual and design
   example with the implementation.
3. Audit other views by task. Reuse the labeled field for single choices.
   Keep segmented controls for two or three short alternatives that fit.
   Preserve the [planning filters](views/manuscript.md#filtering-items)
   on Corkboard, Outline and Threads, where writers combine conditions
   and preview counts. Check their trigger, summary and keyboard removal
   against the same visibility and reset rules. Leave navigation pickers
   and text-only filters alone.
