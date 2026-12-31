# Scenes

Each scene is a UTF-8 HTML file in `manuscript/scenes/<id>.html`. Format 4
uses a small XML-well-formed subset of HTML so a text editor, browser and
XML parser can all read it. The body is the sole copy of the prose. The
inert template holds XML-escaped YAML for the inspector. Editing prose
keeps the YAML including comments. Editing the details retains unknown
fields.

```html
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml">
<head data-longhand-version="1"><meta charset="utf-8"/><title>Longhand</title>
<link rel="stylesheet" href="../longhand.css"/>
<template id="longhand">id: dockside
title: Dockside
pov: mara-voss
status: draft
synopsis: Mara arrives in Port Calder and is met by no one.
threads: [the-inheritance, smuggling-ring]
time: { at: "1182-03-14T18:00", calendar: calder }
goal_words: 2500
</template></head>
<body>
<p>The ship came in on the evening tide, and <em>nobody</em> was waiting.</p>
</body>
</html>
```

The `.html` extension lets browsers open scenes directly. The version on
`head` identifies the Longhand HTML profile independently of the project
format. An absent version still requires full validation.

Blocks are paragraphs (`p`, optionally `class="centered"`), headings,
`blockquote`, groups of centered paragraphs (`div class="centered"`),
`hr` and footnote definitions (`aside data-note`). Inline
elements are `em`, `strong`, `br`, `span class="smallcaps"` and footnote
references (`sup data-note`). The writer uses data attributes to retain
alternate delimiters, escaped punctuation, a final newline and characters
XML cannot express. A bare `body` or
`article` uses details from the file name. The reader rejects malformed XML
and unsupported body elements. It never runs scripts or loads resources.

## Custom fields

Format 8 adds a `custom` mapping in the template YAML. The keys and types
come from the project's [planning fields](../improvements/manuscript-fields.md).
For example, `custom: { tension: 0, location: dockside, clue: false }`.
Dates use `at` and an optional `calendar`. References are IDs with the target
namespace determined by the field's kind. Multiple choices and references
are arrays. A missing key means unanswered. Removed fields keep their data.

## Templates

Format 7 adds an optional `template` key in the YAML metadata. It is the stable ID of a [scene template](../improvements/chapter-and-scene-templates.md). Missing keys follow the current default. Unknown IDs survive subsequent saves.

## Draft formatting

Named styles use the class `lh-<style-id>` on a paragraph or inline span.
Longhand generates `manuscript/longhand.css` from the manifest and built-in
styles. Scene files link only to this stylesheet. Direct formatting uses
CSS declarations on the same element. The declaration takes precedence over
the class.

```html
<p class="lh-letter" style="text-indent:-8pt;">Dear <span style="font-family:'Source Serif 4';color:#2456AB;">Mára</span></p>
```

In the internal editor buffer the same paragraph reads

```markdown
[]{.para style=letter first=-8}Dear [Mára]{.run color=#2456AB font=Source+Serif+4}
```

An empty paragraph marker goes first. Inline spans nest. Unsupported
properties or incomplete syntax stay literal. Font names encode spaces
as `+` and a literal plus as `%2B`. A style reference is a stable slug
in the project's `[styles]` table. Each definition has a display name,
a paragraph flag and a properties table. Without an explicit paragraph
style, use `body` if defined. Resolve paragraph properties first, followed
by character style and direct character properties. The project checks the class against its effective style definitions and requires the appropriate paragraph or character type.

- Character properties include `font`, `size` (6–144 points), `color` and
  `highlight` (text background). Both accept `auto`, literal `#RRGGBB` or
  [permanent color slots](../ui/themes.md#page-appearance) `palette-0` to
  `palette-7`. Use `yes` or `no` for `bold`, `italic`,
  `underline`, `strike` and `caps`.
- Paragraphs also accept `align` (left, center, right or justify), a line
  spacing multiplier `line` (1–4), and `left`, `right`, `first`, `above` and
  `below` (0–288 points). A negative `first` gives a hanging indent.

CSS accepts the following declarations with the ranges above.

| Property | Values |
|---|---|
| `font-family` | One single-quoted family name using letters, digits, spaces, hyphens, periods, plus signs and underscores |
| `font-size`, `margin-left`, `margin-right`, `text-indent`, `margin-top`, `margin-bottom` | Decimal points with a `pt` suffix |
| `font-weight`, `font-style`, `font-variant-caps` | Respectively `bold`, `italic`, `small-caps` or `normal` |
| `--lh-underline`, `--lh-strike` | `0.06em` to draw the line or `0` to suppress it |
| `color`, `background-color` | RGB hex, `var(--color-palette-0)` or `var(--highlight-palette-0)` through slot 7, respectively `CanvasText` or `transparent` for automatic |
| `text-align`, `line-height` | Alignment and unitless spacing multiplier |

An optional `data-lh-order` lists property keys in the original editor order
when needed to keep annotation offsets stable. Values come from CSS and the
style class. Every key must appear exactly once.

Use each property once. Paragraph-only declarations belong on `p`.
Unsupported elements, attributes, classes, resources and declarations cause
a file problem. Scripts, event handlers, custom stylesheets, comments and
other declarations are outside the subset. Artwork paths start with
`../../media/` and point to supported project images. Percent-encode spaces, URL delimiters and non-ASCII characters. Use explicit closing
tags for non-void elements. Repair the source and reload the scene.

## Tables and grids

A table contains one `tbody` of `tr` rows with `td` cells. A grid uses
`<div class="grid columns-2">` with one `<div class="cell">` per cell.
Both are rectangular with 1–32 rows and 1–6 columns. Cells contain one
line of inline prose. Reading and export preserve row order as paragraphs.

In the buffer, rows are consecutive lines with a kind and column count,
a separator between cells and a closing marker. The following table has
two rows. The grid uses `grid` in the same position.

```text
⟪table:2⟫Place⟫⟪Time⟪/⟫
⟪table:2⟫Dockside⟫⟪Dusk⟪/⟫
```

## Markdown dialect

The editor decodes the HTML into a common text buffer with a small set of
Markdown conventions. Editor commands, MCP
tools, searches, annotations and export readers use its text and offsets.
Saving turns it back into HTML. Each blank line separating paragraphs is a
block boundary. A backslash and newline represent a hard line break.

- Paragraphs
- *Emphasis* and **strong**
- Scene breaks (`***` on a line by itself, or `#`)
- Block quotes, used for epigraphs and letters
- Headings inside a scene (`##` and lower; `#` is reserved for chapter titles on export)
- Footnotes: `text[^1]` … `[^1]: note`, in GFM/Pandoc syntax
- Centered blocks: Pandoc fenced divs, `::: centered` … `:::`
- Small caps: Pandoc bracketed spans, `[The End]{.smallcaps}`

The syntax for centered blocks and small caps follows Pandoc in the buffer
and in Markdown export. Formatted prose hides the small caps delimiters.

Other syntax is preserved verbatim, shown as raw text and passed through on
export.

Typographic quotes and dashes are stored as Unicode. The editor can
autocorrect as you type (`--` → `—`, straight quotes → curly quotes).
