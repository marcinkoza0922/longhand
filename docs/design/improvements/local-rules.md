# Local rules and prose statistics (milestone 47)

> **Superseded.** Local rules and prose statistics were removed in
> [Editorial cleanup and Language Codex category](editorial-cleanup-and-languages/README.md).
> Kept here for historical links.

“How often do I use *for a moment*?” has a countable answer. “Does it
sound repetitive in this chapter?” is a question for the writer or an
[editorial check](editorial-checks.md). Make it easy to move from the
count to the sentences.

## Rules

Under [Editorial](editorial-guidelines.md) › **Rules**, offer a literal
word or phrase, a preferred spelling or capitalization, a regular
expression, or a repetition limit in a word window. Give each rule a
name, stable ID and enabled state. Allow a message and an optional
preferred form. Preview the matches in context before saving. A
selection in the style sheet can seed a new rule for the writer to
complete.

Open Rules in a pane, with the source scene named on the scope button.
Without a scene, ask the writer to select a scope. The first form takes
a phrase and an optional preferred spelling. It matches whole words
regardless of case. Compose the same rule for preview and save, preserving
the file's comments, exceptions and existing rules. Advanced opens the
TOML draft for direct editing. Starting from selected words on the style
sheet keeps the sheet open in its own pane.

Store explicit rules in `editorial/rules.toml`. For example,

```toml
[[rule]]
id = "harbourmaster"
name = "One word for the harbourmaster"
kind = "literal"
pattern = "harbour master"
whole_word = true
match_case = false
preferred = "harbourmaster"
enabled = true

[[rule]]
id = "for-a-moment"
name = "Repeated pause"
kind = "repetition"
pattern = "for a moment"
window_words = 250
max_occurrences = 2
enabled = true
```

The third occurrence within 250 words triggers a result with links to
the others. Count from the start of each match. Use manuscript order
within the selected scope, crossing scene boundaries within a book.
Reset at a book boundary. Explain these choices beside the rule.

## Results and counts

- Run on demand over a scene, section, book or project. Offer optional
  checks while editing a scene, after typing pauses. Label the smaller
  scope. Run locally in the background and discard outdated results.
- Use visible prose and map each match back through formatting. Ignore
  metadata, markup, cuts and footnote definitions. Reuse the whole-word,
  case and regular expression conventions of [Find](../editor/find-replace.md).
  Skip empty matches. Report invalid patterns against their own rules
  and preserve the writer's file.
- Show totals by scene and chapter, frequent words and phrases, repeated
  neighbours and sentence lengths. State the counting convention and
  show the source sentences. Keep the figures descriptive. Offer the
  results to [datasets](datasets.md) when available.
- Step through occurrences, ignore a deliberate exception, or create a
  finding to keep for later. Tie exceptions to the rule and the anchored
  wording so they survive nearby edits and can be reconsidered when the
  wording changes. Keep transient matches out of Findings and project
  history. Respect Clean Page and the writer's mark settings.
- Offer a preferred form as a suggestion where the match can be replaced
  safely. Recheck the quote before applying. Preserve formatting and
  undo. Rules never silently change prose or block saving or exporting.

## Check

Try the examples across a scene break, an italic word, a chapter
boundary and two manuscripts. Verify the third occurrence and the
window edge by hand. Test an invalid expression, curly apostrophes,
overlapping phrases, an ignored occurrence and a later edit. With no
agent running, check that every count opens the right passage and that
a background scan leaves typing responsive.
