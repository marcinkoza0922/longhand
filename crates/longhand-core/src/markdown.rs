//! Styling spans for the Markdown subset Longhand uses (see
//! `docs/design/file-formats/scenes.md#markdown-dialect`).
//!
//! These are byte ranges into the prose, for the editor to style. The
//! editor hides small caps delimiters and leaves fenced divs visible.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

pub mod images;
pub mod web;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    /// Text inside `*…*` or `_…_`, markers included.
    Emphasis,
    /// Text inside `**…**` or `__…__`, markers included.
    Strong,
    /// Formatting syntax: emphasis delimiters, heading `#`s, quote `>`s.
    Marker,
    /// A heading line inside a scene.
    Heading,
    /// A block quote (epigraphs, letters).
    BlockQuote,
    /// A scene break (`***`, `---`, `* * *`).
    SceneBreak,
    /// A footnote reference such as `[^1]`.
    FootnoteRef,
    /// A footnote definition block.
    FootnoteDef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub kind: SpanKind,
}

/// Styling spans for `text`, ordered by start offset.
pub fn spans(text: &str) -> Vec<Span> {
    collect_spans(text, None)
}

/// A thematic rule that retains its visibility through HTML and prose edits.
pub const VISIBLE_BREAK: &str = "- - -";

pub fn spans_with_web(text: &str, format: web::Format) -> (Vec<Span>, web::Input) {
    let mut input = web::Input::new(format);
    let spans = collect_spans(text, Some(&mut input));
    (spans, input)
}

fn collect_spans(text: &str, mut web: Option<&mut web::Input>) -> Vec<Span> {
    let mut out = Vec::new();
    let mut push = |range: Range<usize>, kind| {
        if range.start < range.end {
            out.push(Span { range, kind });
        }
    };
    let mut brackets = text.contains(".smallcaps").then(|| text.as_bytes().to_vec());
    let mut parser = Parser::new_ext(text, Options::ENABLE_FOOTNOTES).into_offset_iter();
    if let Some(input) = &mut web {
        input.definitions(parser.reference_definitions());
    }
    while let Some((event, range)) = parser.next() {
        if let Some(input) = &mut web {
            input.record(text, &event, &range, parser.reference_definitions());
        }
        match event {
            Event::Start(Tag::Emphasis) => {
                push(range.clone(), SpanKind::Emphasis);
                delimiters(text, &range, 1, &mut push);
            }
            Event::Start(Tag::Strong) => {
                push(range.clone(), SpanKind::Strong);
                delimiters(text, &range, 2, &mut push);
            }
            Event::Start(Tag::Heading { .. }) => {
                let range = trim_newline(text, range);
                push(range.clone(), SpanKind::Heading);
                let line = text.get(range.clone()).unwrap_or_default();
                let title = line.trim_start_matches('#');
                let hashes = line.len() - title.len();
                if hashes > 0 {
                    let marker_end = range.start + hashes + usize::from(title.starts_with(' '));
                    push(range.start..marker_end, SpanKind::Marker);
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                push(range.clone(), SpanKind::BlockQuote);
                quote_markers(text, &range, &mut push);
            }
            Event::Start(Tag::FootnoteDefinition(_)) => push(range, SpanKind::FootnoteDef),
            Event::FootnoteReference(_) => push(range, SpanKind::FootnoteRef),
            Event::HardBreak if text.get(range.clone()).is_some_and(|s| s.starts_with('\\')) => {
                push(range.start..range.start + 1, SpanKind::Marker);
            }
            Event::Rule => push(trim_newline(text, range), SpanKind::SceneBreak),
            Event::Start(Tag::CodeBlock(_))
            | Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_) => {
                if let Some(bytes) = brackets.as_mut().and_then(|copy| copy.get_mut(range)) {
                    for byte in bytes.iter_mut().filter(|b| **b != b'\n') {
                        *byte = b' ';
                    }
                }
            }
            Event::Start(_)
            | Event::End(_)
            | Event::Text(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::TaskListMarker(_) => {}
        }
    }
    if let Some(mut copy) = brackets {
        for range in crate::manuscript::parse::small_caps_markers(&mut copy) {
            push(range, SpanKind::Marker);
        }
    }
    for span in crate::draft::spans(text).into_iter().filter(|s| s.paragraph) {
        let start = span.outer.end;
        if let Some(body) = text.get(start..).filter(|s| s.starts_with("> ")) {
            let end = start + body.find("\n\n").unwrap_or(body.len());
            push(start..end, SpanKind::BlockQuote);
            quote_markers(text, &(start..end), &mut push);
        }
    }
    for range in crate::draft::markers(text) {
        push(range, SpanKind::Marker);
    }
    out.sort_by_key(|s| (s.range.start, std::cmp::Reverse(s.range.end)));
    out
}

/// Syntax that the live-preview and rendered views hide or replace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concealed {
    pub range: Range<usize>,
    pub kind: ConcealKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConcealKind {
    /// Formatting syntax with no visible replacement: `*`, `**`, `## `.
    Marker,
    /// A block quote's `> `, shown as a quote bar.
    Quote,
    /// A scene break, shown as a centered ornament.
    SceneBreak,
    /// A footnote reference, shown as its label (`[^1]` shows `1`).
    FootnoteRef(String),
}

/// Ranges to conceal, sorted and non-overlapping. None of them spans a line
/// break, so each can be replaced by one inline element.
pub fn concealed(text: &str) -> Vec<Concealed> {
    concealed_from_spans(text, &spans(text))
}

/// Like [`concealed`], reusing styling spans already parsed from `text`.
pub fn concealed_from_spans(text: &str, spans: &[Span]) -> Vec<Concealed> {
    let mut out: Vec<Concealed> = spans
        .iter()
        .filter_map(|span| {
            let kind = match span.kind {
                SpanKind::Marker if text.get(span.range.clone()).is_some_and(|s| s.starts_with('>')) => {
                    ConcealKind::Quote
                }
                SpanKind::Marker => ConcealKind::Marker,
                SpanKind::SceneBreak => ConcealKind::SceneBreak,
                SpanKind::FootnoteRef => {
                    let raw = text.get(span.range.clone()).unwrap_or_default();
                    let label = raw.trim_start_matches("[^").trim_end_matches(']');
                    ConcealKind::FootnoteRef(label.to_owned())
                }
                SpanKind::Emphasis
                | SpanKind::Strong
                | SpanKind::Heading
                | SpanKind::BlockQuote
                | SpanKind::FootnoteDef => return None,
            };
            Some(Concealed { range: span.range.clone(), kind })
        })
        .filter(|c| text.get(c.range.clone()).is_some_and(|s| !s.contains('\n')))
        .collect();
    // Office imports escape punctuation such as the asterisks in a
    // formula. Keep it literal on the page, with escapes in the buffer.
    if text.as_bytes().contains(&b'\\') {
        let mut chars = text.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            if c == '\\' && chars.next_if(|(_, next)| next.is_ascii_punctuation()).is_some() {
                out.push(Concealed { range: at..at + 1, kind: ConcealKind::Marker });
            }
        }
    }
    out.sort_by_key(|c| c.range.start);
    let mut end = 0;
    out.retain(|c| {
        let keep = c.range.start >= end;
        if keep {
            end = c.range.end;
        }
        keep
    });
    out
}

/// Push markers for the `n`-byte delimiters at both ends of `range`.
fn delimiters(text: &str, range: &Range<usize>, n: usize, push: &mut impl FnMut(Range<usize>, SpanKind)) {
    let Some(s) = text.get(range.clone()) else { return };
    let is_delim = |b: u8| b == b'*' || b == b'_';
    if s.len() >= 2 * n && s.bytes().take(n).all(is_delim) && s.bytes().rev().take(n).all(is_delim) {
        push(range.start..range.start + n, SpanKind::Marker);
        push(range.end - n..range.end, SpanKind::Marker);
    }
}

/// Push markers for the leading `>` (and one following space) of each line.
fn quote_markers(text: &str, range: &Range<usize>, push: &mut impl FnMut(Range<usize>, SpanKind)) {
    let mut offset = range.start;
    for line in text.get(range.clone()).unwrap_or_default().split_inclusive('\n') {
        let rest = line.trim_start_matches([' ', '\t']);
        let indent = line.len() - rest.len();
        if let Some(after) = rest.strip_prefix('>') {
            let len = 1 + usize::from(after.starts_with(' '));
            push(offset + indent..offset + indent + len, SpanKind::Marker);
        }
        offset += line.len();
    }
}

fn trim_newline(text: &str, range: Range<usize>) -> Range<usize> {
    let trimmed = text.get(range.clone()).unwrap_or_default().trim_end_matches(['\n', '\r']);
    range.start..range.start + trimmed.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use SpanKind::*;

    fn kinds(text: &str) -> Vec<(&str, SpanKind)> {
        spans(text).into_iter().map(|s| (&text[s.range], s.kind)).collect()
    }

    #[test]
    fn emphasis_and_markers() {
        assert_eq!(
            kinds("A *quiet* **loud** day."),
            vec![
                ("*quiet*", Emphasis),
                ("*", Marker),
                ("*", Marker),
                ("**loud**", Strong),
                ("**", Marker),
                ("**", Marker),
            ]
        );
    }

    #[test]
    fn blocks() {
        let text = "## Interlude\n\n> Dear Mara,\n> come home.\n\n***\n\nText[^1].\n\n[^1]: A note.\n";
        let got = kinds(text);
        assert!(got.contains(&("## Interlude", Heading)));
        assert!(got.contains(&("## ", Marker)));
        assert!(got.contains(&("> ", Marker)));
        assert!(got.contains(&("***", SceneBreak)));
        assert!(got.contains(&("[^1]", FootnoteRef)));
        assert!(got.iter().any(|(_, k)| *k == FootnoteDef));
    }

    #[test]
    fn escaped_punctuation_and_breaks_in_rendered_prose() {
        let text = "C:\\Folder\\name 2\\*3 \\\\ \\[six\\]\\\nNext.";
        let mut visible = text.to_string();
        for c in concealed(text).into_iter().rev() {
            visible.replace_range(c.range, "");
        }
        assert_eq!(visible, "C:\\Folder\\name 2*3 \\ [six]\nNext.");
    }

    #[test]
    fn only_prose_small_caps_delimiters_are_concealed() {
        let text = "[É. V.]{.smallcaps} `[code]{.smallcaps}` [other]{.x}\n\n    [code]{.smallcaps}";
        let hidden: Vec<_> = concealed(text).into_iter().map(|c| &text[c.range]).collect();
        assert_eq!(hidden, ["[", "]{.smallcaps}"]);
    }

    #[test]
    fn concealed_ranges() {
        let text = "## Interlude\n\nA *quiet* day[^n].\n\n***\n\n> Dear Mara,\n\n[^n]: A note.\n";
        let got: Vec<_> = concealed(text).into_iter().map(|c| (&text[c.range], c.kind)).collect();
        assert_eq!(
            got,
            vec![
                ("## ", ConcealKind::Marker),
                ("*", ConcealKind::Marker),
                ("*", ConcealKind::Marker),
                ("[^n]", ConcealKind::FootnoteRef("n".into())),
                ("***", ConcealKind::SceneBreak),
                ("> ", ConcealKind::Quote),
            ]
        );
    }
}
