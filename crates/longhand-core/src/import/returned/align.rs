//! Paragraph alignment and the two word-level maps, sent → returned
//! and sent → current. Missing lines are never deletion instructions.

use std::collections::BTreeMap;
use std::ops::Range;

use similar::{Algorithm, DiffOp, capture_diff_slices};
use unicode_segmentation::UnicodeSegmentation as _;

#[derive(Debug, Default)]
pub(super) struct Match {
    pub candidates: Vec<usize>,
    pub confirm: bool,
}

// Keep the candidate search bounded even for thousands of identical
// paragraphs. Always require confirmation on a repeated passage.
const NEIGHBOURS: usize = 32;

fn nearest(indices: &[usize], index: usize) -> Vec<usize> {
    let mid = indices.partition_point(|i| *i < index);
    let mut choices: Vec<_> =
        indices.iter().skip(mid.saturating_sub(NEIGHBOURS)).take(2 * NEIGHBOURS + 1).copied().collect();
    choices.sort_by_key(|i| i.abs_diff(index));
    choices
}

/// Index one side by paragraph text. Offer occurrences nearest the
/// aligned position first when the passage repeats.
pub(super) fn align(old: &[&str], new: &[&str]) -> Vec<Match> {
    let mut matches: Vec<_> = new.iter().map(|_| Match::default()).collect();
    let mut occurrences: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for (i, text) in old.iter().enumerate() {
        occurrences.entry(*text).or_default().push(i);
    }
    for op in capture_diff_slices(Algorithm::Patience, old, new) {
        let (left, right) = (op.old_range(), op.new_range());
        for j in right.clone() {
            let (Some(found), Some(text)) = (matches.get_mut(j), new.get(j)) else { continue };
            let index = left.start + (j - right.start);
            if let Some(all) = occurrences.get(text) {
                found.candidates = nearest(all, index);
                found.confirm = all.len() > 1 || !matches!(op, DiffOp::Equal { .. });
                continue;
            }
            // Between two unchanged stretches, look for surrounding words.
            // For large rewrites only inspect neighbours of the order match.
            let mut best = 0;
            let start = left.start.max(index.saturating_sub(NEIGHBOURS));
            for i in start..left.end.min(index + NEIGHBOURS + 1) {
                let Some(base) = old.get(i) else { continue };
                let score = similarity(base, text);
                if score >= 30 && score >= best {
                    if score > best {
                        found.candidates.clear();
                    }
                    best = score;
                    found.candidates.push(i);
                }
            }
            if found.candidates.is_empty() && left.len() == right.len() {
                // Same position alone can suggest a pairing to inspect,
                // never an automatic replacement.
                found.candidates.push(index);
                found.confirm = true;
            }
            found.candidates.sort_by_key(|i| i.abs_diff(index));
            // A partial response with skipped paragraphs has fewer
            // positional clues. Insist on checking a weak word match.
            found.confirm |= left.len() != right.len() && best < 60;
            if let [i] = found.candidates.as_slice()
                && let Some(repeated) = old.get(*i).and_then(|t| occurrences.get(t))
                && repeated.len() > 1
            {
                found.candidates = nearest(repeated, *i);
            }
            found.confirm |= found.candidates.len() > 1;
        }
    }
    matches
}

fn similarity(a: &str, b: &str) -> usize {
    let mut words = BTreeMap::<_, usize>::new();
    let mut total = 0;
    for word in a.unicode_words() {
        *words.entry(word).or_default() += 1;
        total += 1;
    }
    let mut common = 0;
    for word in b.unicode_words() {
        total += 1;
        if let Some(n) = words.get_mut(word).filter(|n| **n > 0) {
            *n -= 1;
            common += 1;
        }
    }
    (200 * common) / total.max(1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

pub(super) fn changes(old: &str, new: &str) -> Vec<Change> {
    let (a, b): (Vec<_>, Vec<_>) = (old.split_word_bounds().collect(), new.split_word_bounds().collect());
    let offsets = |tokens: &[&str]| {
        let mut at = 0;
        std::iter::once(0)
            .chain(tokens.iter().map(|t| {
                at += t.len();
                at
            }))
            .collect::<Vec<_>>()
    };
    let (left, right) = (offsets(&a), offsets(&b));
    let bytes =
        |positions: &[usize], range: Range<usize>| Some(*positions.get(range.start)?..*positions.get(range.end)?);
    capture_diff_slices(Algorithm::Patience, &a, &b)
        .into_iter()
        .filter(|op| !matches!(op, DiffOp::Equal { .. }))
        .filter_map(|op| Some(Change { old: bytes(&left, op.old_range())?, new: bytes(&right, op.new_range())? }))
        .collect()
}

/// A range can cross only unchanged words. A point on the edge of an
/// edit, especially two insertions in one spot, needs a decision too.
pub(super) fn project(range: &Range<usize>, changes: &[Change]) -> Option<Range<usize>> {
    let mut mapped = range.clone();
    for c in changes {
        if c.old.start > range.end {
            break;
        }
        if c.old.end < range.start || (c.old.end == range.start && !range.is_empty() && !c.old.is_empty()) {
            let start = c.new.end + (range.start - c.old.end);
            mapped = start..start + range.len();
        } else if c.old.start < range.end || c.old.is_empty() || range.is_empty() {
            return None;
        }
    }
    Some(mapped)
}
