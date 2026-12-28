# Responsive Issues layout

**Responsive layout** · [Issues page and navigation](issues-page.md)

Implement this follow-up in Longhand’s desktop app. Read the repository
instructions, the [style guide](../../ui/style-guide.md) and the
[UI audit](../../ui/style-audit.md). Keep the existing review operations,
project format and navigation semantics. The changes below take precedence
over the earlier two-column sketch for layout and status placement.

A writer working through spelling errors should be able to move down the
list, read the surrounding prose and choose a correction without leaving
Issues. On a large screen, use the extra room for the source. Keep
**Open to the side** as the explicit way to edit alongside Issues.

## 1. Capture the baseline and compact the decisions

Start with the same selected spelling result at 1280×720, 1280×800 and
2560×1440, fullscreen at default scale with the binder visible. Capture
the last size again after opening the source to the side. Use
`cargo xtask shot` and extend the Rust capture fixtures if needed.
Include several fixes, a long replacement, a language lexicon and enough
prose to read above and below the match. Save comparable after shots.

Paths below are relative to `crates/longhand/src/`.

- In `story/issues_view/detail.rs`, remove the right-aligned **Open**
  opposite the type. Keep the type, title and a muted byline. Append
  non-default outcomes to the byline. Preserve source warnings, dates,
  dismissal reasons and the status filter. Keep list status visible,
  especially when mixing outcomes.
- In `story/issues_view/checks.rs`, put fixes in a left-aligned wrapping
  row of small buttons sized to their labels. Put **Ignore here** and
  the applicable dictionary, lexicon or project actions in a second
  wrapping row. Keep the rule visible. Retain the actual action labels
  for grammar fixes, including deletions. Make a single long correction
  readable in full without horizontal overflow. Check **Stop ignoring**
  and **Review suggestion** for the same stretching.
- Preserve action IDs, tooltips, disabled states, keyboard access and
  decision order. The same helper serves the compact Review inspector.
  Keep its existing layout and cover both call sites.

Verify this slice independently. A short fix should stay the same width
when the window doubles in width.

## 2. Make layout a function of measured space

Extract a testable layout calculation from `story/issues_view/render.rs`.
Use the measured Issues content width and current rem size. Include
dividers in the budget. The verified breakpoints use the Issues pane width
after the binder, inspector and any neighboring editor take their space.

| Available width | Arrangement |
|---|---|
| Below 38.1 rem | Keep list then detail, including **Back to list** and Escape. |
| From 38.1 to below 84 rem | List and detail. Show surrounding text inline below the decisions. |
| From 84 rem when all minima fit | List, detail and independently scrolling source preview. Items without a source use the full area after the list. |

At default scale the 1280×720 and 1280×800 captures show inline context
and collapsed filters. At 2560×1440 the source has its own column. Opening
the scene to the side returns the context to detail. Secondary filters
collapse below 58 rem.

The measured pane width includes one pixel per divider. At medium widths
the list starts at 38% of the pane, clamped to
16–28 rem. Start wide at 22 rem for the list, 28 rem for decisions and
the remainder for the source. Allow at least 22 rem for detail and
30 rem for a separate preview. Keep the prose at a comfortable reading
measure as the preview grows. Avoid stretching the decision controls.
Keep the columns stable when moving between rows. For an item with no
source, use the detail and preview area together for its existing evidence
or comparison, without moving the list divider.

Make the dividers draggable using existing panel interaction patterns.
Clamp each drag to the neighboring minima. Remember preferred sizes for
the lifetime of the view, separately for each arrangement. Shrinking
temporarily should preserve the wider preference. Choose the arrangement
from available space independently of drag preferences.

Keep the existing compact filter behavior. At 720 px high, check that
search, filters and checking progress leave room for several results,
the first fix and useful source text. Collapse secondary filters earlier
if needed. Preserve access to active filters, errors and retry actions.

## 3. Resolve the selected source once

Trace `story/issues_view.rs` selection and refresh, `issues_view/model.rs`
under `story/`, and `workspace/review/{source,feedback,checks/sources}.rs`.
Reuse the source resolution and scope rules used for **Jump to**.
Keep project access in the workspace. Pass read-only data for the active
location to the view. Avoid copying entire scenes into every row or
running checks again on arrow navigation.

- Track the review key and stable location identity. Initially choose
  the first valid in-scope location. For multiple locations, give each
  a keyboard-accessible preview action with a visible selection. Keep
  **Jump to** and **Open to the side** distinct and per location.
- Prefer live text, including unsaved edits, over saved prose. Resolve
  the range against that same version. Revalidate on refresh, including
  when the key stays the same. Discard late results for older selections
  or source versions if loading asynchronously.
- For a scene, supply surrounding paragraphs and the precise match.
  For Codex prose, fields and whole entries, show the entry name and
  relevant text or labeled values. Handle insertion points and Unicode
  boundaries. Never guess a match from the first occurrence of a quote.
- For changed, unplaced, missing or unreadable locations, retain the
  recorded excerpt where available, clearly distinguish it from current
  text and keep recovery actions. Clear the previous highlight immediately.

## 4. Render context and preserve the editing workflow

Use one source presentation for both arrangements. Inline, show a short
excerpt centered on the match. In the wide column show the source title
and scrollable text using manuscript typography and themed highlighting.
Bring the target into view on selection or location change. Keep manual
scroll position through unrelated updates. Avoid duplicating the same
excerpt in detail when the preview is visible. Keep evidence, discussion
and before/after comparisons in detail.

Selection must never open a document, change editor selection, take focus
from the list, write to the project or add history entries. Preserve
Enter, double-click, Back and the successor selection after a decision.
When a split, zoom change or panel resize removes the preview, retain
the selected location inline. If focus was inside a disappearing column,
return it to the corresponding detail control. Preserve the search,
filters, list position and any in-progress reply.

## 5. Verify and document

Add Rust tests alongside `workspace/tests/review.rs` and the layout helper.
Cover threshold boundaries at two scales, drag limits and restoration,
rapid navigation, live edits, repeated text, missing sources, Codex fields,
multiple locations, read-only decisions and refresh after applying a fix.
Check preview navigation leaves a dirty neighboring editor untouched.

| Capture or exercise | Acceptance |
|---|---|
| 1280×720 and 1280×800 fullscreen | Two columns at default scale with the default binder. No clipped controls or horizontal scrolling. Review a fix without opening another pane. |
| 2560×1440 fullscreen | Three columns with readable prose and visible match. Arrow through results and scroll the preview independently. |
| Open to the side, resize, close split | Real editor remains editable. Issues adapts to its own width and restores the preview when space returns. |
| Narrow pane and larger interface text | Filters collapse, buttons wrap and list/detail navigation remains keyboard accessible. |
| Long discussion, suggestion diff, stale record, empty results | Evidence and actions remain reachable. No stale preview or empty reserved column. |

Check focus rings and highlights in light, dark and high contrast themes.
Update `crates/longhand/manual/story.md` under Issues, reconcile the
[page specification](issues-page.md) with the verified behavior and record
the final breakpoints here. Run `cargo nextest run --profile agent`,
`cargo xtask lint` and `cargo lint-rs`. Report the capture paths, checks
and any remaining limitations.
