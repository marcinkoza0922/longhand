//! Reading a Markdown manuscript into a [`SourceDoc`] for the split: blocks
//! kept as written, with centered fences, page breaks and footnote
//! definitions recognized.

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};

use super::{SourceBlock, SourceDoc, SourceKind};

/// Read a Markdown manuscript (with or without frontmatter).
///
/// Each block keeps its Markdown as written, since it's already the
/// dialect: a heading's text without its `#`s, a quote's without its `>`s.
/// Thematic breaks and a lone `#` (an empty heading to CommonMark) stay
/// paragraphs, so the scene-break rule can see them. `::: centered` blocks
/// become [`SourceKind::Centered`], and a `\newpage` or form-feed line a
/// page break.
pub fn read_markdown(text: &str) -> SourceDoc {
    let body = without_frontmatter(text);
    let mut doc = SourceDoc::default();
    let lines: Vec<(usize, &str)> = body
        .split_inclusive('\n')
        .scan(0, |pos, line| {
            let start = *pos;
            *pos += line.len();
            Some((start, line))
        })
        .collect();
    let mut chunk_start = 0;
    let mut i = 0;
    while let Some(&(start, line)) = lines.get(i) {
        // Not `trim`, which would take a form feed for a space.
        let trimmed = line.trim_matches([' ', '\t', '\n', '\r']);
        if matches!(trimmed, "\\newpage" | "\\pagebreak" | "\u{c}") {
            read_chunk(part(body, chunk_start..start), &mut doc);
            doc.blocks.push(SourceBlock::new(SourceKind::PageBreak, ""));
            chunk_start = start + line.len();
        } else if is_centered_fence(trimmed)
            && let Some((close, &(close_start, close_line))) =
                lines.iter().enumerate().skip(i + 1).find(|(_, (_, l))| is_closing_fence(l.trim()))
        {
            read_chunk(part(body, chunk_start..start), &mut doc);
            let inner = part(body, start + line.len()..close_start);
            for paragraph in paragraphs(inner) {
                doc.blocks.push(SourceBlock::new(SourceKind::Centered, paragraph));
            }
            chunk_start = close_start + close_line.len();
            i = close;
        }
        i += 1;
    }
    read_chunk(part(body, chunk_start..body.len()), &mut doc);
    doc
}

/// `text` after its frontmatter. An opening `---` may also be a scene break,
/// and the next one would then end the first scene, not a header: it is
/// frontmatter only if the line after it isn't blank (as Pandoc has it) and
/// the block is a YAML mapping.
fn without_frontmatter(text: &str) -> &str {
    let split = crate::frontmatter::split(text);
    let is_header = split.yaml.is_some_and(|yaml| {
        yaml.is_empty()
            || yaml.lines().next().is_some_and(|line| !line.trim().is_empty())
                && serde_saphyr::from_str::<serde_json::Map<String, serde_json::Value>>(yaml).is_ok()
    });
    if is_header { split.body } else { text.strip_prefix('\u{feff}').unwrap_or(text) }
}

/// `text[range]`, or nothing if `range` doesn't fall on character
/// boundaries (it always does: the offsets come from the text's own lines,
/// and from pulldown-cmark).
fn part(text: &str, range: Range<usize>) -> &str {
    text.get(range).unwrap_or_default()
}

/// A heading level as a number, 1 to 6.
fn level_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// `::: centered`, `:::centered` or `::: {.centered}`.
fn is_centered_fence(line: &str) -> bool {
    let Some(rest) = line.strip_prefix(":::") else { return false };
    let rest = rest.trim_start_matches(':').trim();
    let rest = rest.strip_prefix('{').and_then(|r| r.strip_suffix('}')).unwrap_or(rest);
    rest.split_whitespace().any(|class| class.trim_start_matches('.') == "centered")
}

fn is_closing_fence(line: &str) -> bool {
    line.len() >= 3 && line.chars().all(|c| c == ':')
}

/// Text split at blank lines, each paragraph trimmed.
fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                out.push(current.join("\n").trim().to_owned());
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        out.push(current.join("\n").trim().to_owned());
    }
    out
}

/// Read a stretch of ordinary Markdown into blocks.
fn read_chunk(src: &str, doc: &mut SourceDoc) {
    if src.trim().is_empty() {
        return;
    }
    struct Open<'a> {
        tag: Tag<'a>,
        range: Range<usize>,
        /// The span of a heading's inline content.
        inner: Option<Range<usize>>,
    }
    let mut depth = 0usize;
    let mut open: Option<Open> = None;
    for (event, range) in Parser::new_ext(src, Options::ENABLE_FOOTNOTES).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    open = Some(Open { tag, range, inner: None });
                } else if let Some(o) = open.as_mut() {
                    o.inner = Some(widen(o.inner.take(), range));
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some(o) = open.take()
                {
                    finish_block(src, o.tag, o.range, o.inner, doc);
                }
            }
            Event::Rule if depth == 0 => {
                doc.blocks.push(SourceBlock::new(SourceKind::Paragraph, part(src, range).trim()));
            }
            Event::Text(_)
            | Event::Code(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::FootnoteReference(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::Rule
            | Event::TaskListMarker(_) => {
                if depth > 0
                    && let Some(o) = open.as_mut()
                {
                    o.inner = Some(widen(o.inner.take(), range));
                }
            }
        }
    }
}

fn widen(span: Option<Range<usize>>, range: Range<usize>) -> Range<usize> {
    match span {
        Some(s) => s.start.min(range.start)..s.end.max(range.end),
        None => range,
    }
}

fn finish_block(src: &str, tag: Tag, range: Range<usize>, inner: Option<Range<usize>>, doc: &mut SourceDoc) {
    let raw = part(src, range);
    match tag {
        Tag::Heading { level, .. } => match inner {
            Some(inner) => {
                let text = part(src, inner).trim();
                doc.blocks.push(SourceBlock::new(SourceKind::Heading(level_number(level)), text));
            }
            // A lone `#` is an empty heading to CommonMark, but a scene break to writers.
            None if !raw.trim().is_empty() && raw.trim().chars().all(|c| c == '#') => {
                doc.blocks.push(SourceBlock::new(SourceKind::Paragraph, raw.trim()));
            }
            None => {}
        },
        Tag::BlockQuote(_) => {
            let stripped: Vec<&str> = raw.lines().map(strip_quote_marker).collect();
            for paragraph in paragraphs(&stripped.join("\n")) {
                doc.blocks.push(SourceBlock::new(SourceKind::Quote, paragraph));
            }
        }
        Tag::FootnoteDefinition(label) => {
            let text = raw.split_once("]:").map_or(raw, |(_, text)| text);
            let lines: Vec<&str> = text.lines().map(strip_indent).collect();
            doc.footnotes.insert(label.to_string(), lines.join("\n").trim().to_owned());
        }
        Tag::Paragraph
        | Tag::CodeBlock(_)
        | Tag::HtmlBlock
        | Tag::List(_)
        | Tag::Item
        | Tag::DefinitionList
        | Tag::DefinitionListTitle
        | Tag::DefinitionListDefinition
        | Tag::Table(_)
        | Tag::TableHead
        | Tag::TableRow
        | Tag::TableCell
        | Tag::Emphasis
        | Tag::Strong
        | Tag::Strikethrough
        | Tag::Superscript
        | Tag::Subscript
        | Tag::Link { .. }
        | Tag::Image { .. }
        | Tag::MetadataBlock(_) => {
            let text = raw.trim_matches('\n').trim_end();
            if !text.trim().is_empty() {
                doc.blocks.push(SourceBlock::new(SourceKind::Paragraph, text));
            }
        }
    }
}

/// A line of a block quote without its `>` (and the space after it).
fn strip_quote_marker(line: &str) -> &str {
    let trimmed = line.trim_start();
    if line.len() - trimmed.len() > 3 {
        return line;
    }
    match trimmed.strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}

/// A continuation line of a footnote without its indentation.
fn strip_indent(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix('\t') {
        return rest;
    }
    let spaces = line.len() - line.trim_start_matches(' ').len();
    // Spaces are one byte each.
    line.get(spaces.min(4)..).unwrap_or(line)
}
