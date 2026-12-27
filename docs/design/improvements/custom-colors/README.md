# Custom colors and palettes

**Implemented.** A writer can pick a shade by eye, judge it on their own
words and reuse it for the rest of the novel. They can always bring back
Longhand’s original colors without losing their own.

- [Implementation plan](implementation.md) gives the work order, storage format, source locations and checks for each step.

Follow the [style guide](../../ui/style-guide.md) and [UI audit](../../ui/style-audit.md).
Keep [draft formatting](../draft-formatting.md) and [private highlights](../../file-formats/annotations.md#highlights)
separate. They share color choices. Each keeps its own editing, undo,
storage and export behavior.

## Picking an existing color

Keep the **A** with its color bar, the dashed mixed bar and the swatch
beside **Highlighter**. Opening either color control shows a compact
palette anchored to its button. Use the same choices for a scene and
Continuous draft, including when two panes are open.

| From | What a swatch does |
|---|---|
| **Text color** on the toolbar | Apply to the selection or the next words typed. |
| Swatch beside **Highlighter**, **Story › Highlight Color…** or the editor’s **Highlight color…** | With the pen active, change the pen. Otherwise color the selected passage or the highlight under the caret. With neither, activate the pen in that color. |
| **Change highlight color…** in Highlights | Recolor only the chosen mark, including in a closed scene. Preserve the active pen. |
| **Format › Characters › Text Color…** or **Text Background…** | Open the visual picker directly. Keep named colors available there. |
| **Colors** in Character formatting or a style editor | Show compact **Text color** and **Text background** rows with their current values. Picking a swatch changes only the form. The parent’s **Apply** or **Save changes** commits both. |

In a quick palette, show the following in order.

1. **Automatic** for text or background. For private highlights, add
   a separate Gold choice only if the active set lacks `#FFDF75`.
2. **Longhand colors** or **Project colors**, whichever is active. At
   normal width the original eight fit in one row. Wrap larger sets.
3. **Recent**, up to eight distinct RGB colors, newest first. Skip colors
   already on display. Hide the group when empty. Update recent colors
   only when the writer commits a choice.
4. **Custom color…** and **Manage palette…**.

Keep swatches large enough for a standard button target. Use a thin
boundary, a contrasting check for selection and a separate focus ring.
Show the name and hex value in the reserved line only while hovering over
a swatch. Use hex for unnamed colors. Keep the label in the accessible
name. Check the theme chip when **Automatic** is selected. Show **Mixed**
in the resting line with no check for a mixed selection.
Arrow keys move through the grid, Tab moves between groups and Enter or
Space activates. A quick choice closes the palette immediately.

## Choosing a custom color

Use one focused surface titled **Text color**, **Text background** or
**Highlight color**. Opening **Custom color…** goes straight to the
gradient. Close the quick palette first. In a parent form, show the
picker in place and return to the same field on completion.

```text
Text color                                  ×
┌───────────────────────────────────┐  ┌────┐
│ White                     Pure hue│  │ Hue│
│                         ◎         │  │ ── │
│                                   │  │    │
│ Black                             │  │    │
└───────────────────────────────────┘  └────┘
Current    New       Hex
  ■         ■        [ #244989 ]   Add to palette…
Longhand colors     ■  ■  ■  ■  ■  ■  ■  ■
Recent              ■  ■  ■
Manage palette…
┌───────────────────────────────────────────┐
│ Dear Mara, the ship came in on the tide.  │
└───────────────────────────────────────────┘
Automatic                    Cancel    Apply
```

- Click or drag in the square to change saturation horizontally and
  brightness vertically. Drag the rainbow strip to change hue. Use
  dual-tone markers visible against white, black and saturated colors.
  Keep markers under the pointer and clamp at the edges during a drag.
- Start from the current effective color. Keep **Automatic**, **Mixed**
  and a style’s **Inherit** as distinct states until an explicit choice.
  Inherit removes the style property. Automatic writes `auto` for theme
  text or no text background. For mixed text, seed the controls from
  the first run. For an absent background use the page color. A seed
  alone never writes a color.
- **Current** stays fixed. **New**, the marker, **Hex** and the sample
  update together. Accept six hex digits with or without a leading
  `#`, ignoring surrounding whitespace and letter case. Display
  `#RRGGBB` after confirmation. No opacity or shorthand. Keep partial
  input and the last valid sample. On invalid submission focus **Hex**
  and show “Enter six hex digits, such as #244989.” A valid choice clears
  the error. Never commit the previous valid value for invalid input.
  Indicate semantic choices beside the swatches, outside the hex field.
  Show **Gold** in place of **Automatic** for highlights. In style
  forms also show **Inherit**.
- Use up to two lines of the selected words, or the existing “Dear Mara”
  sample when empty. Match the prose face, page, ink and text background.
  Preview private highlights as the actual translucent overlay. Warn
  “Low contrast on this page.” below 4.5 to 1 without blocking Apply.
  When **Use Theme Colors on Screen** hides draft colors, preview the
  proposed saved colors and say “The editor is showing theme colors.”
- Keep preview space stable. Show format compatibility guidance only
  when saving draft formatting would upgrade the project. Keep the
  actions reachable at 900 × 640 and larger UI scales. Scroll the body
  locally if needed.

Select the hex field on entry for immediate paste. Tab reaches all
controls. On the square, Left/Right change saturation and Up/Down change
brightness by one percentage point. On the strip Up/Down move one
degree. Shift multiplies a step by ten. Announce each control’s name
and value. Enter applies from the field or gradient. Enter on a button
activates that button only.

Swatches inside this surface update **New**. **Apply** commits one edit
to the original target. In a parent form, **Use color** returns a pending
value. When the picker opens for a new highlight, start with the current
pen color. Applying it creates the mark even if the shade is unchanged.
For an existing value, accepting it unchanged creates no undo step.
Escape cancels the current step. Closing or cancelling must leave
the original selection, focus, pen, recent colors and undo history intact.
Return to the originating pane or Highlights row. Reject a stale target
if the passage changed or the mark disappeared.

## Managing and restoring the palette

Keep this exact built-in set in the application, independent of themes
and project files. These are the existing names, values and order.

| Ink | Wine | Violet | Forest | Gold | Mint | Sky | Rose |
|---|---|---|---|---|---|---|---|
| `#244989` | `#933354` | `#7846A8` | `#17775C` | `#FFDF75` | `#86D9B2` | `#93CEFF` | `#FFA6BD` |

**Manage palette…** is always reachable, even with no recent colors.
Show an ordered list with swatch, name, hex and row actions. Start a
project’s first edit from a copy of Longhand’s eight. Provide **Add
color…**, **Edit…**, **Move up**, **Move down** and **Remove**. Use
the same picker with a **Name\*** field for add and edit. Keep focus
on the moved row. Allow scrolling without an arbitrary palette size cap.

- **Save** applies palette changes to this project across all its
  manuscripts and panes. **Cancel** discards the working copy. Validate
  names, RGB values and duplicates beside the offending row. Disable
  removal of the last project color. Keep **Restore default palette**
  available.
- **Restore default palette** previews the exact eight above. **Save**
  switches back to them. Keep the project list, including names and order,
  available through **Use project palette** in the same dialog. Switching
  back and forth before saving preserves working edits. With a saved
  project list, resume it before editing so the built-in copy can never
  overwrite it. Disable Restore while the default is active.
- **Add to palette…** in the picker opens the same management step with
  the proposed RGB prefilled. Resume the project list if one exists.
  Focus the existing entry for a duplicate. Return to the pending color
  on Save or Cancel. A deliberate palette Save survives cancelling the
  enclosing picker. It never applies a color to a passage.
- Changing palettes affects future choices and display names. Preserve
  all stored runs, styles, marks, the active pen and recent colors.
  Resolve RGB labels by active palette, then built-in name, then hex.
  In Highlights, group by stored color identity and display the resolved
  label. Disambiguate equal labels with their values.

Personal recents stay local to this project on this device. Leave
cross-project defaults, palette import/export and bulk recoloring for
separate work.
