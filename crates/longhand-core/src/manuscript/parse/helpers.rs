//! Small functions the parser's passes share: heading levels, tidying
//! inline content, stripping containers' prefixes from source lines, and
//! walking the footnote references in blocks.

use pulldown_cmark::HeadingLevel;

use super::builder::Container;
use crate::manuscript::{Block, Inline};

pub(super) fn heading_level(level: HeadingLevel) -> u8 {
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
pub(super) fn breaks_to_spaces(content: Vec<Inline>) -> Vec<Inline> {
    let mut out = Vec::with_capacity(content.len());
    for inline in content {
        match inline {
            Inline::LineBreak => push_text(&mut out, " "),
            Inline::Text(t) => push_text(&mut out, &t),
            Inline::Emphasis(c) => out.push(Inline::Emphasis(breaks_to_spaces(c))),
            Inline::Strong(c) => out.push(Inline::Strong(breaks_to_spaces(c))),
            Inline::Styled(b, p, c) => out.push(Inline::Styled(b, p, breaks_to_spaces(c))),
            Inline::SmallCaps(c) => out.push(Inline::SmallCaps(breaks_to_spaces(c))),
            other @ (Inline::Image(_) | Inline::Note(_) | Inline::Raw(_)) => out.push(other),
        }
    }
    out
}

/// Trim spaces at the start and end of a line's content.
pub(super) fn trim(mut content: Vec<Inline>) -> Vec<Inline> {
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
pub(super) fn push_text(out: &mut Vec<Inline>, text: &str) {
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
pub(super) fn undefined_notes(inline: Inline) -> Vec<Inline> {
    let Inline::Text(text) = inline else { return vec![inline] };
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some((before, after)) = rest.split_once("[^") {
        let label = after
            .find(|c: char| c == ']' || c == '[' || c.is_whitespace())
            .and_then(|len| after.split_at_checked(len))
            .filter(|(label, _)| !label.is_empty())
            .and_then(|(label, tail)| Some((label, tail.strip_prefix(']')?)));
        push_text(&mut out, before);
        match label {
            Some((label, tail)) => {
                out.push(Inline::Raw(format!("[^{label}]")));
                rest = tail;
            }
            None => {
                push_text(&mut out, "[^");
                rest = after;
            }
        }
    }
    push_text(&mut out, rest);
    out
}

/// Strip the line prefixes of `containers`, outermost first: a quote's
/// `>` (and one space), a note's label on its first line or its indent of
/// up to four spaces after.
pub(super) fn strip_prefixes<'l>(mut line: &'l str, containers: &[Container]) -> &'l str {
    for container in containers {
        match container {
            Container::Quote => line = line.get(quote_marker(line)..).unwrap_or(line),
            Container::Note => {
                let trimmed = line.trim_start_matches(' ');
                if trimmed.starts_with("[^")
                    && let Some((_, after)) = trimmed.split_once("]:")
                {
                    line = after.strip_prefix(' ').unwrap_or(after);
                } else {
                    // Spaces are one byte each.
                    let spaces = (line.len() - trimmed.len()).min(4);
                    line = line.get(spaces..).unwrap_or(line);
                }
            }
        }
    }
    line
}

/// The length of one block quote marker at the start of a line (with up
/// to three spaces before it and one after), or 0 if there is none.
pub(super) fn quote_marker(line: &str) -> usize {
    let rest = line.trim_start_matches(' ');
    let spaces = line.len() - rest.len();
    match rest.strip_prefix('>') {
        Some(after) if spaces <= 3 => spaces + 1 + usize::from(after.starts_with(' ')),
        _ => 0,
    }
}

/// Call `f` with every footnote id referred to in `blocks`, in order.
pub(super) fn for_each_note(blocks: &[Block], f: &mut impl FnMut(usize)) {
    fn inlines(content: &[Inline], f: &mut impl FnMut(usize)) {
        for inline in content {
            match inline {
                Inline::Note(id) => f(*id),
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => inlines(c, f),
                Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, f),
            Block::Quote(b) | Block::Centered(b) => for_each_note(b, f),
            Block::Image(crate::manuscript::Figure::PairedSpread { verso, recto, .. }) => {
                for side in [verso, recto] {
                    match side {
                        crate::manuscript::SpreadSide::Text(b) => for_each_note(b, f),
                        crate::manuscript::SpreadSide::Image(_) => {}
                    }
                }
            }
            Block::Image(
                crate::manuscript::Figure::Block { .. }
                | crate::manuscript::Figure::Plate { .. }
                | crate::manuscript::Figure::PanoramicSpread { .. },
            )
            | Block::VisibleBreak | Block::SceneBreak
            | Block::Raw(_) => {}
        }
    }
}

/// Replace every footnote reference in `blocks` with `f(id)`.
pub(super) fn map_notes(blocks: &mut [Block], f: &impl Fn(usize) -> Inline) {
    fn inlines(content: &mut [Inline], f: &impl Fn(usize) -> Inline) {
        for inline in content.iter_mut() {
            match inline {
                Inline::Note(id) => *inline = f(*id),
                Inline::Emphasis(c) | Inline::Strong(c) | Inline::Styled(_, _, c) | Inline::SmallCaps(c) => inlines(c, f),
                Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_) => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Paragraph(c) | Block::Heading { content: c, .. } => inlines(c, f),
            Block::Quote(b) | Block::Centered(b) => map_notes(b, f),
            Block::Image(crate::manuscript::Figure::PairedSpread { verso, recto, .. }) => {
                for side in [verso, recto] {
                    match side {
                        crate::manuscript::SpreadSide::Text(b) => map_notes(b, f),
                        crate::manuscript::SpreadSide::Image(_) => {}
                    }
                }
            }
            Block::Image(
                crate::manuscript::Figure::Block { .. }
                | crate::manuscript::Figure::Plate { .. }
                | crate::manuscript::Figure::PanoramicSpread { .. },
            )
            | Block::VisibleBreak | Block::SceneBreak
            | Block::Raw(_) => {}
        }
    }
}
