# Automatic checks

[Specification](README.md) · [Issues page](issues-page.md) · [Language tools](../../editor/language-tools.md)

## What gets checked

The same local Harper results feed inline marks, the Review inspector,
Issues and Progress. Keep the current on-pause checks for the visible
editor. Expand coverage so a project query can find a misspelling in an
unopened chapter or Codex entry. No server, network request or external
agent is involved.

- Check all saved scene prose in scope, including unplaced scenes in Whole
  project. Use the owning manuscript’s effective style, language settings,
  dictionary, names, aliases and Language lexicons. Preserve existing syntax,
  image, code and footnote exclusions.
- Check Codex entry Notes, summary and free-form long text fields using
  project defaults. Skip names, aliases, lexicons, identifiers, dates,
  enumerations, numbers, references, structured values and schema labels.
  Report the entry and field for each result. Use the same source string
  and offset convention in the field editor and checker.
- Map `DiagnosticKind::Spelling` to Spelling. Put Grammar, Punctuation, Style
  and Other under Grammar, retaining the precise subtype and rule in
  detail. Show the marked excerpt, diagnostic message and every available
  fix. Zero fixes is valid. Use the existing theme and distinguish marks by
  name and underline pattern.
- Stale records remain a separate derived group. Keep the existing
  [source comparison](../story-continuity.md) and **Mark up to date**.
  Show changed or missing scenes. Revalidate source hashes before updating.
  A changed Codex record can have both open feedback and a stale warning.

## Work scheduling

1. Start scoped background checking when a page requests live counts or
   results, including a Proofreading summary in Progress. Do no project scan
   on startup solely for a binder badge. Keep inline checking independent
   of visiting Issues. Include both dirty panes. Prefer the current live
   text over a saved or retained copy for the same document.
2. Capture immutable work units of document ID, text slot, source revision,
   text and checker generation. Build off the UI thread. Reuse
   `Project::language_checker_builder_for_scene` and
   `language_checker_builder` in `project/settings.rs`. Group equivalent
   effective settings. Bound the queue and keep interactive checks ahead
   of background work. Harper serializes checks within one checker, so a
   scan must yield between documents. Avoid building a dictionary per scene.
3. Keep one workspace cache indexed by target, source revision and checker
   generation. A current editor result replaces its corresponding scan
   result. A result from old text, an earlier project, removed field,
   superseded checker or cancelled request cannot win a race. Invalidate
   touched slots on edits and folder moves that change effective style.
   Invalidate affected checkers on dictionary, name, alias, lexicon, rule,
   language and style changes. A stage change only affects ordering.
4. Publish batches through retained GPUI tasks and weak handles. Merge by
   identity, preserve the selected source and avoid stealing focus or
   scrolling the list on each completion. A changed result may recover
   selection by unique rule, slot and exact contextual match. Always
   revalidate the actual fix on the current revision. Never use the editor’s
   diagnostic array index across a refresh.
5. Show **Checking 12 of 80 documents** and counts so far. A document
   completes when all its slots finish. **Stop checking** leaves available
   results and marks the count partial. **Resume** checks outstanding work.
   Failed targets show **Retry**, scope and reason. Keep saved feedback
   usable during a scan. Leaving the last requesting surface cancels pending
   scan work. Keep valid session results and editor checks. Never write
   transient diagnostics into the project.

## Decisions

- One click on a named fix applies it through the source’s normal checked
  editing path. Use the fix’s own range, which may differ from the
  diagnostic range. Validate revision, source boundaries, rule and
  displayed replacement. Refresh on mismatch. For an unopened source,
  open the correct target first, keep a way back to the list and run
  through that editor’s normal undo path.
- Preserve **Add to dictionary**, **Add to language lexicon…** and
  **Ignore** where applicable. Ignore has its current project-wide meaning
  for that rule and exact wording. Make the scope clear. Recheck affected
  results. Fixed warnings vanish automatically. No Resolve on live checks.
- [Review inspector plan](../review-inspector.md) removes single and bulk
  conversion of checks into suggestions. For existing suggestions match
  target, exact source range, expected text and replacement. Preserve
  Harper attribution and rule context. Fold the exact linked check
  into its open suggestion, with the diagnostic message visible. On a
  diagnostic-only filter, expose the linked row there with **Review
  suggestion**. Count once in mixed results. After rejection show any
  still-valid diagnostic again. No automatic conversions.
- Keep the status bar count local to the active scene or entry. Label it
  **Spelling and grammar** with its number. Clicking opens that source’s
  filtered Issues page. Stale or partial project counts cannot replace it.

## Verify

Use the existing test lint adapter to force out-of-order answers and a
failure. Check two different books, a shared entry, a disabled rule, a
new alias, a lexicon term and a moved scene. Include two identical words
on one line. A fix in one must leave the other untouched. Confirm the
project can be closed mid-scan, a project with no eligible text reaches
zero, and reopening Issues reuses valid results. On a long manuscript,
verify typing, navigation and cancel work before the scan finishes.

Match explicit ignored occurrences against raw results before folding suggestions or counting issues. Review can display the matching ignored rows separately.
