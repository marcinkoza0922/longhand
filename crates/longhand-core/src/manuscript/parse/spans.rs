//! The parser's second pass: bracketed spans (`[text]{.smallcaps}`),
//! found in the source and their brackets replaced by control characters
//! that pulldown-cmark reads as plain text, then split back into pieces.

use std::ops::Range;

use super::divs::attributes;
use super::{SPAN_CLOSE, SPAN_DIGIT, SPAN_FILL, SPAN_OPEN};

/// A bracketed span `[…]{…}`.
#[derive(Debug)]
pub(super) struct Span {
    /// The `[`.
    pub(super) open: usize,
    /// From the `]` to the `}`.
    pub(super) close: Range<usize>,
    pub(super) smallcaps: bool,
}

/// Find the bracketed spans, and replace their brackets in `text` with
/// markers of the same length.
pub(super) fn find_spans(text: &mut [u8]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut i = 0;
    while let Some(pair) = text.get(i..i + 2) {
        if pair != b"]{" || escaped(text, i) {
            i += 1;
            continue;
        }
        let Some(len) = text.get(i + 2..).and_then(|rest| rest.iter().position(|&b| matches!(b, b'}' | b'{' | b'\n')))
        else {
            break;
        };
        let end = i + 2 + len;
        if text.get(end) != Some(&b'}') {
            i += 1;
            continue;
        }
        let tokens = text.get(i + 2..end).and_then(|t| std::str::from_utf8(t).ok()).and_then(attributes);
        let open = tokens.as_ref().and_then(|_| span_opener(text, i));
        if let (Some(tokens), Some(open)) = (tokens, open)
            && text.get(open + 1) != Some(&b'^')
        {
            let index = spans.len().to_string();
            // `]{.x}` has room for four digits; a longer `{…}` for more.
            if index.len() < end + 1 - i {
                let smallcaps = tokens.contains(&".smallcaps");
                if let Some(b) = text.get_mut(open) {
                    *b = SPAN_OPEN;
                }
                if let Some((bracket, rest)) = text.get_mut(i..=end).and_then(<[u8]>::split_first_mut) {
                    *bracket = SPAN_CLOSE;
                    for (k, b) in rest.iter_mut().enumerate() {
                        *b = index.as_bytes().get(k).map_or(SPAN_FILL, |d| SPAN_DIGIT + (d - b'0'));
                    }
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
    for (k, &byte) in text.get(..close).unwrap_or_default().iter().enumerate().rev() {
        match byte {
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
    text.get(..at).unwrap_or_default().iter().rev().take_while(|&&b| b == b'\\').count() % 2 == 1
}

/// A piece of text with span markers taken out.
pub(super) enum Piece<'t> {
    Text(&'t str),
    Open,
    Close(usize),
}

/// Split text at span markers.
pub(super) fn pieces(text: &str) -> Vec<Piece<'_>> {
    // The markers are ASCII control characters: every cut is on a character boundary.
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            SPAN_OPEN => {
                out.push(Piece::Text(text.get(start..i).unwrap_or_default()));
                out.push(Piece::Open);
                i += 1;
            }
            SPAN_CLOSE => {
                out.push(Piece::Text(text.get(start..i).unwrap_or_default()));
                i += 1;
                let mut index = 0;
                while let Some(&digit) = bytes.get(i).filter(|b| (SPAN_DIGIT..SPAN_DIGIT + 10).contains(*b)) {
                    index = index * 10 + usize::from(digit - SPAN_DIGIT);
                    i += 1;
                }
                while bytes.get(i) == Some(&SPAN_FILL) {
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
    out.push(Piece::Text(text.get(start..).unwrap_or_default()));
    out
}
