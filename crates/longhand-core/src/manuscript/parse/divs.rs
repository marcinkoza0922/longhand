//! The parser's first pass: fenced divs (`::: class` … `:::`), found
//! outside code and HTML blocks, at the top level or inside block quotes,
//! and blanked so pulldown-cmark reads them as blank lines.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag};

use super::helpers::quote_marker;
use super::images::{ImageAttrs, parse_leading_attrs};
use super::options;

/// The recognized fenced div kinds.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum DivKind {
    Centered,
    Spread(ImageAttrs),
    Left,
    Right,
    Other,
}

/// A matched pair of div fences.
#[derive(Debug, Clone)]
pub(super) struct Div {
    /// Where the opening fence starts, after any quote markers.
    pub(super) open: usize,
    /// Where the closing fence starts, after any quote markers.
    pub(super) close: usize,
    /// End byte offset of the closing fence line (without line break).
    pub(super) close_end: usize,
    /// How many block quotes the fences are inside.
    pub(super) depth: usize,
    pub(super) kind: DivKind,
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
        if matches!(event, Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock)) {
            verbatim.push(range);
        } else if matches!(event, Event::Start(Tag::List(_))) {
            lists.push(range);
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
        kind: DivKind,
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
        // The range is the line's, without its line break: on character boundaries.
        let content = source.get(range.clone()).unwrap_or_default();
        let (depth, prefix) = quote_prefix(content);
        let rest = content.get(prefix..).unwrap_or_default();
        let body = rest.trim_start_matches(' ');
        let indent = rest.len() - body.len();
        if indent > 3 || (indent > 0 && overlaps(&lists, &range)) {
            continue;
        }
        let after = body.trim_start_matches(':');
        if body.len() - after.len() < 3 {
            continue;
        }
        let after = after.trim();
        let blank_from = range.start + prefix;
        if after.is_empty() {
            if let Some(open) = stack.pop_if(|open| open.depth == depth) {
                blank(text, open.blank_from..open.line.end);
                blank(text, blank_from..range.end);
                divs.push(Div {
                    open: open.blank_from,
                    close: blank_from,
                    close_end: range.end,
                    depth,
                    kind: open.kind,
                });
            }
        } else if let Some(kind) = parse_div_kind(after) {
            stack.push(Open { line: range, blank_from, depth, kind });
        }
    }
    divs.sort_by_key(|d| d.open);
    divs
}

/// Blank `range` of `text` with spaces.
fn blank(text: &mut [u8], range: Range<usize>) {
    if let Some(bytes) = text.get_mut(range) {
        bytes.fill(b' ');
    }
}

/// The block quote markers at the start of a line: how many, and how many
/// bytes they take (each `>` with up to three spaces before it and one
/// after).
fn quote_prefix(line: &str) -> (usize, usize) {
    let mut depth = 0;
    let mut at = 0;
    loop {
        match line.get(at..).map_or(0, quote_marker) {
            0 => return (depth, at),
            len => {
                at += len;
                depth += 1;
            }
        }
    }
}

/// Parse an opening fence's class and optional `{…}` attribute block.
fn parse_div_kind(after: &str) -> Option<DivKind> {
    let after = after.trim_end_matches(':').trim_end();
    if let Some(inner) = after.strip_prefix('{').and_then(|a| a.strip_suffix('}')) {
        let tokens = attributes(inner)?;
        let classes: Vec<&str> = tokens.into_iter().filter_map(|t| t.strip_prefix('.')).collect();
        return if classes.contains(&"centered") {
            Some(DivKind::Centered)
        } else if classes.contains(&"left") {
            Some(DivKind::Left)
        } else if classes.contains(&"right") {
            Some(DivKind::Right)
        } else {
            Some(DivKind::Other)
        };
    }
    if let Some(rest) = after.strip_prefix("spread") {
        let rest = rest.trim_start();
        if rest.is_empty() {
            return Some(DivKind::Spread(ImageAttrs::default()));
        }
        if let Some((attrs, consumed)) = parse_leading_attrs(rest)
            && consumed == rest.len()
        {
            return Some(DivKind::Spread(attrs));
        }
        return Some(DivKind::Other);
    }
    if !after.is_empty() && !after.contains(char::is_whitespace) && !after.contains(['{', '}']) {
        Some(match after {
            "centered" => DivKind::Centered,
            "left" => DivKind::Left,
            "right" => DivKind::Right,
            _ => DivKind::Other,
        })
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
        match t.strip_prefix(['.', '#']) {
            Some(rest) => name(rest),
            None => t.split_once('=').is_some_and(|(k, _)| name(k)),
        }
    };
    (!tokens.is_empty() && tokens.iter().all(valid)).then_some(tokens)
}
