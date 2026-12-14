//! The scene parser behind [`super::parse`]: Longhand's Markdown dialect
//! (`docs/design/file-formats/scenes.md#markdown-dialect`) read with
//! pulldown-cmark, plus two small passes for the Pandoc syntax pulldown-cmark
//! doesn't know.
//!
//! 1. **Fenced divs.** A first parse finds code and HTML blocks; outside
//!    them, matching `::: class` … `:::` lines (at the top level or inside
//!    block quotes) are replaced by spaces, so they read as blank lines,
//!    and remembered by offset. The blocks between them are grouped
//!    afterwards: `centered` becomes [`Block::Centered`], other classes
//!    keep their blocks as if the fences weren't there.
//! 2. **Bracketed spans.** `[text]{.smallcaps}` is found in the source and
//!    its brackets replaced by control characters of the same byte length,
//!    which pulldown-cmark reads as plain text. The inlines between them
//!    are gathered into [`Inline::SmallCaps`]; spans of other classes
//!    become [`Inline::Raw`]. Markers that end up unmatched (a span
//!    crossing an emphasis boundary) are turned back into their text.
//!
//! Both passes keep every byte offset, so raw syntax is always cut from the
//! writer's own source (with only the fence lines blanked).
//!
//! The parser never fails: whatever it doesn't understand is kept as raw
//! text, and a footnote reference with no definition stays `[^x]`.

use std::collections::HashMap;
use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};

use super::{Block, Inline, SceneContent};

/// Opens a bracketed span in the parsed copy (it replaces the `[`).
const SPAN_OPEN: u8 = 0x0e;
/// Starts a span's closing `]{…}`, followed by its index in digits.
const SPAN_CLOSE: u8 = 0x0f;
/// Digits 0–9 of a span's index.
const SPAN_DIGIT: u8 = 0x10;
/// Fills the rest of the closing `]{…}`.
const SPAN_FILL: u8 = 0x1a;

fn options() -> Options {
    // Smart punctuation stays off: the prose is already typographic
    // Unicode. The other extensions only make more syntax recognizable, so
    // it can be kept verbatim as raw instead of being read as text.
    // Definition lists stay off: a line starting with `:` is too easily
    // prose, and pulldown-cmark lets them reach across blank lines.
    Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SUPERSCRIPT
        | Options::ENABLE_SUBSCRIPT
}

pub(super) fn parse(source: &str) -> SceneContent {
    let mut text = source.as_bytes().to_vec();
    let divs = find_divs(source, &mut text);
    // Raw syntax is cut from here, so a fence never ends up inside it.
    let blanked = String::from_utf8(text.clone()).expect("only ASCII bytes were replaced");
    let spans = if source.bytes().any(|b| (SPAN_OPEN..=SPAN_FILL).contains(&b)) {
        // The writer's own control characters would be taken for ours.
        Vec::new()
    } else {
        find_spans(&mut text)
    };
    let text = String::from_utf8(text).expect("only ASCII bytes were replaced");
    let events: Vec<_> = Parser::new_ext(&text, options()).into_offset_iter().collect();
    let mut builder = Builder {
        source: &blanked,
        events: &events,
        pos: 0,
        divs,
        spans,
        labels: Vec::new(),
        label_ids: HashMap::new(),
        definitions: HashMap::new(),
    };
    let mut containers = Vec::new();
    let mut blocks = Vec::new();
    while builder.pos < builder.events.len() {
        blocks.extend(builder.blocks(&mut containers, 0..source.len(), 0));
        // A stray end tag at the top level: skip it.
        builder.pos += 1;
    }
    builder.number_notes(blocks)
}

// ---- Fenced divs ----------------------------------------------------------

/// A matched pair of div fences.
#[derive(Debug)]
struct Div {
    /// Where the opening fence starts, after any quote markers.
    open: usize,
    /// Where the closing fence starts, after any quote markers.
    close: usize,
    /// How many block quotes the fences are inside.
    depth: usize,
    centered: bool,
}

/// Find the fenced divs, and blank their fence lines in `text`.
fn find_divs(source: &str, text: &mut [u8]) -> Vec<Div> {
    if !source.contains(":::") {
        return Vec::new();
    }
    // Fences inside code and HTML blocks are content; inside a list, only
    // a fence at the margin counts (it ends the list).
    let mut verbatim = Vec::new();
    let mut lists = Vec::new();
    for (event, range) in Parser::new_ext(source, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock) => verbatim.push(range),
            Event::Start(Tag::List(_)) => lists.push(range),
            _ => {}
        }
    }
    let overlaps = |ranges: &[Range<usize>], line: &Range<usize>| {
        ranges.iter().any(|r| r.start < line.end.max(line.start + 1) && line.start < r.end)
    };

    struct Open {
        /// The fence's line, without its line break.
        line: Range<usize>,
        /// Where the fence starts, after any quote markers.
        blank_from: usize,
        depth: usize,
        centered: bool,
    }
    let mut stack: Vec<Open> = Vec::new();
    let mut divs = Vec::new();
    let mut start = 0;
    for line in source.split_inclusive('\n') {
        let range = start..start + line.trim_end_matches(['\n', '\r']).len();
        start += line.len();
        if overlaps(&verbatim, &range) {
            continue;
        }
        let content = &source[range.clone()];
        let (depth, prefix) = quote_prefix(content);
        let rest = &content[prefix..];
        let indent = rest.len() - rest.trim_start_matches(' ').len();
        if indent > 3 || (indent > 0 && overlaps(&lists, &range)) {
            continue;
        }
        let body = &rest[indent..];
        let colons = body.len() - body.trim_start_matches(':').len();
        if colons < 3 {
            continue;
        }
        let after = body[colons..].trim();
        let blank_from = range.start + prefix;
        if after.is_empty() {
            if let Some(open) = stack.pop_if(|open| open.depth == depth) {
                text[open.blank_from..open.line.end].fill(b' ');
                text[blank_from..range.end].fill(b' ');
                divs.push(Div { open: open.blank_from, close: blank_from, depth, centered: open.centered });
            }
        } else if let Some(classes) = div_classes(after) {
            let centered = classes.contains(&"centered");
            stack.push(Open { line: range, blank_from, depth, centered });
        }
    }
    divs.sort_by_key(|d| d.open);
    divs
}

/// The block quote markers at the start of a line: how many, and how many
/// bytes they take (each `>` with up to three spaces before it and one
/// after).
fn quote_prefix(line: &str) -> (usize, usize) {
    let mut depth = 0;
    let mut at = 0;
    loop {
        match quote_marker(&line[at..]) {
            0 => return (depth, at),
            len => {
                at += len;
                depth += 1;
            }
        }
    }
}

/// The classes of an opening fence's attributes: `centered`, or
/// `{.centered #id key=value}`, optionally followed by more colons.
fn div_classes(after: &str) -> Option<Vec<&str>> {
    let after = after.trim_end_matches(':').trim_end();
    if let Some(inner) = after.strip_prefix('{').and_then(|a| a.strip_suffix('}')) {
        let tokens = attributes(inner)?;
        Some(tokens.into_iter().filter_map(|t| t.strip_prefix('.')).collect())
    } else if !after.is_empty() && !after.contains(char::is_whitespace) && !after.contains(['{', '}']) {
        Some(vec![after])
    } else {
        None
    }
}

/// The tokens of Pandoc attributes (`.class`, `#id`, `key=value`), or
/// `None` if it doesn't look like attributes.
fn attributes(inner: &str) -> Option<Vec<&str>> {
    let tokens: Vec<&str> = inner.split_whitespace().collect();
    let valid = |t: &&str| {
        let name = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "-_:.".contains(c));
        match t.as_bytes()[0] {
            b'.' | b'#' => name(&t[1..]),
            _ => t.split_once('=').is_some_and(|(k, _)| name(k)),
        }
    };
    (!tokens.is_empty() && tokens.iter().all(valid)).then_some(tokens)
}

// ---- Bracketed spans --------------------------------------------------------

/// A bracketed span `[…]{…}`.
#[derive(Debug)]
struct Span {
    /// The `[`.
    open: usize,
    /// From the `]` to the `}`.
    close: Range<usize>,
    smallcaps: bool,
}

/// Find the bracketed spans, and replace their brackets in `text` with
/// markers of the same length.
fn find_spans(text: &mut [u8]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut i = 0;
    while i + 1 < text.len() {
        if text[i] != b']' || text[i + 1] != b'{' || escaped(text, i) {
            i += 1;
            continue;
        }
        let Some(len) = text[i + 2..].iter().position(|&b| matches!(b, b'}' | b'{' | b'\n')) else { break };
        let end = i + 2 + len;
        if text[end] != b'}' {
            i += 1;
            continue;
        }
        let tokens = std::str::from_utf8(&text[i + 2..end]).ok().and_then(attributes);
        let open = tokens.as_ref().and_then(|_| span_opener(text, i));
        if let (Some(tokens), Some(open)) = (tokens, open)
            && text[open + 1] != b'^'
        {
            let index = spans.len().to_string();
            // `]{.x}` has room for four digits; a longer `{…}` for more.
            if index.len() < end + 1 - i {
                let smallcaps = tokens.contains(&".smallcaps");
                text[open] = SPAN_OPEN;
                text[i] = SPAN_CLOSE;
                for (k, b) in text[i + 1..=end].iter_mut().enumerate() {
                    *b = index.as_bytes().get(k).map_or(SPAN_FILL, |d| SPAN_DIGIT + (d - b'0'));
                }
                spans.push(Span { open, close: i..end + 1, smallcaps });
            }
        }
        i = end + 1;
    }
    spans
}

/// The `[` matching the `]` at `close`, within the same paragraph.
fn span_opener(text: &[u8], close: usize) -> Option<usize> {
    let mut depth = 0;
    // Whether the line being walked back through has anything but spaces.
    let mut line_has_text = true;
    for k in (0..close).rev() {
        match text[k] {
            b'\n' if !line_has_text => return None,
            b'\n' => line_has_text = false,
            b' ' | b'\t' | b'\r' => {}
            b => {
                line_has_text = true;
                if escaped(text, k) {
                    continue;
                }
                match b {
                    b']' => depth += 1,
                    b'[' if depth == 0 => return Some(k),
                    b'[' => depth -= 1,
                    _ => {}
                }
            }
        }
    }
    None
}

/// Whether the byte at `at` is escaped by an odd run of backslashes.
fn escaped(text: &[u8], at: usize) -> bool {
    text[..at].iter().rev().take_while(|&&b| b == b'\\').count() % 2 == 1
}

/// A piece of text with span markers taken out.
enum Piece<'t> {
    Text(&'t str),
    Open,
    Close(usize),
}

/// Split text at span markers.
fn pieces(text: &str) -> Vec<Piece<'_>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            SPAN_OPEN => {
                out.push(Piece::Text(&text[start..i]));
                out.push(Piece::Open);
                i += 1;
            }
            SPAN_CLOSE => {
                out.push(Piece::Text(&text[start..i]));
                i += 1;
                let mut index = 0;
                while i < bytes.len() && (SPAN_DIGIT..SPAN_DIGIT + 10).contains(&bytes[i]) {
                    index = index * 10 + usize::from(bytes[i] - SPAN_DIGIT);
                    i += 1;
                }
                while i < bytes.len() && bytes[i] == SPAN_FILL {
                    i += 1;
                }
                out.push(Piece::Close(index));
            }
            _ => {
                i += 1;
                continue;
            }
        }
        start = i;
    }
    out.push(Piece::Text(&text[start..]));
    out
}

// ---- Events to blocks -------------------------------------------------------

/// A container whose line prefixes raw text must lose.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Container {
    Quote,
    Note,
}

struct Builder<'s, 'e> {
    /// The writer's prose with the div fences blanked, which raw syntax is
    /// cut from.
    source: &'s str,
    events: &'e [(Event<'e>, Range<usize>)],
    pos: usize,
    divs: Vec<Div>,
    spans: Vec<Span>,
    /// Footnote labels as first written, by id.
    labels: Vec<String>,
    /// Footnote label (lowercased) to id. Until [`Self::number_notes`],
    /// [`Inline::Note`] holds these ids.
    label_ids: HashMap<String, usize>,
    definitions: HashMap<usize, Vec<Block>>,
}

impl<'e> Builder<'_, 'e> {
    fn peek(&self) -> Option<&'e (Event<'e>, Range<usize>)> {
        self.events.get(self.pos)
    }

    /// Skip past the end of the element whose start was just read.
    fn skip_element(&mut self) {
        let mut depth = 1;
        while let Some((event, _)) = self.peek() {
            self.pos += 1;
            match event {
                Event::Start(_) => depth += 1,
                Event::End(_) => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    /// Read blocks up to the end of the enclosing element (left unread),
    /// in `range` of the source, `depth` block quotes deep.
    fn blocks(&mut self, containers: &mut Vec<Container>, range: Range<usize>, depth: usize) -> Vec<Block> {
        let mut items: Vec<(usize, Block)> = Vec::new();
        while let Some((event, r)) = self.peek() {
            let r = r.clone();
            if matches!(event, Event::End(_)) {
                break;
            }
            self.pos += 1;
            let block = match event {
                Event::Start(Tag::Paragraph) => {
                    let content = self.inlines(containers);
                    self.pos += 1;
                    if content.is_empty() {
                        continue;
                    }
                    if content == [Inline::Text("#".into())] { Block::SceneBreak } else { Block::Paragraph(content) }
                }
                Event::Start(Tag::Heading { level, .. }) => {
                    let content = self.inlines(containers);
                    self.pos += 1;
                    let level = heading_level(*level);
                    // `#` alone on a line is a scene break, not an empty
                    // chapter heading.
                    if level == 1 && content.is_empty() && self.source[r.clone()].trim_start().starts_with('#') {
                        Block::SceneBreak
                    } else {
                        // A heading is one line (a setext one may have had more).
                        Block::Heading { level: level.max(2), content: trim(breaks_to_spaces(content)) }
                    }
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    containers.push(Container::Quote);
                    let blocks = self.blocks(containers, r.clone(), depth + 1);
                    containers.pop();
                    self.pos += 1;
                    if blocks.is_empty() {
                        continue;
                    }
                    Block::Quote(blocks)
                }
                Event::Start(Tag::FootnoteDefinition(label)) => {
                    containers.push(Container::Note);
                    let blocks = self.blocks(containers, r.clone(), depth);
                    containers.pop();
                    self.pos += 1;
                    let id = self.label_id(label);
                    self.definitions.entry(id).or_insert(blocks);
                    continue;
                }
                Event::Rule => Block::SceneBreak,
                Event::Start(_) => {
                    self.skip_element();
                    Block::Raw(self.raw_block(r.clone(), containers))
                }
                _ => Block::Raw(self.raw_block(r.clone(), containers)),
            };
            items.push((r.start, block));
        }
        self.group_divs(items, range, depth)
    }

    /// Gather the blocks between div fences: into [`Block::Centered`], or
    /// back into the list for other classes.
    fn group_divs(&self, items: Vec<(usize, Block)>, range: Range<usize>, depth: usize) -> Vec<Block> {
        let mut fences: Vec<(usize, Option<bool>)> = Vec::new();
        for div in self.divs.iter().filter(|d| d.depth == depth && range.contains(&d.open)) {
            fences.push((div.open, Some(div.centered)));
            fences.push((div.close, None));
        }
        if fences.is_empty() {
            return items.into_iter().map(|(_, b)| b).collect();
        }
        fences.sort_by_key(|f| f.0);
        let mut frames: Vec<(bool, Vec<Block>)> = vec![(false, Vec::new())];
        let close = |frames: &mut Vec<(bool, Vec<Block>)>| {
            let (centered, blocks) = frames.pop().expect("a frame above the root");
            let parent = &mut frames.last_mut().expect("the root").1;
            if !centered {
                parent.extend(blocks);
            } else if !blocks.is_empty() {
                parent.push(Block::Centered(blocks));
            }
        };
        let mut fences = fences.into_iter().peekable();
        for (offset, block) in items {
            while let Some((_, kind)) = fences.next_if(|f| f.0 <= offset) {
                match kind {
                    Some(centered) => frames.push((centered, Vec::new())),
                    None if frames.len() > 1 => close(&mut frames),
                    None => {}
                }
            }
            frames.last_mut().expect("the root").1.push(block);
        }
        while frames.len() > 1 {
            close(&mut frames);
        }
        frames.pop().expect("the root").1
    }

    /// Read inlines up to the end of the enclosing element (left unread).
    fn inlines(&mut self, containers: &[Container]) -> Vec<Inline> {
        let mut out = Vec::new();
        while let Some((event, r)) = self.peek() {
            let r = r.clone();
            if matches!(event, Event::End(_)) {
                break;
            }
            self.pos += 1;
            let inline = match event {
                Event::Text(text) => Inline::Text(text.to_string()),
                Event::SoftBreak => Inline::Text(" ".into()),
                Event::HardBreak => Inline::LineBreak,
                Event::FootnoteReference(label) => Inline::Note(self.label_id(label)),
                Event::Start(tag @ (Tag::Emphasis | Tag::Strong)) => {
                    let content = self.inlines(containers);
                    self.pos += 1;
                    if matches!(tag, Tag::Emphasis) { Inline::Emphasis(content) } else { Inline::Strong(content) }
                }
                Event::Start(_) => {
                    self.skip_element();
                    Inline::Raw(self.raw_inline(r, containers))
                }
                _ => Inline::Raw(self.raw_inline(r, containers)),
            };
            out.push(inline);
        }
        self.resolve_spans(out, containers)
    }

    /// Turn span markers into [`Inline::SmallCaps`] (or raw spans), merge
    /// neighbouring text, and keep footnote references with no definition
    /// as raw.
    fn resolve_spans(&self, items: Vec<Inline>, containers: &[Container]) -> Vec<Inline> {
        let mut out: Vec<Inline> = Vec::new();
        let mut opens: Vec<usize> = Vec::new();
        for item in items {
            let Inline::Text(text) = &item else {
                out.push(item);
                continue;
            };
            // With no spans, any control characters are the writer's own.
            if self.spans.is_empty() {
                push_text(&mut out, text);
                continue;
            }
            for piece in pieces(text) {
                match piece {
                    // Text after an opening marker must not merge into the
                    // text before it.
                    Piece::Text(t) if opens.last() == Some(&out.len()) => {
                        if !t.is_empty() {
                            out.push(Inline::Text(t.to_owned()));
                        }
                    }
                    Piece::Text(t) => push_text(&mut out, t),
                    Piece::Open => opens.push(out.len()),
                    Piece::Close(i) => {
                        let span = &self.spans[i];
                        match opens.pop() {
                            Some(at) if span.smallcaps => {
                                let content = out.drain(at..).collect();
                                out.push(Inline::SmallCaps(content));
                            }
                            Some(at) => {
                                out.truncate(at);
                                out.push(Inline::Raw(self.raw_inline(span.open..span.close.end, containers)));
                            }
                            None => push_text(&mut out, &self.source[span.close.clone()]),
                        }
                    }
                }
            }
        }
        for at in opens.into_iter().rev() {
            out.insert(at, Inline::Text("[".into()));
        }
        let mut merged: Vec<Inline> = Vec::with_capacity(out.len());
        for inline in out {
            match inline {
                Inline::Text(t) => push_text(&mut merged, &t),
                other => merged.push(other),
            }
        }
        merged.into_iter().flat_map(undefined_notes).collect()
    }

    fn label_id(&mut self, label: &str) -> usize {
        let next = self.labels.len();
        let id = *self.label_ids.entry(label.to_lowercase()).or_insert(next);
        if id == next {
            self.labels.push(label.to_owned());
        }
        id
    }

    /// A block's source, from the start of its line when only container
    /// prefixes and spaces come before it (an indented code block keeps
    /// its indent), without the container prefixes on each line.
    fn raw_block(&self, range: Range<usize>, containers: &[Container]) -> String {
        let line_start = self.source[..range.start].rfind('\n').map_or(0, |i| i + 1);
        let first = &self.source[line_start..];
        let first = &first[..first.find('\n').unwrap_or(first.len())];
        let content = line_start + (first.len() - strip_prefixes(first, containers).len());
        let start = if content <= range.start && self.source[content..range.start].trim().is_empty() {
            content
        } else {
            range.start
        };
        let mut lines: Vec<&str> = self.source[start..range.end].lines().collect();
        for line in lines.iter_mut().skip(1) {
            *line = strip_prefixes(line, containers);
        }
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        lines.join("\n")
    }

    /// An inline's source, without the container prefixes of the lines it
    /// continues on.
    fn raw_inline(&self, range: Range<usize>, containers: &[Container]) -> String {
        let text = &self.source[range];
        if !text.contains('\n') {
            return text.to_owned();
        }
        let mut lines = text.split('\n');
        let mut out = lines.next().unwrap_or_default().to_owned();
        for line in lines {
            out.push('\n');
            out.push_str(strip_prefixes(line, containers));
        }
        out
    }

    /// Number the footnotes in order of first reference (main text first,
    /// then references inside notes), drop the unreferenced ones, and
    /// leave references with no definition as raw.
    fn number_notes(mut self, mut blocks: Vec<Block>) -> SceneContent {
        let mut order: Vec<usize> = Vec::new();
        let mut number: HashMap<usize, usize> = HashMap::new();
        let mut visit = |id: usize, order: &mut Vec<usize>| {
            if self.definitions.contains_key(&id) && !number.contains_key(&id) {
                number.insert(id, order.len());
                order.push(id);
            }
        };
        for_each_note(&blocks, &mut |id| visit(id, &mut order));
        let mut next = 0;
        while next < order.len() {
            let mut found = Vec::new();
            for_each_note(&self.definitions[&order[next]], &mut |id| found.push(id));
            for id in found {
                visit(id, &mut order);
            }
            next += 1;
        }
        let labels = std::mem::take(&mut self.labels);
        let renumber = |blocks: &mut Vec<Block>| {
            map_notes(blocks, &|id| match number.get(&id) {
                Some(&n) => Inline::Note(n),
                None => Inline::Raw(format!("[^{}]", labels[id])),
            })
        };
        renumber(&mut blocks);
        let notes = order
            .iter()
            .map(|id| {
                let mut note = self.definitions.remove(id).expect("numbered notes are defined");
                renumber(&mut note);
                note
            })
            .collect();
        SceneContent { blocks, notes }
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Replace line breaks with spaces.
fn breaks_to_spaces(content: Vec<Inline>) -> Vec<Inline> {
    let mut out = Vec::with_capacity(content.len());
    for inline in content {
        match inline {
            Inline::LineBreak => push_text(&mut out, " "),
            Inline::Text(t) => push_text(&mut out, &t),
            Inline::Emphasis(c) => out.push(Inline::Emphasis(breaks_to_spaces(c))),
            Inline::Strong(c) => out.push(Inline::Strong(breaks_to_spaces(c))),
            Inline::SmallCaps(c) => out.push(Inline::SmallCaps(breaks_to_spaces(c))),
            other => out.push(other),
        }
    }
    out
}

/// Trim spaces at the start and end of a line's content.
fn trim(mut content: Vec<Inline>) -> Vec<Inline> {
    if let Some(Inline::Text(t)) = content.first_mut() {
        *t = t.trim_start().to_owned();
    }
    if let Some(Inline::Text(t)) = content.last_mut() {
        *t = t.trim_end().to_owned();
    }
    content.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    content
}

/// Append text, merging it into the last inline if that is text too.
fn push_text(out: &mut Vec<Inline>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Inline::Text(last)) = out.last_mut() {
        last.push_str(text);
    } else {
        out.push(Inline::Text(text.to_owned()));
    }
}

/// Split `[^label]` out of text as raw: pulldown-cmark reads a footnote
/// reference with no definition as plain text.
fn undefined_notes(inline: Inline) -> Vec<Inline> {
    let Inline::Text(text) = inline else { return vec![inline] };
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("[^") {
        let label_len = rest[at + 2..].find(|c: char| c == ']' || c == '[' || c.is_whitespace());
        match label_len {
            Some(len) if len > 0 && rest[at + 2 + len..].starts_with(']') => {
                push_text(&mut out, &rest[..at]);
                out.push(Inline::Raw(rest[at..at + 3 + len].to_owned()));
                rest = &rest[at + 3 + len..];
            }
            _ => {
                push_text(&mut out, &rest[..at + 2]);
                rest = &rest[at + 2..];
            }
        }
    }
    push_text(&mut out, rest);
    out
}

/// Strip the line prefixes of `containers`, outermost first: a quote's
/// `>` (and one space), a note's label on its first line or its indent of
/// up to four spaces after.
fn strip_prefixes<'l>(mut line: &'l str, containers: &[Container]) -> &'l str {
    for container in containers {
        match container {
            Container::Quote => line = &line[quote_marker(line)..],
            Container::Note => {
                let trimmed = line.trim_start_matches(' ');
                if trimmed.starts_with("[^")
                    && let Some(end) = trimmed.find("]:")
                {
                    line = trimmed[end + 2..].strip_prefix(' ').unwrap_or(&trimmed[end + 2..]);
                } else {
                    let spaces = (line.len() - trimmed.len()).min(4);
                    line = &line[spaces..];
                }
            }
        }
    }
    line
}

/// The length of one block quote marker at the start of a line (with up
/// to three spaces before it and one after), or 0 if there is none.
fn quote_marker(line: &str) -> usize {
    let spaces = line.len() - line.trim_start_matches(' ').len();
    if spaces > 3 || !line[spaces..].starts_with('>') {
        return 0;
    }
    spaces + 1 + usize::from(line[spaces + 1..].starts_with(' '))
}

/// Call `f` with every footnote id referred to in `blocks`, in order.
fn for_each_note(blocks: &[Block], f: &mut impl FnMut(usize)) {
    fn inlines(content: &[Inline], f: &mut impl FnMut(usize)) {
        for inline in content {
            match inline {
                Inline::Note(id) => f(*id),
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::SmallCaps(c) => inlines(c, f),
                Inline::Text(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, f),
            Block::Quote(b) | Block::Centered(b) => for_each_note(b, f),
            Block::SceneBreak | Block::Raw(_) => {}
        }
    }
}

/// Replace every footnote reference in `blocks` with `f(id)`.
fn map_notes(blocks: &mut [Block], f: &impl Fn(usize) -> Inline) {
    fn inlines(content: &mut [Inline], f: &impl Fn(usize) -> Inline) {
        for inline in content.iter_mut() {
            match inline {
                Inline::Note(id) => *inline = f(*id),
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::SmallCaps(c) => inlines(c, f),
                Inline::Text(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, f),
            Block::Quote(b) | Block::Centered(b) => map_notes(b, f),
            Block::SceneBreak | Block::Raw(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
