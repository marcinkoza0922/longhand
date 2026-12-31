# Longhand HTML implementation plan

A writer can open a scene in a browser and see the manuscript. Longhand edits a
documented static subset of HTML and CSS. Arbitrary web pages are outside its
scope. Breaking format changes are acceptable during development.

1. **Define the file boundary.** Write standards-mode HTML with semantic
   emphasis, paragraphs, headings, quotes, breaks, notes and artwork. Preserve
   scene identity and inspector metadata. Encode direct formatting as a small
   set of CSS declarations and named styles as stable classes. Supply browser
   CSS for shared styles, palette colors and built-in classes. Cover every
   character and paragraph control including explicit overrides. Keep one
   authoritative representation of each choice. Preserve source offsets and
   undo where the internal buffer maps to the file.
2. **Validate before editing.** Share a strict allowlist across project open,
   refresh and writes including agent changes. Check elements, attributes,
   classes, CSS properties and values. Reject unsupported content such as a
   canvas, scripts, event handlers, arbitrary resource loading and transitions.
   Report the file and problem, keep the original untouched, support repair
   and reload, and leave other scenes available. Prevent autosave from
   replacing incompatible external edits. Prefer rejection when faithful
   conversion is uncertain. Never discard content silently.
3. **Make formatting visual.** Keep formatting controls free of visible syntax
   at the caret and across selections. Use paragraph layout for a block quote
   so wrapped rows and hard breaks share the indent. Toggle whole touched
   paragraphs and keep adjacent paragraphs unchanged.
4. **Insert structured blocks.** Offer table and grid commands with row and
   column choices. Use semantic table cells for tabular data and a bounded
   equal-column layout for a grid of independent text cells. Support editing,
   visible layout, undo, save and reopen. Avoid arbitrary layout CSS. Preserve
   cell contents in reading and export.
5. **Verify and document.** Update requirements, format reference, agent
   guidance and manual. Exercise round trips, external invalid edits and
   repair, browser rendering, editor controls, wrapping, cell edits and undo.
   Run the full agent nextest profile and both repository lints. Review the
   diff independently and fix regressions before committing.

## Wrapped table and grid rows

The editor currently paints the first line of every cell at the same height,
but counts consecutive source fragments when reserving space. The existing
top-alignment test allows an arbitrary gap before the next row.

1. Reproduce the gap in Draft. Measure from the first line of a row to the
   first line of its successor. In a row whose cells occupy one, three and
   two lines, the distance must be three line heights. An empty cell occupies
   one line. Include cases where the longest cell comes first and last.
2. During wrapping, retain a mapping between each source fragment and its
   column and visual line. Keep byte ranges in source order for editing.
   Compute the row height from the maximum line count of any cell. Share
   that measurement between the display map, scrolling, painting and rules.
   Ordinary prose must keep its existing wrapping and spacing.
3. Make caret positions, mouse hit testing, selections and vertical movement
   agree with the shared lines. Exercise Tab between cells, editing, undo
   and reflow after resizing. Verify all text remains visible and reachable.
4. Extend the editor geometry tests for tables and grids, including multiple
   wrapped cells and the following paragraph. Check a headless screenshot,
   update the behavioral specification and vendor notes, then run nextest
   and both lints. The HTML and stored prose stay unchanged.
