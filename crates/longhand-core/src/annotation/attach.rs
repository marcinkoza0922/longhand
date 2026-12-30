//! Placing an anchor in prose read from disk ([`super::SceneAnnotations::attach`]).
//!
//! In order (`docs/design/file-formats/annotations.md`):
//!
//! 1. the quote at the hint;
//! 2. else the occurrence of the quote whose prefix and suffix match best,
//!    the one closest to the hint breaking ties;
//! 3. else a fuzzy match: the stretch of prose closest to the quote by edit
//!    distance (in characters), at most a quarter of the quote's length,
//!    with the prefix and suffix and then closeness to the hint breaking
//!    ties;
//! 4. otherwise the annotation is orphaned.
//!
//! Steps 2 and 3 only take a place they are *confident* of ([`confident`]):
//! one where at least [`CONFIDENT_CONTEXT`] bytes of the prefix and suffix
//! match, or all of one of them (an anchor at the start or end of the
//! scene has little context), or where the quote is long enough to be
//! telling on its own ([`TELLING_QUOTE`]). Otherwise a comment on "Mara"
//! whose sentence was deleted would jump to the next "Mara" in the scene
//! instead of being listed as an orphan to place by hand.
//!
//! The fuzzy search is bounded. The quote is cut into `k + 1` chunks, where
//! `k` is the edit budget; a match with at most `k` edits contains at least
//! one chunk unchanged, so exact occurrences of the chunks seed candidate
//! windows. Windows are ranked by how many chunks agree on them, and only
//! the best few ([`MAX_WINDOWS`], plus the window at the hint) are aligned,
//! each with an edit-distance table of `quote × window` cells. A few hundred
//! annotations attach to an 8,000-word scene in milliseconds (see
//! `examples/attach.rs`).

use std::cell::OnceCell;
use std::ops::Range;

use super::Anchor;

/// How many seeded windows the fuzzy search aligns, at most, besides the
/// one at the hint.
const MAX_WINDOWS: usize = 8;

/// Bytes of matching context (prefix and suffix together) that make a
/// place away from the hint confident: about two words.
const CONFIDENT_CONTEXT: usize = 10;

/// A quote this long (bytes) is confident wherever it matches.
const TELLING_QUOTE: usize = 32;

/// Prose to attach anchors to, with its characters indexed on first use.
pub(super) struct Prose<'a> {
    pub(super) text: &'a str,
    /// The characters and the byte offset of each, plus `text.len()` at the end.
    chars: OnceCell<(Vec<char>, Vec<usize>)>,
}

impl<'a> Prose<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self { text, chars: OnceCell::new() }
    }

    fn chars(&self) -> &[char] {
        &self.indexed().0
    }

    /// Byte offset of char `ix` (`text.len()` for `ix >= chars().len()`).
    fn byte(&self, ix: usize) -> usize {
        self.indexed().1.get(ix).copied().unwrap_or(self.text.len())
    }

    /// Index of the char at or after byte `at`.
    fn char_index(&self, at: usize) -> usize {
        self.indexed().1.partition_point(|&o| o < at)
    }

    fn indexed(&self) -> &(Vec<char>, Vec<usize>) {
        self.chars.get_or_init(|| {
            let (chars, mut offsets): (Vec<char>, Vec<usize>) = self.text.char_indices().map(|(o, c)| (c, o)).unzip();
            offsets.push(self.text.len());
            (chars, offsets)
        })
    }
}

impl Anchor {
    /// Where this anchor is in `prose`, or `None` if it can't be placed
    /// confidently.
    pub fn locate(&self, prose: &str) -> Option<Range<usize>> {
        locate(&Prose::new(prose), self)
    }
}

/// Where `anchor` is in `prose`, or `None` if it can't be placed.
pub(super) fn locate(prose: &Prose, anchor: &Anchor) -> Option<Range<usize>> {
    if anchor.quote.is_empty() {
        return locate_point(prose.text, anchor);
    }
    let text = prose.text;
    let at_hint = anchor.hint..anchor.hint.saturating_add(anchor.quote.len());
    if text.get(at_hint.clone()) == Some(anchor.quote.as_str()) {
        return Some(at_hint);
    }
    let len = anchor.quote.len();
    occurrences(text, &anchor.quote)
        .map(|start| start..start + len)
        .filter(|r| confident(text, anchor, r))
        .min_by_key(|r| rank(text, anchor, r))
        .or_else(|| crate::draft::projection::locate(text,anchor))
        .or_else(|| fuzzy(prose, anchor))
}

/// An empty quote marks a point (an empty revision mark, where text was
/// deleted): where the prefix ends and the suffix starts, closest to the
/// hint. Failing that, where only one of them still is (the end of the
/// prefix, or the start of the suffix), if it is a confident place: the
/// most context matching, then closest to the hint.
fn locate_point(text: &str, anchor: &Anchor) -> Option<Range<usize>> {
    let context = format!("{}{}", anchor.prefix, anchor.suffix);
    if context.is_empty() {
        let at = anchor.hint;
        return (at <= text.len() && text.is_char_boundary(at)).then_some(at..at);
    }
    let exact = occurrences(text, &context)
        .map(|start| start + anchor.prefix.len())
        .min_by_key(|&at| (at.abs_diff(anchor.hint), at));
    if let Some(at) = exact {
        return Some(at..at);
    }
    let after_prefix = (!anchor.prefix.is_empty())
        .then(|| occurrences(text, &anchor.prefix).map(|start| start + anchor.prefix.len()))
        .into_iter()
        .flatten();
    let before_suffix = (!anchor.suffix.is_empty()).then(|| occurrences(text, &anchor.suffix)).into_iter().flatten();
    after_prefix
        .chain(before_suffix)
        .map(|at| at..at)
        .filter(|r| context_score(text, anchor, r) >= CONFIDENT_CONTEXT)
        .min_by_key(|r| rank(text, anchor, r))
}

/// Sort key for a candidate range: best context first, then closest to the
/// hint, then leftmost.
type Rank = (std::cmp::Reverse<usize>, usize, usize);

fn rank(text: &str, anchor: &Anchor, range: &Range<usize>) -> Rank {
    (std::cmp::Reverse(context_score(text, anchor, range)), range.start.abs_diff(anchor.hint), range.start)
}

/// Whether `range` is a confident place for `anchor` away from its hint:
/// see the module docs and `docs/spec/editor.md#edit-015`.
fn confident(text: &str, anchor: &Anchor, range: &Range<usize>) -> bool {
    let (before, after) = context(text, anchor, range);
    let whole = |matched: usize, side: &str| !side.is_empty() && matched == side.len();
    anchor.quote.len() >= TELLING_QUOTE
        || (anchor.prefix.is_empty() && anchor.suffix.is_empty())
        || before + after >= CONFIDENT_CONTEXT
        || whole(before, &anchor.prefix)
        || whole(after, &anchor.suffix)
}

/// How many bytes of the anchor's prefix and suffix match the prose around
/// `range`, together.
fn context_score(text: &str, anchor: &Anchor, range: &Range<usize>) -> usize {
    let (before, after) = context(text, anchor, range);
    before + after
}

/// How many bytes of the anchor's prefix match the prose before `range`,
/// and of its suffix the prose after it.
fn context(text: &str, anchor: &Anchor, range: &Range<usize>) -> (usize, usize) {
    let before = common_len(text.get(..range.start).unwrap_or_default().chars().rev(), anchor.prefix.chars().rev());
    let after = common_len(text.get(range.end..).unwrap_or_default().chars(), anchor.suffix.chars());
    (before, after)
}

/// Bytes in the common start of two char sequences.
fn common_len(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> usize {
    a.zip(b).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum()
}

/// Start of every occurrence of `needle` in `text`, overlapping ones too.
pub(super) fn occurrences<'t>(text: &'t str, needle: &'t str) -> impl Iterator<Item = usize> + 't {
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + text.get(from..)?.find(needle)?;
        from = start + text.get(start..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
        Some(start)
    })
}

/// A fuzzy match of the anchor's quote: see the module docs.
fn fuzzy(prose: &Prose, anchor: &Anchor) -> Option<Range<usize>> {
    let quote: Vec<char> = anchor.quote.chars().collect();
    let budget = quote.len() / 4;
    if budget == 0 {
        return None;
    }
    let hint = prose.char_index(anchor.hint.min(prose.text.len()));
    let mut best = Best::default();
    best.consider(prose, anchor, &quote, hint, budget);
    // One edit away at the hint with all of its context: nothing can beat
    // that (an exact match would have been found already).
    let unbeatable = best.distance() == Some(1)
        && best.range.as_ref().is_some_and(|r| context_score(prose.text, anchor, r) == anchor.prefix.len() + anchor.suffix.len());
    if unbeatable {
        return best.range;
    }

    let mut tried = vec![hint];
    for (start, votes) in seeded_starts(prose, &quote, budget, hint) {
        if tried.len() > MAX_WINDOWS {
            break;
        }
        // Each chunk missing here costs an edit: stop once no window left
        // can beat the best match found.
        if best.distance().is_some_and(|d| budget + 1 - votes > d) {
            break;
        }
        if tried.iter().all(|s| s.abs_diff(start) > budget) {
            tried.push(start);
            best.consider(prose, anchor, &quote, start, budget);
        }
    }
    best.range
}

/// The best fuzzy match so far: fewest edits, then best context, then
/// closest to the hint.
#[derive(Default)]
struct Best {
    /// Edit distance, then [`Rank`].
    key: Option<(usize, Rank)>,
    range: Option<Range<usize>>,
}

impl Best {
    fn distance(&self) -> Option<usize> {
        self.key.as_ref().map(|k| k.0)
    }

    /// Align the quote to the window around char `start` and keep the best
    /// confident match in it, if it beats the best so far.
    fn consider(&mut self, prose: &Prose, anchor: &Anchor, quote: &[char], start: usize, budget: usize) {
        let chars = prose.chars();
        let window = start.saturating_sub(budget)..(start + quote.len() + budget).min(chars.len());
        for (range, distance) in align(quote, chars, window, budget) {
            let bytes = prose.byte(range.start)..prose.byte(range.end);
            if !confident(prose.text, anchor, &bytes) {
                continue;
            }
            let key = (distance, rank(prose.text, anchor, &bytes));
            if self.key.as_ref().is_none_or(|k| &key < k) {
                self.key = Some(key);
                self.range = Some(bytes);
            }
        }
    }
}

/// Likely starts (char indices) of a match of `quote` with at most `budget`
/// edits, best first, with how many different chunks agree on each:
/// where exact occurrences of its `budget + 1` chunks put its start, ranked
/// by how many different chunks agree (within `budget`), then by closeness
/// to `hint`.
fn seeded_starts(prose: &Prose, quote: &[char], budget: usize, hint: usize) -> Vec<(usize, usize)> {
    let pieces = budget + 1;
    // The chunks, each distinct string once with every (chunk, char offset)
    // it stands for, all searched for in one pass.
    let mut needles: Vec<(String, Vec<(usize, usize)>)> = Vec::new();
    for chunk in 0..pieces {
        let (from, to) = (chunk * quote.len() / pieces, (chunk + 1) * quote.len() / pieces);
        let needle: String = quote.get(from..to).unwrap_or_default().iter().collect();
        match needles.iter_mut().find(|(n, _)| *n == needle) {
            Some((_, owners)) => owners.push((chunk, from)),
            None => needles.push((needle, vec![(chunk, from)])),
        }
    }
    let Ok(matcher) = aho_corasick::AhoCorasick::new(needles.iter().map(|(n, _)| n)) else {
        return Vec::new();
    };
    // (implied start, chunk) for every occurrence of every chunk.
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for found in matcher.find_overlapping_iter(prose.text) {
        let at = prose.char_index(found.start());
        let owners = needles.get(found.pattern().as_usize()).map(|(_, o)| o.as_slice()).unwrap_or_default();
        for &(chunk, from) in owners {
            hits.push((at.saturating_sub(from), chunk));
        }
    }
    hits.sort_unstable();
    hits.dedup();

    // Distinct chunks within `budget` of each hit, by a sliding window.
    let mut counts = vec![0usize; pieces];
    let (mut distinct, mut lo, mut hi) = (0, 0, 0);
    let mut ranked: Vec<(usize, usize)> = Vec::with_capacity(hits.len());
    for &(start, _) in &hits {
        while let Some(&(at, chunk)) = hits.get(hi)
            && at <= start + budget
        {
            if let Some(n) = counts.get_mut(chunk) {
                *n += 1;
                distinct += usize::from(*n == 1);
            }
            hi += 1;
        }
        while let Some(&(at, chunk)) = hits.get(lo)
            && at + budget < start
        {
            if let Some(n) = counts.get_mut(chunk) {
                *n -= 1;
                distinct -= usize::from(*n == 0);
            }
            lo += 1;
        }
        ranked.push((distinct, start));
    }
    ranked.sort_unstable_by_key(|&(votes, start)| (std::cmp::Reverse(votes), start.abs_diff(hint), start));
    ranked.into_iter().map(|(votes, start)| (start, votes)).collect()
}

/// Every stretch of `chars[window]` that `quote` aligns to with at most
/// `budget` edits, as (char range, edit distance): one per end position,
/// with the start of its cheapest alignment. Semi-global edit distance:
/// skipping prose before and after the match is free.
fn align(quote: &[char], chars: &[char], window: Range<usize>, budget: usize) -> Vec<(Range<usize>, usize)> {
    // Column for the prose position `pos`: cell i is (cost, start) of the
    // best alignment of quote[..i] ending at `pos`.
    let mut cells: Vec<(usize, usize)> = (0..=quote.len()).map(|i| (i, window.start)).collect();
    let mut out = Vec::new();
    let Some((first, rest)) = cells.split_first_mut() else { return out };
    let prose = chars.get(window.clone()).unwrap_or_default();
    for (pos, &c) in prose.iter().enumerate().map(|(i, c)| (window.start + i, c)) {
        let mut diag = *first;
        *first = (0, pos + 1);
        // The cell just computed, for quote[..i - 1].
        let mut up = *first;
        for (&q, cell) in quote.iter().zip(rest.iter_mut()) {
            let old = *cell;
            let mut best = (diag.0 + usize::from(q != c), diag.1);
            if old.0 + 1 < best.0 {
                best = (old.0 + 1, old.1); // a prose char the quote lacks
            }
            if up.0 + 1 < best.0 {
                best = (up.0 + 1, up.1); // a quote char the prose lacks
            }
            *cell = best;
            (up, diag) = (best, old);
        }
        if up.0 <= budget {
            out.push((up.1..pos + 1, up.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(quote: &str, prefix: &str, suffix: &str, hint: usize) -> Anchor {
        Anchor { quote: quote.into(), prefix: prefix.into(), suffix: suffix.into(), hint, ..Anchor::default() }
    }

    fn found<'t>(text: &'t str, anchor: &Anchor) -> Option<&'t str> {
        locate(&Prose::new(text), anchor).map(|r| &text[r])
    }

    #[test]
    fn occurrences_overlap() {
        assert_eq!(occurrences("aaaa", "aa").collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(occurrences("éaéa", "a").collect::<Vec<_>>(), vec![2, 5]);
        assert_eq!(occurrences("abc", "x").count(), 0);
    }

    #[test]
    fn quote_at_hint_wins() {
        let text = "the tide, the tide";
        assert_eq!(locate(&Prose::new(text), &anchor("tide", "", "", 14)), Some(14..18));
        // A hint inside a char or past the end is just a miss.
        assert_eq!(locate(&Prose::new("é tide"), &anchor("tide", "", "", 1)), Some(3..7));
        assert_eq!(locate(&Prose::new(text), &anchor("tide", "", "", 1000)), Some(14..18));
        assert_eq!(locate(&Prose::new(text), &anchor("tide", "", "", 0)), Some(4..8));
    }

    #[test]
    fn best_context_then_closest_to_hint() {
        let text = "Mara left. Then Mara came back. Mara slept.";
        // The context picks the second, though the hint is nearer the third.
        let a = anchor("Mara", "Then ", " came", 36);
        assert_eq!(locate(&Prose::new(text), &a), Some(16..20));
        // Without context, the one closest to the hint.
        assert_eq!(locate(&Prose::new(text), &anchor("Mara", "", "", 30)), Some(32..36));
        // Equal context, equal distance: the leftmost.
        assert_eq!(locate(&Prose::new("ab ab"), &anchor("ab", "", "", 1)), Some(0..2));
    }

    #[test]
    fn fuzzy_match_within_a_quarter() {
        let text = "Out past the breakwater, nobody is waiting at the dock tonight.";
        let a = anchor("nobody was waiting", "breakwater, ", " at the", 3);
        assert_eq!(found(text, &a), Some("nobody is waiting"));
        // Too many edits: orphaned.
        let a = anchor("everybody was sleeping", "breakwater, ", " at the", 3);
        assert_eq!(found(text, &a), None);
        // Quotes under four characters must match exactly.
        assert_eq!(found("the cat", &anchor("cot", "", "", 4)), None);
    }

    #[test]
    fn fuzzy_ties_broken_by_context_then_hint() {
        let text = "the grey gull. the grey gull. the grey gull.";
        let a = anchor("the gray gull", "gull. ", ". the", 0);
        // Same distance everywhere; the middle one has both prefix and suffix.
        assert_eq!(locate(&Prose::new(text), &a), Some(15..28));
        let a = anchor("the gray gull", "", "", 40);
        assert_eq!(locate(&Prose::new(text), &a), Some(30..43));
    }

    #[test]
    fn fuzzy_ranges_are_on_char_boundaries() {
        let text = "«Zoë» said «Zoé» — ñandú, über alles.";
        let a = anchor("«Zoë» — ñandú", "", "", 0);
        let range = locate(&Prose::new(text), &a).unwrap();
        assert_eq!(&text[range], "«Zoé» — ñandú");
        for (quote, hint) in [("ñandu, uber", 5), ("über allés", 0), ("aid «Zo", 9)] {
            let range = locate(&Prose::new(text), &anchor(quote, "", "", hint)).unwrap();
            assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        }
    }

    #[test]
    fn fuzzy_finds_a_match_far_from_the_hint() {
        let filler = "Gulls wheeled over the harbour and the nets dried in the sun. ".repeat(200);
        let text = format!("{filler}The admiral kept the letter in his coat.{filler}");
        let a = anchor("The admirall kept a letter in his coat", "", "", 0);
        assert_eq!(found(&text, &a), Some("The admiral kept the letter in his coat"));
    }

    #[test]
    fn places_away_from_the_hint_need_context() {
        let before = "Mara Voss came in. Nobody was waiting. Mara sat down.";
        let a = Anchor::new(before, 39..43);
        // "Mara sat down" was deleted: the other Mara shares no context.
        assert_eq!(found("Later, Mara Voss came in. Nobody was waiting.", &a), None);
        // Its sentence moved: found by its context.
        let moved = "Mara sat down. Mara Voss came in. Nobody was waiting.";
        assert_eq!(locate(&Prose::new(moved), &a), Some(0..4));
        assert_eq!(found("Mara Voss came in. Then nobody was waiting. Mara sat down.", &a), Some("Mara"));
        // Little of the context matches, but all of the suffix (the scene's end).
        let end = Anchor::new(before, 44..52);
        assert_eq!(found("Mara Voss came in. Then Mara sat down.", &end), Some("sat down"));
        // Edited inside, a fuzzy match needs context too.
        let a = Anchor::new(before, 19..37);
        assert_eq!(found("Mara Voss came in. Nobody is waiting.", &a), Some("Nobody is waiting"));
        assert_eq!(found("Nobody is waiting, said Mara Voss.", &a), None);
        // A long quote is telling wherever it is.
        let long = Anchor::new(before, 0..37);
        assert_eq!(found("At last. Mara Voss came in. Nobody was waiting", &long), Some(&before[0..37]));
    }

    #[test]
    fn stale_ranges_make_empty_anchors_not_panics() {
        assert_eq!(Anchor::new("é tide", 1..3).quote, "");
        assert_eq!(Anchor::new("tide", 2..99).quote, "");
        assert_eq!(Anchor::new("tide", 50..60).prefix, "");
    }

    #[test]
    fn empty_quote_is_a_point() {
        let text = "One. Two. Three.";
        assert_eq!(locate(&Prose::new(text), &anchor("", "Two.", " Three", 0)), Some(9..9));
        assert_eq!(locate(&Prose::new(text), &anchor("", "", "", 4)), Some(4..4));
        assert_eq!(locate(&Prose::new("é"), &anchor("", "", "", 1)), None);
        assert_eq!(locate(&Prose::new(text), &anchor("", "Four", "", 0)), None);
    }

    #[test]
    fn an_empty_quote_falls_back_to_one_side_of_its_context() {
        let a = anchor("", "the evening tide, and ", " was waiting at the dock", 30);
        // Its prefix and suffix as they were: between them.
        let text = "The ship came in on the evening tide, and  was waiting at the dock.";
        assert_eq!(locate(&Prose::new(text), &a), Some(42..42));
        // The text after it was edited outside the app: after the prefix.
        let text = "The ship came in on the evening tide, and somebody stood there.";
        assert_eq!(locate(&Prose::new(text), &a), Some(42..42));
        // The text before it: before the suffix.
        let text = "It was late. Nobody was waiting at the dock.";
        assert_eq!(locate(&Prose::new(text), &a), Some(19..19));
        // Too little of either: orphaned.
        let short = anchor("", "and ", " was", 0);
        assert_eq!(locate(&Prose::new("Tide and  was all."), &short), Some(9..9), "both together, still exact");
        assert_eq!(locate(&Prose::new("Tide and time is all."), &short), None);
    }
}
