//! Fuzzy matching for pickers and the command palette, with `nucleo-matcher`
//! (the matcher Helix uses).

use std::ops::Range;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// One candidate that matched the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked {
    /// The candidate's position in the input.
    pub index: usize,
    /// Byte offsets of the matched characters in the candidate, ascending.
    pub positions: Vec<usize>,
}

/// Match `query` against `candidates` and order the matches best first.
/// Equally good matches keep their input order, so callers put what should
/// win ties (recently used items) first. An empty query keeps everything, in
/// order.
pub fn rank<'a>(query: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<Ranked> {
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut indices = Vec::new();
    let mut ranked = Vec::new();
    for (index, text) in candidates.into_iter().enumerate() {
        indices.clear();
        let Some(score) = pattern.indices(Utf32Str::new(text, &mut buf), &mut matcher, &mut indices) else {
            continue;
        };
        indices.sort_unstable();
        indices.dedup();
        ranked.push((score, Ranked { index, positions: char_to_byte(text, &indices) }));
    }
    // Stable: ties stay in input order.
    ranked.sort_by(|(a, _), (b, _)| b.cmp(a));
    ranked.into_iter().map(|(_, r)| r).collect()
}

/// Whether `query` matches `text` at all.
pub fn matches(query: &str, text: &str) -> bool {
    !rank(query, [text]).is_empty()
}

/// Turn ascending char indices into byte offsets.
fn char_to_byte(text: &str, chars: &[u32]) -> Vec<usize> {
    let mut wanted = chars.iter().copied().peekable();
    let mut out = Vec::with_capacity(chars.len());
    for (ix, (byte, _)) in text.char_indices().enumerate() {
        let Some(&next) = wanted.peek() else { break };
        if usize::try_from(next) == Ok(ix) {
            out.push(byte);
            wanted.next();
        }
    }
    out
}

/// Group matched byte positions in `text` into ranges, for highlighting.
/// Positions at or past `limit` are dropped.
pub fn highlight_ranges(text: &str, positions: &[usize], limit: usize) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for &start in positions.iter().filter(|&&p| p < limit.min(text.len())) {
        let end = start + text.get(start..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order<'a>(query: &str, items: &[&'a str]) -> Vec<&'a str> {
        rank(query, items.iter().copied()).into_iter().map(|r| items[r.index]).collect()
    }

    #[test]
    fn empty_query_keeps_everything_in_order() {
        assert_eq!(order("", &["b", "a", "c"]), ["b", "a", "c"]);
    }

    #[test]
    fn better_matches_come_first() {
        let items = ["Toggle binder", "New scene", "New chapter", "Save"];
        assert_eq!(order("nsc", &items), ["New scene"]);
        assert_eq!(order("new", &items)[..2], ["New scene", "New chapter"]);
        assert_eq!(order("chap", &items), ["New chapter"]);
    }

    #[test]
    fn ties_keep_input_order() {
        assert_eq!(order("dock", &["Dockside", "Dockside"]).len(), 2);
        let ranked = rank("a", ["xa", "ya"]);
        assert_eq!(ranked.iter().map(|r| r.index).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn positions_are_byte_offsets() {
        let ranked = rank("cafe", ["Café ever"]);
        assert_eq!(ranked[0].positions, [0, 1, 2, 3]);
        let ranked = rank("ever", ["Café ever"]);
        assert_eq!(ranked[0].positions, [6, 7, 8, 9], "after the two-byte é");
        assert_eq!(highlight_ranges("Café ever", &[0, 1, 2, 3, 6], 100), [0..5, 6..7]);
        assert_eq!(highlight_ranges("Café ever", &[0, 6], 5), vec![0..1], "limited to the label");
    }
}
