//! The parser's first pass: fenced divs (`::: class` … `:::`), found
//! outside code and HTML blocks, at the top level or inside block quotes,
//! and blanked so pulldown-cmark reads them as blank lines.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag};

use super::helpers::quote_marker;
use super::options;

/// A matched pair of div fences.
#[derive(Debug)]
pub(super) struct Div {
    /// Where the opening fence starts, after any quote markers.
    pub(super) open: usize,
    /// Where the closing fence starts, after any quote markers.
    pub(super) close: usize,
    /// How many block quotes the fences are inside.
    pub(super) depth: usize,
    pub(super) centered: bool,
}

/// Find the fenced divs, and blank their fence lines in `text`.
pub(super) fn find_divs(source: &str, text: &mut [u8]) -> Vec<Div> {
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
pub(super) fn attributes(inner: &str) -> Option<Vec<&str>> {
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
