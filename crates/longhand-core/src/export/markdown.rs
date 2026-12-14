//! Markdown export (`docs/design/import-export/export.md`): one
//! Pandoc-compatible file.
//!
//! A YAML metadata block (`title`, `author`, `lang`), then each chapter as
//! a `# ` heading with its scenes separated by the book's scene break, then
//! the footnotes, numbered through the book. Blocks are written back in
//! Longhand's dialect (fenced divs and bracketed spans as Pandoc writes
//! them), and text is escaped so that reading the file back, with
//! Longhand or Pandoc, gives the same text: a paragraph starting with `#`
//! stays a paragraph, a `*` stays a star.

use crate::manuscript::{Block, Book, Inline};

pub(super) fn write(book: &Book) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", yaml_string(&book.title)));
    if !book.byline.trim().is_empty() {
        out.push_str(&format!("author: {}\n", yaml_string(&book.byline)));
    }
    out.push_str(&format!("lang: {}\n", yaml_string(&book.language)));
    out.push_str("---\n");

    let scene_break = scene_break(&book.scene_break);
    for chapter in &book.chapters {
        out.push_str("\n# ");
        out.push_str(&heading_text(&inlines(&[Inline::Text(chapter.title.clone())], &mut LineStart::Yes)));
        out.push('\n');
        let scenes = chapter.scenes.iter().filter(|s| !s.blocks.is_empty());
        for (i, scene) in scenes.enumerate() {
            if i > 0 {
                out.push('\n');
                out.push_str(&scene_break);
                out.push('\n');
            }
            for block in scene.blocks.iter().map(|b| block(b, &scene_break)).filter(|b| !b.is_empty()) {
                out.push('\n');
                out.push_str(&block);
                out.push('\n');
            }
        }
    }
    for (i, note) in book.notes.iter().enumerate() {
        out.push('\n');
        let text = blocks(&note.blocks, &scene_break);
        out.push_str(&format!("[^{}]:", i + 1));
        let mut lines = text.lines();
        if let Some(first) = lines.next().filter(|l| !l.is_empty()) {
            out.push(' ');
            out.push_str(first);
        }
        out.push('\n');
        // The rest of the note is indented by four spaces.
        for line in lines {
            if !line.is_empty() {
                out.push_str("    ");
                out.push_str(line);
            }
            out.push('\n');
        }
    }
    out
}

/// A YAML double-quoted string. Pandoc reads metadata strings as
/// Markdown, so the text is escaped for Markdown first.
fn yaml_string(text: &str) -> String {
    let markdown = inlines(&[Inline::Text(text.to_owned())], &mut LineStart::Yes);
    let mut out = String::from("\"");
    for c in markdown.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The scene break as written: a thematic break as it is (`* * *`), other
/// text (`#`, an ornament) as an escaped paragraph.
fn scene_break(text: &str) -> String {
    let text = text.trim();
    if is_thematic_break(text) {
        text.to_owned()
    } else if text.is_empty() {
        "* * *".to_owned()
    } else {
        inlines(&[Inline::Text(text.to_owned())], &mut LineStart::Yes)
    }
}

/// Three or more `*`, `-` or `_`, all the same, with only spaces between.
fn is_thematic_break(text: &str) -> bool {
    let marks: Vec<char> = text.chars().filter(|c| *c != ' ' && *c != '\t').collect();
    marks.len() >= 3 && matches!(marks[0], '*' | '-' | '_') && marks.iter().all(|c| *c == marks[0])
}

/// Blocks separated by blank lines.
fn blocks(blocks: &[Block], scene_break: &str) -> String {
    blocks.iter().map(|b| block(b, scene_break)).filter(|b| !b.is_empty()).collect::<Vec<_>>().join("\n\n")
}

fn block(block: &Block, scene_break: &str) -> String {
    match block {
        Block::Paragraph(content) => inlines(content, &mut LineStart::Yes),
        Block::Heading { level, content } => {
            let level = usize::from((*level).clamp(2, 6));
            let text = heading_text(&inlines(content, &mut LineStart::No));
            if text.is_empty() { "#".repeat(level) } else { format!("{} {text}", "#".repeat(level)) }
        }
        Block::Quote(content) => prefix_lines(&blocks(content, scene_break), "> ", ">"),
        Block::SceneBreak => scene_break.to_owned(),
        Block::Centered(content) => {
            let inner = blocks(content, scene_break);
            if inner.is_empty() { String::new() } else { format!("::: centered\n{inner}\n:::") }
        }
        Block::Raw(text) => text.trim_end_matches(['\n', '\r']).to_owned(),
    }
}

/// Put `prefix` before each line, or `empty` before an empty one.
fn prefix_lines(text: &str, prefix: &str, empty: &str) -> String {
    text.lines()
        .map(|l| if l.is_empty() { empty.to_owned() } else { format!("{prefix}{l}") })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A heading's text, with a line break as a space and a trailing `#` that
/// would read as a closing sequence escaped.
fn heading_text(text: &str) -> String {
    let mut text = text.replace("\\\n", " ").replace('\n', " ");
    let hashes = text.len() - text.trim_end_matches('#').len();
    if hashes > 0 {
        let at = text.len() - hashes;
        // A `#` that is already escaped doesn't close anything.
        if !text[..at].ends_with('\\') || text[..at].ends_with("\\\\") {
            text.insert(at, '\\');
        }
    }
    text
}

/// Whether the next text starts a line, where block syntax (`#`, `>`,
/// `1.`…) would be read.
#[derive(Clone, Copy, PartialEq)]
enum LineStart {
    Yes,
    No,
}

fn inlines(content: &[Inline], line_start: &mut LineStart) -> String {
    let mut out = String::new();
    for (i, inline) in content.iter().enumerate() {
        let next_alphanumeric = match content.get(i + 1) {
            Some(Inline::Text(t) | Inline::Raw(t)) => t.starts_with(char::is_alphanumeric),
            _ => false,
        };
        match inline {
            Inline::Text(text) => text_into(&mut out, text, line_start),
            Inline::Emphasis(c) => delimited(&mut out, c, false, next_alphanumeric, line_start),
            Inline::Strong(c) => delimited(&mut out, c, true, next_alphanumeric, line_start),
            Inline::SmallCaps(c) => {
                out.push('[');
                let mut inner = LineStart::No;
                out.push_str(&inlines(c, &mut inner));
                out.push_str("]{.smallcaps}");
                *line_start = LineStart::No;
            }
            Inline::Note(n) => {
                out.push_str(&format!("[^{n}]"));
                *line_start = LineStart::No;
            }
            Inline::LineBreak => {
                out.push_str("\\\n");
                *line_start = LineStart::Yes;
            }
            Inline::Raw(text) => {
                out.push_str(&raw_inline(text));
                *line_start = LineStart::No;
            }
        }
    }
    out
}

/// Raw inline syntax, verbatim; except a footnote reference that had no
/// definition, which is escaped so it can't take another scene's note.
fn raw_inline(text: &str) -> String {
    match text.strip_prefix("[^").and_then(|t| t.strip_suffix(']')) {
        Some(label) if !label.contains(['[', ']']) => format!("\\[^{label}\\]"),
        _ => text.to_owned(),
    }
}

/// Emphasis or strong. Spaces at either end of the content go outside the
/// delimiters, where they don't stop them from counting. Delimiters are
/// `*`, or `_` where a `*` would run into another delimiter (`***`) and
/// `_` can still open and close (not inside a word).
fn delimited(out: &mut String, content: &[Inline], strong: bool, next_alphanumeric: bool, line_start: &mut LineStart) {
    let mut inner = LineStart::No;
    let text = inlines(content, &mut inner);
    let trimmed = text.trim_start();
    let leading = &text[..text.len() - trimmed.len()];
    let trimmed = trimmed.trim_end();
    let trailing = &text[leading.len() + trimmed.len()..];
    if *line_start == LineStart::No {
        out.push_str(leading);
    }
    let clash = (out.ends_with('*') && !out.ends_with("\\*"))
        || trimmed.starts_with('*')
        || (trimmed.ends_with('*') && !trimmed.ends_with("\\*"));
    let underscore_fits = !out.ends_with(char::is_alphanumeric)
        && !next_alphanumeric
        && trailing.is_empty()
        && !trimmed.starts_with('_')
        && !trimmed.ends_with('_');
    let delimiter = match (clash && underscore_fits, strong) {
        (false, false) => "*",
        (false, true) => "**",
        (true, false) => "_",
        (true, true) => "__",
    };
    if !trimmed.is_empty() {
        out.push_str(delimiter);
        out.push_str(trimmed);
        out.push_str(delimiter);
        *line_start = LineStart::No;
    }
    out.push_str(trailing);
}

/// Escape text so it reads back as the same text.
fn text_into(out: &mut String, text: &str, line_start: &mut LineStart) {
    let text = text.replace(['\n', '\r'], " ");
    let mut text = text.as_str();
    if *line_start == LineStart::Yes {
        // Leading spaces would be dropped, or make an indented code block.
        text = text.trim_start();
        if text.is_empty() {
            return;
        }
        text = &text[escape_line_start(out, text)..];
        *line_start = LineStart::No;
    }
    for (i, c) in text.char_indices() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '$' | '^' | '~' | '|' | '@' => out.push('\\'),
            // After `]`, these would make a link or a span of what came before.
            '(' if out.ends_with(']') => out.push('\\'),
            '{' if out.ends_with([']', ')']) => out.push('\\'),
            '&' if is_entity(&text[i..]) => out.push('\\'),
            // `[^1]:` at the start of a line would define a note.
            ':' if footnote_ref_line(out) => out.push('\\'),
            _ => {}
        }
        out.push(c);
    }
}

/// Write the start of a line's text escaped if it would start block
/// syntax (a heading, a quote, a list…); returns how many bytes it wrote.
fn escape_line_start(out: &mut String, text: &str) -> usize {
    let first = text.chars().next().expect("not empty");
    let rest = &text[first.len_utf8()..];
    let escape_first = match first {
        '#' | '>' | '-' | '+' | '=' | ':' | '%' => true,
        // `(1)`, `(a)`: a list marker.
        '(' => list_marker(rest).is_some_and(|end| rest[end..].starts_with(')')),
        _ => false,
    };
    if escape_first {
        out.push('\\');
        out.push(first);
        return first.len_utf8();
    }
    // A list marker: escaping its punctuation makes it text.
    if let Some(end) = list_marker(text) {
        out.push_str(&text[..end]);
        out.push('\\');
        out.push_str(&text[end..end + 1]);
        return end + 1;
    }
    0
}

/// The length of a list marker's number or letters at the start of
/// `text`, when `.` or `)` and a space follow: `1.`, `12)`, and Pandoc's
/// `a.`, `iv)`, `B)`. A capital letter with a period needs two spaces
/// after it in Pandoc, so initials (`M. K. Hale`) are not markers.
fn list_marker(text: &str) -> Option<usize> {
    let run = |set: &str| text.len() - text.trim_start_matches(|c: char| set.contains(c)).len();
    let digits = run("0123456789");
    let lower = run("ivxlcdm").max(usize::from(text.starts_with(|c: char| c.is_ascii_lowercase())));
    let upper = run("IVXLCDM").max(usize::from(text.starts_with(|c: char| c.is_ascii_uppercase())));
    let (end, capital) = if digits > 0 {
        (digits, false)
    } else if lower > 0 {
        (lower, false)
    } else if upper > 0 {
        (upper, true)
    } else {
        return None;
    };
    let after = &text[end..];
    let spaced = |s: &str| s.is_empty() || s.starts_with([' ', '\t']);
    match after.chars().next() {
        Some(')') if spaced(&after[1..]) => Some(end),
        Some('.') if !capital && spaced(&after[1..]) => Some(end),
        Some('.') if after[1..].starts_with("  ") || after[1..].starts_with('\t') => Some(end),
        _ => None,
    }
}

/// Whether `text` starts with an HTML entity (`&amp;`, `&#38;`).
fn is_entity(text: &str) -> bool {
    let body = &text[1..];
    let name = body.len() - body.trim_start_matches(|c: char| c == '#' || c.is_ascii_alphanumeric()).len();
    name > 0 && body[name..].starts_with(';')
}

/// Whether the current line so far is just a footnote reference.
fn footnote_ref_line(out: &str) -> bool {
    let line = &out[out.rfind('\n').map_or(0, |i| i + 1)..];
    line.strip_prefix("[^").and_then(|l| l.strip_suffix(']')).is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Slug;
    use crate::manuscript::{Chapter, Note, Scene, SceneContent, parse};
    use crate::scene::SceneStatus;

    fn t(text: &str) -> Inline {
        Inline::Text(text.into())
    }

    fn pt(text: &str) -> Block {
        Block::Paragraph(vec![t(text)])
    }

    fn scene(id: &str, blocks: Vec<Block>) -> Scene {
        Scene { id: Slug::new(id).unwrap(), title: id.into(), status: SceneStatus::Draft, blocks, words: 0 }
    }

    fn chapter(id: &str, title: &str, scenes: Vec<Scene>) -> Chapter {
        Chapter { id: Slug::new(id).unwrap(), title: title.into(), scenes }
    }

    fn book(chapters: Vec<Chapter>, notes: Vec<Note>) -> Book {
        Book {
            id: uuid::Uuid::nil(),
            title: "Harbour".into(),
            author: "Margaret Hale".into(),
            byline: "M. K. Hale".into(),
            language: "en-GB".into(),
            scene_break: "* * *".into(),
            chapters,
            notes,
        }
    }

    /// The body after the YAML metadata, which Longhand's parser would
    /// read as a scene break and a heading.
    fn body(markdown: &str) -> &str {
        let rest = markdown.strip_prefix("---\n").unwrap();
        &rest[rest.find("\n---\n").unwrap() + 5..]
    }

    /// One chapter of one scene holding `blocks` and the scene's notes.
    fn one_scene(content: SceneContent) -> Book {
        let mut blocks = content.blocks;
        crate::manuscript::renumber_notes(&mut blocks, 0);
        let notes = content
            .notes
            .into_iter()
            .map(|mut blocks| {
                crate::manuscript::renumber_notes(&mut blocks, 0);
                Note { chapter: 0, blocks }
            })
            .collect();
        book(vec![chapter("one", "One", vec![scene("s", blocks)])], notes)
    }

    /// Parse → book → Markdown → parse gives the same scene back, after
    /// the chapter heading.
    fn assert_round_trip(prose: &str) {
        let content = parse(prose);
        let markdown = write(&one_scene(content.clone()));
        let again = parse(body(&markdown));
        let heading = Block::Heading { level: 2, content: vec![t("One")] };
        assert_eq!(again.blocks.first(), Some(&heading), "{markdown}");
        assert_eq!(again.blocks[1..], content.blocks, "{markdown}");
        assert_eq!(again.notes, content.notes, "{markdown}");
    }

    #[test]
    fn a_whole_book() {
        let first = vec![
            Block::Paragraph(vec![t("The ship came in."), Inline::Note(1)]),
            Block::Quote(vec![
                pt("Ships owing dues."),
                Block::Quote(vec![Block::Paragraph(vec![Inline::Emphasis(vec![t("Signed")]), t(".")])]),
            ]),
        ];
        let second = vec![
            Block::Centered(vec![
                Block::Paragraph(vec![Inline::SmallCaps(vec![t("The End")])]),
                Block::Paragraph(vec![Inline::Strong(vec![t("Really")])]),
            ]),
            Block::SceneBreak,
            Block::Raw("- a\n- b".into()),
        ];
        let third = vec![
            Block::Heading { level: 3, content: vec![t("A letter")] },
            Block::Paragraph(vec![t("Dear Mara,"), Inline::LineBreak, t("Come home."), Inline::Note(2)]),
        ];
        let notes = vec![
            Note {
                chapter: 0,
                blocks: vec![Block::Paragraph(vec![t("On the "), Inline::Emphasis(vec![t("tide")]), t(".")])],
            },
            Note { chapter: 1, blocks: vec![pt("First."), Block::Quote(vec![pt("Second.")])] },
        ];
        let book = book(
            vec![
                chapter("one", "Port Calder", vec![scene("a", first), scene("empty", vec![]), scene("b", second)]),
                chapter("two", "The Admiralty", vec![scene("c", third)]),
            ],
            notes,
        );
        let expected = "\
---
title: \"Harbour\"
author: \"M. K. Hale\"
lang: \"en-GB\"
---

# Port Calder

The ship came in.[^1]

> Ships owing dues.
>
> > *Signed*.

* * *

::: centered
[The End]{.smallcaps}

**Really**
:::

* * *

- a
- b

# The Admiralty

### A letter

Dear Mara,\\
Come home.[^2]

[^1]: On the *tide*.

[^2]: First.

    > Second.
";
        assert_eq!(write(&book), expected);
    }

    #[test]
    fn metadata_is_quoted_and_escaped() {
        let mut book = book(vec![], vec![]);
        book.title = "\"Harbour\": *a* novel\\".into();
        book.byline = String::new();
        let markdown = write(&book);
        assert_eq!(markdown, "---\ntitle: \"\\\"Harbour\\\": \\\\*a\\\\* novel\\\\\\\\\"\nlang: \"en-GB\"\n---\n");
    }

    #[test]
    fn scene_breaks_in_other_forms() {
        let mut book =
            book(vec![chapter("one", "One", vec![scene("a", vec![pt("A.")]), scene("b", vec![pt("B.")])])], vec![]);
        for (scene_break, written) in [("***", "***"), ("- - -", "- - -"), ("#", "\\#"), ("❦", "❦"), ("", "* * *")]
        {
            book.scene_break = scene_break.into();
            let markdown = write(&book);
            assert!(markdown.ends_with(&format!("A.\n\n{written}\n\nB.\n")), "{markdown}");
            let blocks = parse(body(&markdown)).blocks;
            if scene_break != "❦" {
                assert_eq!(blocks[2], Block::SceneBreak, "{scene_break:?}");
            }
        }
    }

    #[test]
    fn text_is_escaped_so_it_reads_back_the_same() {
        let cases = [
            ("# hash", "\\# hash"),
            ("> gt", "\\> gt"),
            ("- dash", "\\- dash"),
            ("+ plus", "\\+ plus"),
            ("* star", "\\* star"),
            ("1. one", "1\\. one"),
            ("12) twelve", "12\\) twelve"),
            ("a. letter", "a\\. letter"),
            ("iv. roman", "iv\\. roman"),
            ("(1) paren", "\\(1) paren"),
            ("Mr. Smith", "Mr. Smith"),
            ("I said so.", "I said so."),
            ("M. K. Hale", "M. K. Hale"),
            ("A.  Two spaces", "A\\.  Two spaces"),
            ("B) paren", "B\\) paren"),
            ("=== equals", "\\=== equals"),
            ("::: centered", "\\::: centered"),
            ("% title", "\\% title"),
            ("*em* _under_ **bold**", "\\*em\\* \\_under\\_ \\*\\*bold\\*\\*"),
            ("[link](url)", "\\[link\\]\\(url)"),
            ("[span]{.smallcaps}", "\\[span\\]\\{.smallcaps}"),
            ("a\\b", "a\\\\b"),
            ("`tick`", "\\`tick\\`"),
            ("<b>html</b>", "\\<b>html\\</b>"),
            ("&amp; and &#38;", "\\&amp; and \\&#38;"),
            ("Tom & Jerry", "Tom & Jerry"),
            ("$5 and $6", "\\$5 and \\$6"),
            ("x^2^ H~2~O ~~x~~", "x\\^2\\^ H\\~2\\~O \\~\\~x\\~\\~"),
            ("| a | b |", "\\| a \\| b \\|"),
            ("@smith says", "\\@smith says"),
            ("[^1] and [^x]", "\\[\\^1\\] and \\[\\^x\\]"),
            ("“Curly” — dash… 'straight' -- \"quotes\"", "“Curly” — dash… 'straight' -- \"quotes\""),
            ("   leading spaces", "leading spaces"),
            ("{braces} #hash", "{braces} #hash"),
        ];
        for (text, written) in cases {
            let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", vec![pt(text)])])], vec![]));
            assert_eq!(body(&markdown), format!("\n# One\n\n{written}\n"), "{text:?}");
            let expected = if text == "[^1] and [^x]" {
                // Footnote syntax with no definition reads back as raw.
                vec![Block::Paragraph(vec![Inline::Raw("[^1]".into()), t(" and "), Inline::Raw("[^x]".into())])]
            } else {
                vec![pt(text.trim_start())]
            };
            assert_eq!(parse(body(&markdown)).blocks[1..], expected, "{text:?}");
        }
    }

    #[test]
    fn line_starts_after_a_line_break_are_escaped_too() {
        let para = Block::Paragraph(vec![
            t("Dear Mara,"),
            Inline::LineBreak,
            t("# 1. not a heading"),
            Inline::LineBreak,
            t("1. nor a list"),
        ]);
        let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", vec![para.clone()])])], vec![]));
        assert!(markdown.contains("Dear Mara,\\\n\\# 1. not a heading\\\n1\\. nor a list"), "{markdown}");
        assert_eq!(parse(body(&markdown)).blocks[1..], [para]);
    }

    #[test]
    fn tricky_neighbours() {
        let cases = [
            // A note at the start of a line followed by `:` would be a definition.
            (vec![Inline::Note(1), t(": and so on")], "[^1]\\: and so on"),
            // After a note's `]`, `(` would make a link.
            (vec![t("See"), Inline::Note(1), t("(below)")], "See[^1]\\(below)"),
            // Spaces inside emphasis go outside it.
            (vec![t("a"), Inline::Emphasis(vec![t(" b ")]), t("c")], "a *b* c"),
            (vec![Inline::Strong(vec![])], ""),
            // Inside a span, `#` doesn't start a line.
            (vec![Inline::SmallCaps(vec![t("# [x]")])], "[# \\[x\\]]{.smallcaps}"),
            // A raw footnote reference is escaped so it can't take another note.
            (vec![t("Lost"), Inline::Raw("[^2]".into())], "Lost\\[^2\\]"),
            (vec![Inline::Raw("[a](b)".into()), t("{.x}")], "[a](b)\\{.x}"),
            (vec![t("soft\nbreak")], "soft break"),
        ];
        for (content, written) in cases {
            let notes = vec![Note { chapter: 0, blocks: vec![pt("N.")] }];
            let markdown =
                write(&book(vec![chapter("one", "One", vec![scene("a", vec![Block::Paragraph(content)])])], notes));
            let expected = if written.is_empty() { String::new() } else { format!("\n{written}\n") };
            assert_eq!(body(&markdown), format!("\n# One\n{expected}\n[^1]: N.\n"), "{written:?}");
        }
    }

    #[test]
    fn headings_escape_a_closing_hash() {
        let headings = vec![
            Block::Heading { level: 2, content: vec![t("Room #")] },
            Block::Heading { level: 7, content: vec![t("Deep"), Inline::LineBreak, t("##")] },
            Block::Heading { level: 3, content: vec![] },
        ];
        let markdown = write(&book(vec![chapter("one", "Chapter #1 #", vec![scene("a", headings)])], vec![]));
        assert_eq!(body(&markdown), "\n# Chapter #1 \\#\n\n## Room \\#\n\n###### Deep \\##\n\n###\n");
        let blocks = parse(body(&markdown)).blocks;
        assert_eq!(blocks[0], Block::Heading { level: 2, content: vec![t("Chapter #1 #")] });
        assert_eq!(blocks[1], Block::Heading { level: 2, content: vec![t("Room #")] });
        assert_eq!(blocks[2], Block::Heading { level: 6, content: vec![t("Deep ##")] });
    }

    #[test]
    fn raw_blocks_in_quotes_and_notes() {
        let blocks = vec![Block::Quote(vec![Block::Raw("- one\n- two".into())])];
        let notes = vec![Note { chapter: 0, blocks: vec![Block::Raw("- a\n- b".into()), pt("After.")] }];
        let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", blocks)])], notes));
        assert_eq!(body(&markdown), "\n# One\n\n> - one\n> - two\n\n[^1]: - a\n    - b\n\n    After.\n");
    }

    #[test]
    fn round_trips() {
        assert_round_trip("");
        assert_round_trip("Just one paragraph.");
        assert_round_trip(
            "The ship came in on the *evening* tide, and **nobody** was waiting.[^tide]\n\n\
             > Ships owing dues shall be held.\n>\n> > A *nested* quote,  \n> > over two lines.\n\n\
             ::: centered\n[The End]{.smallcaps}\n\n*Really*, [*the* end]{.smallcaps}.\n:::\n\n\
             ## A heading with [caps]{.smallcaps}\n\n\
             Dear Mara,\\\nCome home.\\\n# Not a heading\n\n\
             Escapes: \\*stars\\*, \\_under\\_, \\[brackets\\], 5 \\< 6, \\# not, a\\\\b, `code` and [a link](http://x).\n\n\
             - a list\n- kept\n\n\
             #\n\n\
             | a | b |\n|---|---|\n| 1 | 2 |\n\n\
             > ::: centered\n> Signed.\n> :::\n\n\
             Missing[^none] and ~~struck~~ and x ^2^.\n\n\
             [^tide]: The *tide* waits[^2], for [nobody]{.smallcaps}.\n\n    > Even quoted.\n[^2]: For no one.\n[^dropped]: Never used.",
        );
    }

    #[test]
    fn the_sample_scenes_round_trip() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../xtask/sample/manuscript/scenes");
        for entry in std::fs::read_dir(dir).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            assert_round_trip(text.splitn(3, "---\n").nth(2).unwrap());
        }
    }

    #[test]
    fn two_scenes_round_trip_with_a_break_between() {
        let a = parse("One.[^1]\n\n[^1]: First.");
        let b = parse("Two.[^1]\n\n***\n\nThree.\n\n[^1]: Second.");
        let mut first = a.blocks.clone();
        let mut second = b.blocks.clone();
        crate::manuscript::renumber_notes(&mut first, 0);
        crate::manuscript::renumber_notes(&mut second, 1);
        let notes = a.notes.iter().chain(&b.notes).map(|n| Note { chapter: 0, blocks: n.clone() }).collect();
        let markdown = write(&book(vec![chapter("one", "One", vec![scene("a", first), scene("b", second)])], notes));
        let again = parse(body(&markdown));
        assert_eq!(
            again.blocks,
            [
                Block::Heading { level: 2, content: vec![t("One")] },
                Block::Paragraph(vec![t("One."), Inline::Note(0)]),
                Block::SceneBreak,
                Block::Paragraph(vec![t("Two."), Inline::Note(1)]),
                Block::SceneBreak,
                pt("Three."),
            ]
        );
        assert_eq!(again.notes, [vec![pt("First.")], vec![pt("Second.")]]);
    }

    #[test]
    fn odd_input_never_panics() {
        let tokens = [
            "a",
            " ",
            "\n",
            "\n\n",
            "*",
            "**",
            "_",
            "[",
            "]",
            "{.smallcaps}",
            "{.x}",
            "[^1]",
            "\n[^1]: ",
            "#",
            "> ",
            "- ",
            "1. ",
            ":::",
            "::: centered\n",
            "\n:::\n",
            "`",
            "\\",
            "  \n",
            "<b>",
            "&amp;",
            "(",
            ")",
            "~",
            "^",
            "“",
            "—",
            "\n***\n",
            "    ",
            "|",
            "\t",
            "> > ",
            "[x](y)",
            "\n> ::: centered\n",
            "\n> :::\n",
            "’s",
        ];
        let mut seed: u64 = 12345;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize
        };
        for _ in 0..3000 {
            let prose: String = (0..next() % 16 + 1).map(|_| tokens[next() % tokens.len()]).collect();
            let markdown = write(&one_scene(parse(&prose)));
            parse(body(&markdown));
        }
    }
}
