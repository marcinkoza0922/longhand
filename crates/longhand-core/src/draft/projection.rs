//! Text consumers see the words, with a way back to source byte ranges.

use std::borrow::Cow;
use std::ops::Range;

/// Try the same quotation without formatting before fuzzy matching.
/// The quote can include just one side of a span, so project its context
/// with it, then retain the words inside the old selection.
pub(crate) fn locate(text: &str, anchor: &crate::annotation::Anchor) -> Option<Range<usize>> {
    let saved = format!("{}{}{}", anchor.prefix, anchor.quote, anchor.suffix);
    let before = Projection::new(&saved);
    let after = Projection::new(text);
    if before.gaps.is_empty() && after.gaps.is_empty() {
        return None;
    }
    let start = before.visible(anchor.prefix.len());
    let end = before.visible(anchor.prefix.len() + anchor.quote.len());
    let quote = before.text.get(start..end).filter(|s| !s.is_empty())?;
    let mut hits = after.text.match_indices(quote);
    let (at, _) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    let prefix = before.text.get(..start)?;
    let suffix = before.text.get(end..)?;
    if quote.len() < 32
        && !after.text.get(..at)?.ends_with(prefix)
        && !after.text.get(at + quote.len()..)?.starts_with(suffix)
    {
        return None;
    }
    Some(after.source(at..at + quote.len()))
}

pub struct Projection<'a> {
    pub text: Cow<'a, str>,
    // Visible offset, cumulative number of skipped bytes.
    gaps: Vec<(usize, usize)>,
}

impl<'a> Projection<'a> {
    pub fn new(source: &'a str) -> Self {
        let markers = super::markers(source);
        if markers.is_empty() {
            return Self { text: Cow::Borrowed(source), gaps: Vec::new() };
        }
        let mut text = String::new();
        let mut gaps = Vec::new();
        let mut at = 0;
        for marker in markers {
            text.push_str(source.get(at..marker.start).expect("ordered draft markers"));
            if source.get(marker.clone()) == Some(crate::cells::DIVIDER) {
                text.push(' ');
            }
            at = marker.end;
            gaps.push((text.len(), at - text.len()));
        }
        text.push_str(source.get(at..).expect("end of draft marker"));
        Self { text: Cow::Owned(text), gaps }
    }

    pub(crate) fn visible(&self, at: usize) -> usize {
        let gaps = self.gaps.partition_point(|&(i, n)| i + n <= at);
        at.saturating_sub(gaps.checked_sub(1).and_then(|i| self.gaps.get(i)).map_or(0, |g| g.1))
    }

    pub fn source(&self, range: Range<usize>) -> Range<usize> {
        let offset = |i: usize| i.checked_sub(1).and_then(|j| self.gaps.get(j)).map_or(0, |g| g.1);
        let start = range.start + offset(self.gaps.partition_point(|g| g.0 <= range.start));
        let end = range.end + offset(self.gaps.partition_point(|g| g.0 < range.end));
        start..end.max(start)
    }
}
