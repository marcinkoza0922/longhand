//! Markdown export (`docs/design/import-export/export.md`): one
//! Pandoc-compatible file.
//!
//! A YAML metadata block (`title`, `author`, `lang`), then each chapter as
//! a `# ` heading (below the parts' headings, if the book has any) with its scenes separated by the book's scene break, then
//! the footnotes, numbered through the book. Blocks are written back in
//! Longhand's dialect (fenced divs and bracketed spans as Pandoc writes
//! them), and text is escaped so that reading the file back, with
//! Longhand or Pandoc, gives the same text: a paragraph starting with `#`
//! stays a paragraph, a `*` stays a star.

use crate::manuscript::{Block, Book, Inline, Item};

mod images;
mod nesting;
pub(crate) use images::copy_media_beside;
use nesting::simplified;

pub(super) fn write(book: &Book) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("title: {}\n", yaml_string(&book.title)));
    if !book.byline.trim().is_empty() {
        out.push_str(&format!("author: {}\n", yaml_string(&book.byline)));
    }
    out.push_str(&format!("lang: {}\n", yaml_string(&book.language)));
    out.push_str("---\n");

    let default_break = scene_break(&book.scene_break);
    let dialect = Dialect { scene_break: &default_break, above: usize::from(book.chapter_level() - 1) };
    let chapter_level = book.chapter_level();
    let title = |out: &mut String, level: u8, title: &str| {
        out.push_str(&format!("\n{} ", "#".repeat(usize::from(level.min(6)))));
        out.push_str(&heading_text(&inlines(&[Inline::Text(title.to_owned())], &mut LineStart::Yes)));
        out.push('\n');
    };
    for (_, item) in book.contents() {
        let chapter = match item {
            Item::Division(division) => {
                title(&mut out, division.level, &division.title);
                continue;
            }
            Item::Chapter(chapter) => chapter,
        };
        if chapter.heading().is_empty() {
            out.push_str("\n<!-- chapter -->\n");
        } else if let Some(opening) = &chapter.opening {
            let text = heading_text(&inlines(&opening.inlines, &mut LineStart::Yes));
            out.push_str(&format!("\n{} {text}\n", "#".repeat(usize::from(chapter_level))));
        } else {
            title(&mut out, chapter_level, &chapter.title);
        }
        for (i, scene) in chapter.written_scenes().enumerate() {
            if i > 0 {
                out.push('\n');
                match scene.marker.as_deref() {
                    Some("") => out.push_str("&nbsp;"),
                    Some(mark) => out.push_str(&scene_break(mark)),
                    None => out.push_str(&default_break),
                }
                out.push('\n');
            }
            for block in scene.blocks.iter().map(|b| block(b, &dialect)).filter(|b| !b.is_empty()) {
                out.push('\n');
                out.push_str(&block);
                out.push('\n');
            }
        }
    }
    for (i, note) in book.notes.iter().enumerate() {
        out.push('\n');
        let text = blocks(&note.blocks, &dialect);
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
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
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
    marks.len() >= 3
        && marks.first().is_some_and(|&mark| matches!(mark, '*' | '-' | '_') && marks.iter().all(|c| *c == mark))
}

/// How this book's blocks are written.
struct Dialect<'a> {
    scene_break: &'a str,
    /// The heading levels above the chapters': headings in scenes go as
    /// much further down.
    above: usize,
}

/// Blocks separated by blank lines.
fn blocks(blocks: &[Block], dialect: &Dialect) -> String {
    blocks.iter().map(|b| block(b, dialect)).filter(|b| !b.is_empty()).collect::<Vec<_>>().join("\n\n")
}

fn block(block: &Block, dialect: &Dialect) -> String {
    match block {
        Block::Paragraph(content) => without_last_break(inlines(&simplified(content), &mut LineStart::Yes)),
        Block::Heading { level, content } => {
            let level = (usize::from((*level).clamp(2, 6)) + dialect.above).min(6);
            let text = heading_text(&inlines(&simplified(content), &mut LineStart::No));
            if text.is_empty() { "#".repeat(level) } else { format!("{} {text}", "#".repeat(level)) }
        }
        Block::Quote(content) => prefix_lines(&blocks(content, dialect), "> ", ">"),
        Block::VisibleBreak | Block::SceneBreak => dialect.scene_break.to_owned(),
        Block::Centered(content) => {
            let inner = blocks(content, dialect);
            if inner.is_empty() { String::new() } else { format!("::: centered\n{inner}\n:::") }
        }
        Block::Image(fig) => images::figure(fig, |inner| blocks(inner, dialect)),
        Block::Raw(text) => text.trim_end_matches(['\n', '\r']).to_owned(),
    }
}

/// A paragraph without line breaks at its end, where nothing visible
/// follows them: the `\` would be read as a backslash.
fn without_last_break(mut text: String) -> String {
    let blank = |c: char| c.is_ascii_whitespace() || c == '\u{b}';
    while let Some((head, _)) = text.rsplit_once("\\\n").filter(|(_, last)| last.chars().all(blank)) {
        text.truncate(head.len());
    }
    text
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
    let at = text.trim_end_matches('#').len();
    // A `#` that is already escaped doesn't close anything.
    let escaped = |body: &str| body.ends_with('\\') && !body.ends_with("\\\\");
    if at < text.len() && text.get(..at).is_some_and(|body| !escaped(body)) {
        text.insert(at, '\\');
    }
    text
}

/// What Markdown drops at the start of a line. Other spaces (no-break, em)
/// are the writer's own indentation, and text.
const INDENT: [char; 2] = [' ', '\t'];

/// Whether the next text starts a line, where block syntax (`#`, `>`,
/// `1.`…) would be read.
#[derive(Clone, Copy, PartialEq)]
enum LineStart {
    Yes,
    No,
}

fn inlines(content: &[Inline], line_start: &mut LineStart) -> String {
    let mut out = String::new();
    let mut quote_first = false;
    for (i, inline) in content.iter().enumerate() {
        match inline {
            Inline::Text(text) => {
                let mut chars = text.chars();
                if quote_first && let Some(c) = chars.next() {
                    character_reference(&mut out, c);
                }
                quote_first = false;
                text_into(&mut out, chars.as_str(), line_start);
            }
            Inline::Emphasis(c) | Inline::Strong(c) => {
                let strong = matches!(inline, Inline::Strong(_));
                let next = match content.get(i + 1) {
                    Some(Inline::Text(text)) => text.chars().next(),
                    _ => None,
                };
                quote_first = delimited(&mut out, c, strong, next, line_start);
            }
            Inline::Styled(para, p, c) => {
                let p = p.for_print();
                let mut inner = LineStart::No;
                if *para { out.push_str(&p.prefix()); }
                else { out.push_str(&p.wrap(&inlines(c, &mut inner))); }
                *line_start = LineStart::No;
            }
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
            Inline::Image(img) => {
                out.push_str(&images::inline_image(img));
                *line_start = LineStart::No;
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
/// `_` can still open and close. Return whether the following character
/// needs a numeric reference to keep the closing delimiter unambiguous.
fn delimited(out: &mut String, content: &[Inline], strong: bool, next: Option<char>, line_start: &mut LineStart) -> bool {
    let mut inner = LineStart::No;
    let text = inlines(content, &mut inner);
    let after_leading = text.trim_start();
    let leading = text.strip_suffix(after_leading).unwrap_or_default();
    let trimmed = after_leading.trim_end();
    let trailing = after_leading.strip_prefix(trimmed).unwrap_or_default();
    out.push_str(match *line_start {
        LineStart::Yes => leading.trim_start_matches(INDENT),
        LineStart::No => leading,
    });
    if trimmed.is_empty() {
        return false;
    }
    let clash = ends_with_marker(out, '*') || trimmed.starts_with('*') || ends_with_marker(trimmed, '*');
    let underscore = clash
        && !ends_with_marker(out, '_')
        && !out.ends_with('\0')
        && next != Some('\0')
        && !trimmed.starts_with('_')
        && !ends_with_marker(trimmed, '_');
    let delimiter = match (underscore, strong) {
        (false, false) => "*",
        (false, true) => "**",
        (true, false) => "_",
        (true, true) => "__",
    };
    // An underscore inside a word, or a star between a letter and
    // punctuation, can read as text. A reference gives the delimiter a
    // punctuation neighbour (& or ;) without adding a space to the word.
    // CommonMark replaces &#0; with U+FFFD, so keep a literal NUL.
    if (underscore || trimmed.starts_with(punctuation))
        && out.ends_with(in_word) && !out.ends_with('\0')
        && let Some(c) = out.pop()
    {
        character_reference(out, c);
    }
    out.push_str(delimiter);
    out.push_str(trimmed);
    out.push_str(delimiter);
    *line_start = LineStart::No;
    out.push_str(trailing);
    trailing.is_empty() && (underscore || trimmed.ends_with(punctuation))
        && next.is_some_and(|c| c != '\0' && in_word(c))
}

fn character_reference(out: &mut String, c: char) {
    out.push_str(&format!("&#{};", u32::from(c)));
}

fn ends_with_marker(text: &str, marker: char) -> bool {
    text.strip_suffix(marker).is_some_and(|before| {
        before.bytes().rev().take_while(|&c| c == b'\\').count().is_multiple_of(2)
    })
}

fn punctuation(c: char) -> bool {
    c.is_ascii_punctuation() || matches!(c, '“' | '”' | '‘' | '’' | '—' | '–' | '…')
}

/// Whether `_` next to `c` would be inside a word, where it is no delimiter.
/// To CommonMark that is everything but spaces and punctuation: accents
/// written as separate characters and control characters too. Punctuation
/// this doesn't list only means `*` is used.
fn in_word(c: char) -> bool {
    !(c.is_whitespace() || punctuation(c))
}

/// Escape text so it reads back as the same text.
fn text_into(out: &mut String, text: &str, line_start: &mut LineStart) {
    let text = text.replace(['\n', '\r'], " ");
    let mut text = text.as_str();
    if *line_start == LineStart::Yes {
        // Leading spaces would be dropped, or make an indented code block.
        text = text.trim_start_matches(INDENT);
        if text.is_empty() {
            return;
        }
        text = escape_line_start(out, text);
        *line_start = LineStart::No;
    }
    for (i, c) in text.char_indices() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '$' | '^' | '~' | '|' | '@' => out.push('\\'),
            // After `]`, these would make a link or a span of what came before.
            '(' if out.ends_with(']') => out.push('\\'),
            '{' if out.ends_with([']', ')']) => out.push('\\'),
            '&' if text.get(i..).is_some_and(is_entity) => out.push('\\'),
            // `[^1]:` at the start of a line would define a note.
            ':' if footnote_ref_line(out) => out.push('\\'),
            _ => {}
        }
        out.push(c);
    }
}

/// Write the start of a line's text escaped if it would start block
/// syntax (a heading, a quote, a list…); returns the rest of the text, still
/// to write.
fn escape_line_start<'t>(out: &mut String, text: &'t str) -> &'t str {
    let mut chars = text.chars();
    let Some(first) = chars.next() else { return text };
    let rest = chars.as_str();
    let escape_first = match first {
        '#' | '>' | '-' | '+' | '=' | ':' | '%' => true,
        // `(1)`, `(a)`: a list marker.
        '(' => list_marker(rest).and_then(|end| rest.get(end..)).is_some_and(|after| after.starts_with(')')),
        _ => false,
    };
    if escape_first {
        out.push('\\');
        out.push(first);
        return rest;
    }
    // A list marker: escaping its punctuation makes it text.
    if let Some((marker, after)) = list_marker(text).and_then(|end| text.split_at_checked(end)) {
        let mut after = after.chars();
        if let Some(punctuation) = after.next() {
            out.push_str(marker);
            out.push('\\');
            out.push(punctuation);
            return after.as_str();
        }
    }
    text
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
    let mut after = text.get(end..)?.chars();
    let punctuation = after.next();
    let after = after.as_str();
    let spaced = |s: &str| s.is_empty() || s.starts_with([' ', '\t']);
    match punctuation {
        Some(')') if spaced(after) => Some(end),
        Some('.') if !capital && spaced(after) => Some(end),
        Some('.') if after.starts_with("  ") || after.starts_with('\t') => Some(end),
        _ => None,
    }
}

/// Whether `text` starts with an HTML entity (`&amp;`, `&#38;`).
fn is_entity(text: &str) -> bool {
    let Some(body) = text.strip_prefix('&') else { return false };
    let after = body.trim_start_matches(|c: char| c == '#' || c.is_ascii_alphanumeric());
    after.len() < body.len() && after.starts_with(';')
}

/// Whether the current line so far is just a footnote reference.
fn footnote_ref_line(out: &str) -> bool {
    let line = out.rsplit_once('\n').map_or(out, |(_, line)| line);
    line.strip_prefix("[^").and_then(|l| l.strip_suffix(']')).is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests;
