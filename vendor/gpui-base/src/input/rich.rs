//! longhand: shared rich text measurement for soft wrap and inline layout.
use gpui::{Font, Pixels, TextRun, WindowTextSystem, px};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphLayout {
    /// longhand: equal-width cell lines, or zero for ordinary prose.
    pub columns: usize,
    /// longhand: the separator color and whether to draw a ruled table.
    pub cell_border: Option<(gpui::Hsla, bool)>,
    pub left: Pixels,
    pub right: Pixels,
    pub first: Pixels,
    pub align: gpui::SharedString,
}

impl ParagraphLayout {
    pub(crate) fn edges(&self, width: Pixels, first: bool) -> (Pixels, Pixels) {
        let indent = if first { self.first } else { -self.first };
        let left = (self.left + indent.max(px(0.))).min(width * 0.8);
        (left, (width - left - self.right).max(px(1.)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichRun {
    pub range: Range<usize>,
    pub font: Font,
    pub size: Pixels,
    pub paragraph: ParagraphLayout,
}

pub(crate) fn paragraph(runs: &[RichRun], range: Range<usize>) -> Option<&ParagraphLayout> {
    let i = runs.partition_point(|r| r.range.end <= range.start);
    runs.get(i).filter(|r| r.range.start < range.end).map(|r| &r.paragraph)
}

// During an edit, old ranges may temporarily point into a UTF-8 character.
// Measure that section with the surrounding font until the host refreshes.
pub(crate) fn pieces(
    text: &str,
    range: Range<usize>,
    start: usize,
    runs: &[RichRun],
    mut emit: impl FnMut(Range<usize>, Option<&RichRun>),
) {
    let mut at = range.start;
    let i = runs.partition_point(|r| r.range.end <= start + at);
    for run in runs.iter().skip(i).take_while(|r| r.range.start < start + range.end) {
        let a = run.range.start.saturating_sub(start).max(at);
        let b = run.range.end.saturating_sub(start).min(range.end);
        if a >= b || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
            continue;
        }
        if a > at {
            emit(at..a, None);
        }
        emit(a..b, Some(run));
        at = b;
    }
    if at < range.end {
        emit(at..range.end, None);
    }
}

/// longhand: one entry per source fragment, in byte order. The column
/// changes at a divider and the visual line starts over in the next cell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CellPiece {
    pub column: usize,
    pub row: usize,
}

pub(crate) fn wrap(
    text: &str,
    start: usize,
    width: Pixels,
    runs: &[RichRun],
    tokens: &[(Range<usize>, Pixels)],
    system: &WindowTextSystem,
    font: &Font,
    size: Pixels,
    para: &ParagraphLayout,
    cells: &mut Vec<CellPiece>,
) -> Vec<gpui::Boundary> {
    if para.columns > 0 {
        let mut boundaries = Vec::new();
        let column_width = width / f32::from(u16::try_from(para.columns).unwrap_or(u16::MAX));
        let mut offset = 0;
        for (column, cell) in text.split_inclusive("⟫⟪").enumerate() {
            let mut wraps = wrap(cell, start + offset, column_width, runs, tokens, system, font, size,
                &ParagraphLayout::default(), cells);
            cells.extend((0..=wraps.len()).map(|row| CellPiece { column, row }));
            for boundary in &mut wraps { boundary.ix += offset; }
            boundaries.extend(wraps);
            offset += cell.len();
            // longhand: the following cell starts at the top of the row.
            // Keep source ranges contiguous even when their y positions reset.
            if offset < text.len() {
                boundaries.push(gpui::Boundary { ix: offset, next_indent: 0 });
            }
        }
        return boundaries;
    }
    let first = tokens.partition_point(|(r, _)| r.end <= start);
    let tokens: Vec<_> = tokens
        .iter()
        .skip(first)
        .take_while(|(r, _)| r.start < start + text.len())
        .filter_map(|(r, w)| {
            let local = r.start.checked_sub(start)?..r.end.checked_sub(start)?;
            text.get(local.clone())?;
            Some((local, *w))
        })
        .collect();
    let measure = |range: Range<usize>| {
        let mut total = px(0.);
        let mut section = |range| {
            pieces(text, range, start, runs, |r, run| {
                let font = run.map_or(font, |r| &r.font).clone();
                let size = run.map_or(size, |r| r.size);
                let tr = TextRun {
                    len: r.len(),
                    font,
                    color: gpui::black(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                total += system.layout_line(text.get(r).unwrap_or_default(), size, &[tr], None).width;
            })
        };
        let mut extra = px(0.);
        let mut pos = range.start;
        let first = tokens.partition_point(|(r, _)| r.end <= range.start);
        for (r, w) in tokens.iter().skip(first).take_while(|(r, _)| r.start < range.end) {
            section(pos..r.start);
            extra += *w;
            pos = r.end;
        }
        section(pos..range.end);
        total + extra
    };
    // longhand: short lines often need only one measurement. Cap the
    // probe so a long paragraph never has to be shaped in full.
    if text.len() <= 128 && measure(0..text.len()) <= para.edges(width, true).1 {
        return Vec::new();
    }
    let ends: Vec<_> = text
        .grapheme_indices(true)
        .map(|(i, c)| i + c.len())
        .filter(|&i| {
            let k = tokens.partition_point(|(r, _)| r.end <= i);
            tokens.get(k).is_none_or(|(r, _)| i <= r.start)
        })
        .collect();
    let breaks: Vec<_> =
        unicode_linebreak::linebreaks(text).map(|(i, _)| i).filter(|i| ends.binary_search(i).is_ok()).collect();
    let mut boundaries = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let (_, available) = para.edges(width, at == 0);
        let rest = ends.get(ends.partition_point(|&i| i <= at)..).unwrap_or_default();
        if rest.is_empty() {
            break;
        }
        // longhand: probe legal word boundaries before individual graphemes.
        // Fall back for oversized words, including ones with no early break.
        let words = breaks.get(breaks.partition_point(|&end| end <= at)..).unwrap_or_default();
        let limit = rest.get(255).copied().unwrap_or(text.len());
        let count = super::display_map::fitting_count(words.len(), |i| {
            let end = *words.get(i)?;
            (end <= limit).then(|| measure(at..end) <= available)
        });
        if let Some(&end) = count.and_then(|n| n.checked_sub(1)).and_then(|i| words.get(i)) {
            at = end;
        } else {
            let count = super::display_map::fitting_count(rest.len(), |i| {
                Some(measure(at..*rest.get(i)?) <= available)
            }).unwrap_or_default();
            let Some(&fit) = rest.get(count.saturating_sub(1)) else { break };
            let candidate = words.partition_point(|&i| i <= fit);
            at = candidate.checked_sub(1).and_then(|i| words.get(i)).copied().unwrap_or(fit);
        }
        if at >= text.len() {
            break;
        }
        boundaries.push(gpui::Boundary { ix: at, next_indent: 0 });
    }
    boundaries
}
