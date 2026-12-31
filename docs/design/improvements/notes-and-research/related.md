# Related items (Phase 7)

While drafting a crossing, keep the marked ford on a map beside the
scene. Return to that exact mark from the scene or find the scene from
the map. Use the same workflow for a Codex entry.

## From either pane

1. Offer **Link Note or Research…** in Edit and the command palette. From
   a scene or Codex entry, search Notes and Research by name and path.
   From a page or file in either root, search scenes and entries by title,
   with book or type for context. Use the active scene in Continuous draft.
   Exclude folders and books. Links apply to the whole scene or entry.
2. List a compatible target once at the top as **Other pane**. After
   choosing a target, offer the whole item or a saved detail, listing
   the selected detail first. Skip this step without saved details.
   A selected image or PDF observation, named view or recording
   observation has a persistent UUID. Use whole pages for bookmarks,
   including moments, and whole recordings for transcript cues, which
   lack stable individual IDs. Never infer a detail from scroll or time.
3. Show a collapsible **Related** group only with matches in the active
   inspector, including all reverse matches on an item. Respect a hidden
   inspector. **Related notes or research…** lists the same rows by keyboard, including
   **Remove link**. Name the counterpart and detail in each row.
   Use searchable pickers with arrow keys, Enter to choose, Escape to
   cancel and return focus. Keep repeated choices harmless.
4. Open beside the source using [pane rules](../../ui/side-by-side.md).
   Reuse an open target. Preserve draft selection, scroll and undo and
   stop on failed saves. Resolve detail IDs again before jumping. Show
   saved text when the source is unavailable or changed. Require the
   viewer's edition check before applying geometry or seeking. Never
   autoplay or open a browser. Discard late results after navigation.

## Project data

Use one optional top-level `related.toml`, versioned with the project.
One row per unique combination, including the optional detail. Whole and
detail links can coexist. Resolve owner IDs by kind and slug, item IDs
through [item records](storage.md), detail IDs within the named item.
Derive both directions from the same rows. Read metadata once per refresh,
never load source bytes or scan the project during render.

```toml
[[relations]]
kind = "scene" # or "entry"
owner = "crossing"
item = "612c7b5e-8d98-4217-a2c8-7d88a708fb61"
detail = "bb43fe85-ad30-42d6-b8cc-3227935bcf1f"
```

Save both panes and checkpoint before changes. Upgrade to format 16 on
first use, then assign any missing item ID. Retry can reuse an unused
identity. Opening old projects writes nothing. Validate paths, reject
malformed records and conflicting edits, use atomic checked writes.
Keep unrelated editing available on failure. Include in History,
archives and independent copies. Refresh after external edits and
restore. Restoring prose alone leaves relationships alone.

## Lifecycle and checks

- On explicit scene or entry ID edits preflight and retarget the rows.
  Test both changes and allow explicit Codex round trips to restore IDs.
- Follow moves and title changes by ID. Follow [split and merge](../../editor/split-and-merge.md)
  semantics, keeping links with the original scene on split and combining them
  into the survivor on merge, including binder consolidation and undo.
- Keep missing endpoints visible by ID from the surviving side. Reserve
  referenced slugs against automatic reuse. Restoring the same IDs
  reconnects them. Repair by relating the replacement and removing the
  old row. Removing a relation never deletes its endpoints.
  Before deleting an endpoint in Notes or Research, show the count of
  affected links and name the first few owners. Compare the actual links
  at confirmation so a changed destination requires a fresh decision.
- Test both directions, repeated adds, stale writes, missing details,
  path reuse, merge, restore and archives. Exercise the keyboard path,
  narrow panes, switching focus and a dirty draft. Check untouched
  projects and unchanged exports, binder, prose marks, mentions and
  agent search. Add no MCP tools or passage links. Update the manual
  with creation, navigation, recovery and project compatibility.
