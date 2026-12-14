# Scenes

Markdown body with a YAML frontmatter block. YAML is the convention most
Markdown tools (Obsidian, Pandoc, static site generators) understand. All other
Longhand files are TOML.

```markdown
---
id: dockside
title: Dockside
pov: mara-voss
status: draft            # idea | outline | draft | revised | final
synopsis: Mara arrives in Port Calder and is met by no one.
threads: [the-inheritance, smuggling-ring]
time: { at: "1182-03-14T18:00", calendar: calder }
goal_words: 2500
---

The ship came in on the evening tide, and *nobody* was waiting.
```

## Markdown dialect

Longhand uses a deliberately **small subset** of CommonMark. This keeps the
rendered editor view practical to build and keeps export predictable.

- Paragraphs
- *Emphasis* and **strong**
- Scene breaks (`***` on a line by itself, or `#`)
- Block quotes, used for epigraphs and letters
- Headings inside a scene (`##` and lower; `#` is reserved for chapter titles on export)
- Footnotes: `text[^1]` … `[^1]: note`, in GFM/Pandoc syntax
- Centered blocks: Pandoc fenced divs, `::: centered` … `:::`
- Small caps: Pandoc bracketed spans, `[The End]{.smallcaps}`

The syntax for centered blocks and small caps follows Pandoc, so the files
also convert correctly with Pandoc outside Longhand.

Other syntax is preserved verbatim, shown as raw text and passed through on
export.

Typographic quotes and dashes are stored as Unicode. The editor can
autocorrect as you type (`--` → `—`, straight quotes → curly quotes).
