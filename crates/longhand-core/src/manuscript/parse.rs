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
//!
//! [`Block::Centered`]: super::Block::Centered
//! [`Inline::SmallCaps`]: super::Inline::SmallCaps
//! [`Inline::Raw`]: super::Inline::Raw

use std::collections::HashMap;

use pulldown_cmark::{Options, Parser};

use super::SceneContent;

mod builder;
mod div_group;
mod divs;
mod helpers;
pub(crate) mod images;
mod spans;
#[cfg(test)]
mod tests;

use builder::Builder;
use divs::find_divs;
use spans::find_spans;

/// Share the manuscript parser's bracket and attribute rules with the
/// editor. The caller has blanked literal code and HTML in this copy.
pub(crate) fn small_caps_markers(text: &mut [u8]) -> impl Iterator<Item = std::ops::Range<usize>> {
    find_spans(text).into_iter().filter(|span| span.smallcaps)
        .flat_map(|span| [span.open..span.open + 1, span.close])
}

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
    mapped(source, None)
}

/// Collect the original byte ranges in the very same pass that produces
/// the book. A sample cuts the body before resolving reachable footnotes.
pub(super) fn mapped(source: &str, mut cut: Option<&mut super::sample::Cut>) -> SceneContent {
    let mut text = source.as_bytes().to_vec();
    let divs = find_divs(source, &mut text);
    crate::cells::reading_copy(source, &mut text);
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
    if let Some(visible) = cut.as_mut().and_then(|c| c.visible.as_mut()) {
        super::visible::collect(visible, &events, !spans.is_empty());
    }
    let mut builder = Builder {
        source: &blanked,
        events: &events,
        pos: 0,
        shaped: false,
        divs,
        spans,
        labels: Vec::new(),
        label_ids: HashMap::new(),
        definitions: HashMap::new(),
        ranges: cut.as_ref().map(|_| Vec::new()),
        note_ranges: HashMap::new(),
    };
    let mut containers = Vec::new();
    let mut blocks = Vec::new();
    while builder.pos < builder.events.len() {
        blocks.extend(builder.blocks(&mut containers, 0..source.len(), 0));
        // A stray end tag at the top level: skip it.
        builder.pos += 1;
    }
    if let Some(cut) = cut.as_mut() {
        cut.trim(&mut blocks);
        cut.body = builder.ranges.take().unwrap_or_default();
    }
    builder.number_notes(blocks, cut)
}
