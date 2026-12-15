# Backlog

Changes the writer has asked for that still need design before they can be
scheduled (raised 2026-12-14). Each says how things are today and what
designing it has to settle. When one is designed, it moves to the part of
the design it belongs to and gets a milestone; remove it from here.

## Comments kept in `longhand.toml`

Novel settings change one key at a time and keep the file's comments, but
other commands still rewrite the file whole and drop them: Add to
dictionary, Progress's goals, revision passes, and Commit anyway in Large
files. They should all write through the same one-key path
(`Project::write_manifest_text`).

## A layout editor for publishing

A proper layout editor, built on Typst (which already makes the PDF export,
[Export](import-export/export.md)), with fuller formatting for writers who
publish: trim sizes, margins, fonts, chapter openings, drop caps, running
heads, front and back matter.

- Long-term. To settle: whether it is a set of options over Longhand's
  Typst templates or editing the Typst itself with a live preview; where
  the layout lives (committed in the project); how it relates to the
  manuscript format, which stays fixed by convention.
