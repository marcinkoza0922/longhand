# Language tools

- Spelling and grammar come from embedded `harper-core`.
- A project dictionary is generated from entity names and aliases, plus a
  user dictionary in `longhand.toml`.
- Harper diagnostics appear as squiggles. Fixes are available inline and as
  `suggestion` annotations if you want to review them in a batch.

**In the app** (milestone 4): `longhand-core` (`language`) wraps Harper:
it checks a scene's Markdown and returns diagnostics with byte ranges,
messages and fixes, skipping Markdown syntax, footnote definitions and
entity names. `longhand.toml` holds the settings:

```toml
[language]
dialect = "british"                        # american (default), british, canadian, australian, indian
dictionary = ["Calder", "harbourmaster"]   # "Add to dictionary" appends here
disabled_rules = ["SentenceCapitalization"] # Harper rule names
enabled_rules = ["OxfordComma"]            # turn a default-off rule on
ignored = [{ rule = "AnA", text = "a" }]   # "Ignore" appends here
```

Rules that misfire on fiction (deliberate fragments, dialogue tags) are off
by default; the defaults live in `language` and are listed in the manual.
They were chosen by running the checker over test prose and four novels
from Project Gutenberg (`cargo run -p longhand-core --example check`).

The scene is parsed with pulldown-cmark, with the options the editor uses,
and only the prose goes to Harper's plain-English tokenizer (not Harper's
own Markdown parser, which lints footnotes and doesn't know Pandoc's fenced
divs and bracketed spans). Harper takes about 100 µs a word, so the checker
keeps each paragraph's lints: re-checking a long scene after an edit takes
a few milliseconds, and a scene seen for the first time about 0.1 s per
1,000 words. Building the first checker in a process takes about 0.4 s
(Harper loads its dictionary and models); later ones take a few
milliseconds. Harper is optimized in dev builds too (`Cargo.toml`).

Checking runs on a background thread after typing pauses, and diagnostics
follow edits until the next check. A squiggle's hover card lists the fixes
and "Add to dictionary" (for spelling) or "Ignore" (for grammar, punctuation
and style issues, silencing that rule on that exact text); `]d`/`[d` (Helix/Vim)
and `F8`/`Shift+F8` move
between diagnostics and show the card. "Fix spelling or grammar issue"
(`Ctrl+.`; `Space a` in Helix, `z=` in Vim) picks a fix for the one at the
cursor, or applies it if there is only one; "Add word to dictionary" (`zg`
in Vim) takes the misspelling or word at the cursor. "Turn diagnostics into
suggestions" adds one `suggestion` annotation (author `harper`) per
diagnostic with a fix, skipping changes an open one already proposes. The
status bar shows the local count. Clicking it opens Issues for that
source. Issues and Progress request background checks as described in
[Automatic checks](../improvements/unified-review/checks.md).
