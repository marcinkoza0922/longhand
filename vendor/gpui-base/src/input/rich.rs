//! longhand: shared rich text measurement for soft wrap and inline layout.
use gpui::{Font, Pixels, TextRun, WindowTextSystem, px};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphLayout {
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
) -> Vec<gpui::Boundary> {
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
        for (r, w) in tokens.iter().skip_while(|(r, _)| r.end <= range.start).take_while(|(r, _)| r.start < range.end) {
            section(pos..r.start);
            extra += *w;
            pos = r.end;
        }
        section(pos..range.end);
        total + extra
    };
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
        let mut upper = 1;
        while upper < rest.len() && rest.get(upper - 1).is_some_and(|&end| measure(at..end) <= available) {
            upper *= 2;
        }
        let candidates = rest.get(..upper).unwrap_or(rest);
        let n = candidates.partition_point(|&end| measure(at..end) <= available);
        let Some(&fit) = candidates.get(n.saturating_sub(1)) else { break };
        if fit >= text.len() {
            break;
        }
        let candidate = breaks.partition_point(|&i| i <= fit);
        at = candidate.checked_sub(1).and_then(|i| breaks.get(i)).copied().filter(|&i| i > at).unwrap_or(fit);
        boundaries.push(gpui::Boundary { ix: at, next_indent: 0 });
    }
    boundaries
}
