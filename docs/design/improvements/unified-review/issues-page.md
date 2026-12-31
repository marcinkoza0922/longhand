# Issues page and navigation

[Specification](README.md) · [Review records](records.md) · [Automatic checks](checks.md)

## One destination

Open **Issues** in the active editor pane through **Story › Issues**, the
palette, the view picker or the binder. Reuse the Findings document’s
open, keep, Back, Forward, split and startup behavior. Never replace a dirty
pane if saving or switching failed. Reuse an already visible Issues page.

The binder today has Manuscript, Codex and Notes tabs. The old Editorial
tree described in parts of the manual is absent. Add a compact, fixed
**Editorial** section with an **Issues** button below the scrolling tree,
shared by the three tabs. One row, accessible with Tab, never filtered by
the binder search. Keep the current tab, scroll and filter. Give the row a
selected state while its page is active. Show the count of open saved
feedback (including the writer's) when nonzero. Explain its scope on hover.
Use the same count wherever a project feedback count is needed. The page
total additionally includes matching live results and stale records.
Remove the separate proposal count. No permanent stage or pass badge.
Keep the current document’s language count separate.

Remove **Project Review** from the bottom panel. Retain Search and Highlights,
including their focus, shortcuts and visibility behavior. Remove the separate
Findings document, its inspector duplication and menus after equivalent
actions work on Issues. Keep **View › Reading Mode** and **View › Marks**.

## Reading and deciding

Illustrative layout with one issue selected. Numbers here describe the
displayed group totals before collapsing.

```text
Issues   [Search feedback…         ×]                    7 items   Order [Stage priority ▾]
Filter by   Scope              Type           Author         Status
            [Whole project ▾]  [All types ▾]  [Everyone ▾]  [Open ▾]
─────────────────────────────────────────────────────────────────────
▾ Feedback · 3                 │ Issue · Contradiction
  Issue · Mara’s eye color     │ Mara’s eye color changes
  Ch. 2, Ch. 8, Mara    Open   │ Alex · 12 December
  Comment · Does she know?     │
  Ch. 5 · Arrival       Me     │ Chapter 2 · The quay        Jump to
  Suggestion · Appearance      │ “Her blue eyes …”
  Mara Voss             Agent  │ Chapter 8 · The letter      Jump to
▸ Stale records · 1            │ “Her green eyes …”
▸ Spelling · 2                 │ Codex · Mara › Appearance   Jump to
▸ Grammar · 1                  │ Eyes · Green
                               │ Related suggestion        Preview
                               │ [Reply…] [Resolve] [Dismiss…] [More ▾]
```

- The page owns its details even with the inspector hidden. Avoid a second
  copy in the inspector while Issues itself is focused. Keep a selected
  item’s type, source, author, state, supporting text and next decision in
  view. Show the original and proposed values for suggestions. Show all
  locations, evidence, uncertainty, changes since reporting, discussion and
  related suggestions for an issue. Preserve dismissal reasons and bylines.
- Select a row with one click or arrows. **Jump to**, Enter on a selected row
  at wide widths, or double-click opens the exact source and focuses the
  target, scrolling or expanding as needed. For multiple locations use the
  first valid one in the filtered scope, with a separate action per location.
  A missing source opens details with recovery choices. Offer **Open to the
  side**. Avoid overwriting an unrelated dirty editor. Back restores the
  query, scroll, selection and focus.
- Show **Reply…**, **Resolve**, **Reopen**, **Dismiss…**, **Accept**,
  **Reject**, check fixes or **Mark up to date** only as applicable.
  Use [the same controls](suggestions.md) in the inspector and inline.
  Never accept on row activation. **More** holds secondary actions such as
  **Add location…**, **Link suggestion…**, **Place at selection** and
  **Delete issue…**. Confirm permanent deletion, name the affected discussion
  and preserve linked suggestions. Explain whether History can restore it.
- After a successful decision select the successor in the old order if the
  row leaves the results, then the predecessor, then the empty state. Keep
  the row in place if still visible. Preserve identity when updates arrive.
  An in-flight decision disables duplicate submissions. Failure retains
  selection, entered text and the failing action with a way to retry.

## Filter and count

| Control | Behavior |
|---|---|
| Scope | Whole project by default. Choose a manuscript, folder/chapter subtree, scene, all Codex entries or an entry. Offer the previous scene or entry by name. Use stable IDs. |
| Type | All types, Issues, Comments, Suggestions, Spelling, Grammar, Stale records. Issues offers the six existing kinds. |
| Author | Everyone, Me, individual readers and agents, Automatic checks. A stored Harper suggestion has author Harper. Use the root author for threads. Group unnamed local writers as Me. |
| Status | Open by default, Closed, All. Closed includes decided saved items with specific outcome labels. Allow narrowing to an outcome such as Dismissed. Live checks have no closed history. |
| Order | Stage priority, Reading order, Newest first. Stage priority is the initial choice. Preserve a manual order. |
| Search | Match summary, body, quote, suggested text, replies, author and location by the app’s fuzzy search. Rank within groups, breaking ties by selected order. Clear search independently. |

Combine filters with AND. A multi-location issue matches any directly linked
location in scope and appears once. Include unplaced scenes in Whole project.
Keep excluded scenes reviewable. A Codex-only item appears under Codex, its
entry and Whole project. Include record suggestions in the corresponding
scope using their real target or explicit book. Stale records also match
their source scenes. Do not infer ownership from a character mention. Changing
scope to a deleted target shows **Choose scope…** with no results until
corrected. Never silently widen a missing target.

**Add to Issues** in the returned DOCX comparison brings in only the selected
items. Preserve the [existing matching rules](../returned-drafts.md).
On success open Issues at the first new item. Provide a temporary **This
import** filter using the returned-file identity. If nothing was added,
keep the comparison open and explain why. After a partial write show the
saved count, refresh both panes and allow retry without duplicates.

Within groups use manuscript order, passage offset, unplaced scenes, then
entry title and field order, then remaining records. Tie-break by stable key.
Newest first uses creation time, undated last. Show counts after filtering,
before collapse. Group toggles are independent. Selecting a single type opens
its group. Remember deliberate group choices and order per project in local
UI state. Keep search, author, scope and status for the pane’s lifetime.
**Clear filters** returns to whole project, all types, everyone, open and
empty search. Indicate automatic checks still running as described in
[checks](checks.md).

## Commands and focus

- Use one **Open issues** action (`workspace::OpenIssues`). Standard
  `Ctrl+Shift+R`, Helix/Vim `leader r`. The **List spelling and grammar issues**
  palette command and the **Spelling and grammar** count in the status bar open this
  page scoped to the current document with both check groups expanded
  (`Ctrl+Shift+D`, `leader d`). Capture the document before switching.
  A scoped shortcut displays its active filters and replaces incompatible
  ones. Explicit **Open issues** returns to all open project items.
  Bind **Clear filters** to Shift+F, including in an empty list.
  **Resolve comment** acts on the selected open comment in Issues.
  Enter on a focused button runs that button.
- Validate current scene locations against the original source before
  hiding formatting delimiters and mapping the preview highlight.
- **Next/Previous review item** (`F7` / `Shift+F7`, `] r` / `[ r`) steps
  through open results in the last Issues scope and order from anywhere.
  Skip collapsed groups, wrap once and open the target with its Review
  detail. With no prior page use default open results. Explicitly closed
  filters offer **Show open items**. Keep document diagnostic keys
  (`F8`, `Shift+F8`, `Ctrl+.`) and previous/next issue location commands.
- Tab follows search, filters, list, detail and actions. Provide Home/End,
  Page Up/Down, arrows and Helix/Vim j/k on the list. Enter on a group toggles
  it. In a narrow pane Enter or a click opens the detail first. **Back to
  list** or Backspace there restores the row. Escape dismisses the top layer,
  clears focused search, backs out of narrow detail, then returns to the
  previous document or binder. Respect input fields and IME.
- Keep **Issues**, **Add Comment…**, **Suggest Change…**, **Report Issue…**,
  **Add to Issue…** and **Suggesting** directly in **Story**. Group
  **Mark Scene Reviewed**, **Reopen Scene Review** and **Next Scene to
  Review** under **Story › Scene Review**. Keep Go navigation,
  **Agent › Undo Agent Task…**, Highlights,
  draft marks and unrelated commands reachable. Remove Proposals, Findings
  and Revision Pass submenus. Update palette, keymaps and native menus as
  one change. Keep “finding”, “proposal” and “project review” as search words.
- The **Review** inspector tab shows feedback, unplaced items and checks
  for the current document independently of page filters. Include the
  active scene in Continuous draft. Selecting an item opens its detail and
  jumps to its first placed passage in the current document. Clicking a mark
  selects its detail. In collapsed rows, mark the quoted passage with a
  2 px line ending at the right edge of the group icon. Use the icon's
  color at 75% opacity. Start separators at that edge. Align the quote, feedback,
  metadata and expanded details with the group label, even when a row
  has no quote. Soften the quote and row
  separators to give the feedback or replacement the most contrast. Keep
  the author and reply count small and muted. When a row opens, replace
  the short line with a 2 px primary accent along the whole item's left
  edge and highlight its header with `list_active`.
  **Show in Issues** reveals the same key, adjusting
  filters explicitly. Keep the editor selection when borrowing focus.

### Contextual commands

| Action | Standard | Helix and Vim |
|---|---|---|
| Add comment | `Ctrl+Alt+M` | `leader c c` |
| Suggest change | `Ctrl+Alt+Shift+M` | `leader c s` |
| Accept selected suggestion | `Ctrl+Alt+A` | `leader c a` in prose, `a` in Issues |
| Reject selected suggestion | `Ctrl+Alt+X` | `leader c x` in prose, `x` in Issues |

Dispatch to the focused target only. A keyboard decision requires a
visible suggestion preview. If several marks overlap and none is selected,
open a chooser. Never act on a previously selected row from another pane.
Use the palette and menus for new commands with no default binding.
Register keymaps before building menus. In Issues list focus, keep the
former status, type and current-document shortcuts (`s`, `t`, `i`) and
reserve Delete for **Delete issue…** on an actual Issue. Never intercept
these keys in a search or reply field.

## Layout and exceptional states

The [responsive layout](issues-layout.md) shows the source below the
decisions or in a separate scrolling column. The list shows every outcome.
The detail byline includes outcomes other than Open.

Use the [style guide](../../ui/style-guide.md). Retain a GPUI view with
search input and list state, scroll handles, subscriptions and focus.
Use standard small controls, a virtualized grouped list and independently
scrolling detail. Below 38.1 rem show list then detail. From 38.1 rem
clamp the list between 16 and 28 rem and reserve at least 22 rem for detail.
From 84 rem start with 22 rem for the list and 28 rem for decisions.
Reserve at least 30 rem for the source when present. Each divider takes
one pixel. Remember dragged widths separately per arrangement.
Collapse secondary filters
into **Filters** with active count before clipping search or actions.
Use standard header geometry, aligned insets, semantic tokens, active row
and separate focus border. Remeasure after zoom, content or width changes.
Name icon buttons, expose status in words and restore focus on dismissal.

- Empty project feedback after checks finish → “No open items. Select text
  in a scene or open a Codex entry to leave feedback.”
- Filtered empty → “No matching items.” Offer **Clear filters**.
- Unreadable data → show affected path and **Retry** alongside other results.
  A failed check must never imply a clean manuscript.
- Readonly or conflicted → navigation and copying remain available. Explain
  the blocked write at the disabled control and provide the recovery action.
