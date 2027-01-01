//! Edits across emphasis in formatted prose. Only touch delimiters at
//! the two edges of the edit. Other source, including escapes, stays put.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

use super::Edit;
use crate::markdown::{self, SpanKind};

struct Style<'a> {
    outer: Range<usize>,
    inner: Range<usize>,
    marker: &'a str,
    close: &'a str,
}

fn styles(text: &str) -> Vec<Style<'_>> {
    let mut result: Vec<_> = markdown::spans(text)
        .into_iter()
        .filter_map(|span| {
            let width = match span.kind {
                SpanKind::Emphasis => 1,
                SpanKind::Strong => 2,
                SpanKind::BlockQuote | SpanKind::Heading | SpanKind::Marker | SpanKind::FootnoteDef
                | SpanKind::FootnoteRef | SpanKind::SceneBreak => return None,
            };
            let outer = span.range;
            if outer.len() <= 2 * width {
                return None;
            }
            let inner = outer.start + width..outer.end - width;
            let marker = text.get(outer.start..inner.start)?;
            Some(Style { outer, inner, marker, close: marker })
        })
        .collect();
    for span in crate::draft::spans(text).into_iter().filter(|s| !s.paragraph) {
        let [open, close] = span.markers();
        result.push(Style {
            outer: span.outer,
            inner: span.inner,
            marker: text.get(open).expect("validated opener"),
            close: text.get(close).expect("validated closer"),
        });
    }
    result.sort_by_key(|s| s.outer.start);
    result
}

/// When the editor would delete an invisible delimiter alone, use the
/// adjacent visible grapheme instead, even through nested markers.
fn visible_delete(text: &str, styles: &[Style<'_>], range: Range<usize>, backward: bool) -> Range<usize> {
    let markers = styles.iter().flat_map(|s| [s.outer.start..s.inner.start, s.inner.end..s.outer.end]);
    if !markers.clone().any(|m| m == range) {
        return range;
    }
    let mut at = if backward { range.start } else { range.end };
    while let Some(m) = markers.clone().find(|m| if backward { m.end == at } else { m.start == at }) {
        at = if backward { m.start } else { m.end };
    }
    if backward {
        let prior = text.get(..at).and_then(|s| s.grapheme_indices(true).next_back());
        prior.map_or(at..at, |(start, _)| start..at)
    } else {
        let next = text.get(at..).and_then(|s| s.graphemes(true).next());
        at..at + next.map_or(0, str::len)
    }
}

/// A copy across either edge of an italic or bold run needs its own
/// matching delimiters. The source selection itself stays unchanged.
pub fn fragment(text: &str, mut range: Range<usize>) -> String {
    // A complete selected paragraph carries its layout even when the
    // selection starts just after the concealed prefix.
    if let Some(prefix) = crate::draft::spans(text).into_iter().find(|s| {
        s.paragraph && s.outer.end == range.start
            && (s.props.on("shape") || s.props.on("reveal") || s.props.get("keep").is_some())
    }) && text.get(range.end..).is_some_and(|tail| tail.is_empty() || tail.starts_with("\n\n")) {
        range.start = prefix.outer.start;
    }
    let mut open = String::new();
    let mut close = String::new();
    for s in styles(text) {
        if range.end == s.inner.start && range.start <= s.outer.start {
            range.end = s.outer.start;
        } else if range.start == s.inner.end && range.end >= s.outer.end {
            range.start = s.outer.end;
        } else if range.start < s.inner.end && range.end > s.inner.start {
            if range.start >= s.inner.start {
                open.push_str(s.marker);
            }
            if range.end <= s.inner.end {
                close.insert_str(0, s.close);
            }
        }
    }
    let Some(selected) = text.get(range) else { return String::new() };
    let leading = selected.len() - selected.trim_start().len();
    let end = selected.trim_end().len();
    if leading >= end {
        return selected.to_owned();
    }
    let mut out = selected.to_owned();
    out.insert_str(end, &close);
    out.insert_str(leading, &open);
    out
}

/// Replace a selection, closing and reopening any cut styles. A collapsed
/// Backspace or Delete supplies its direction in `backward`. The resulting
/// caret goes after the insertion, before the right fragment.
pub fn replace(text: &str, range: Range<usize>, insert: &str, backward: Option<bool>) -> Edit {
    edit(text, range, insert, backward, false)
}

/// A modal change deletes the selection before the replacement is known.
/// Keep the surrounding style when the writer is retyping its contents.
pub fn change(text: &str, range: Range<usize>) -> Edit {
    edit(text, range, "", None, true)
}

fn edit(text: &str, range: Range<usize>, insert: &str, backward: Option<bool>, retyping: bool) -> Edit {
    if text.get(range.clone()).is_none() {
        return Edit::unchanged(range);
    }
    if let Some(edit) = crate::cells::protect(text, &range, insert) { return edit; }
    let styled_insert = insert.contains(['*', '_', '[']) && !styles(insert).is_empty();
    let styles = styles(text);
    let mut range = match backward {
        Some(direction) if insert.is_empty() => visible_delete(text, &styles, range, direction),
        Some(_) | None => range,
    };
    if let Some(edit) = crate::cells::protect(text, &range, insert) { return edit; }
    // The editor can report the caret on either side of a hidden prefix.
    // When joining paragraphs the leading paragraph keeps its style.
    if let Some(p) = crate::draft::spans(text).into_iter().find(|s| s.paragraph && s.outer.start == range.end) {
        if range.is_empty() {
            range = p.outer.end..p.outer.end;
        } else if text.get(range.clone()).is_some_and(|s| s.ends_with("\n\n")) {
            range.end = p.outer.end;
        }
    }
    let split = insert.contains("\n\n");
    let whitespace = !insert.is_empty() && insert.trim().is_empty();
    let mut close = String::new();
    let mut open = String::new();
    for s in styles.iter().rev() {
        let (a, b) = (s.inner.start, s.inner.end);
        // Emphasis needs non-space delimiters. A draft run can contain
        // spaces, including the one before the next word typed.
        let outside = split || (whitespace && s.marker != "[");
        if range.end <= s.outer.start || range.start >= s.outer.end {
            continue;
        }
        // Selecting up to the first visible letter, or from immediately
        // after the last, leaves the adjacent word's formatting intact.
        if range.end <= a && (range.start < a || outside) {
            range.end = s.outer.start;
            range.start = range.start.min(range.end);
            continue;
        }
        if range.start >= b && (range.end > b || outside) {
            range.start = s.outer.end;
            range.end = range.end.max(range.start);
            continue;
        }
        let inside = range.start >= a && range.end <= b;
        // A rich clipboard fragment supplies its own style. Nesting it
        // inside the same markers can turn italics into bold.
        let restyled = styled_insert && range == s.inner;
        if inside && !split && !restyled
            && (retyping || !insert.is_empty() || range.is_empty() || range.start > a && range.end < b)
        {
            continue;
        }
        if range.start > a {
            close.push_str(s.close);
        } else {
            range.start = range.start.min(s.outer.start);
        }
        if range.end < b {
            open.insert_str(0, s.marker);
        } else {
            range.end = range.end.max(s.outer.end);
        }
    }

    // Markdown delimiters must hug the remaining words. Keep any spaces
    // outside them, except for a space replaced by a paragraph break.
    let mut replacement = close;
    if !replacement.is_empty() && let Some(left) = text.get(..range.start) {
        range.start = left.trim_end_matches([' ', '\t']).len();
        if !split {
            replacement.push_str(left.get(range.start..).unwrap_or_default());
        }
    }
    replacement.push_str(insert);
    if insert.ends_with("\n\n") {
        replacement.push_str(&crate::draft::edit::continuation(text, range.start));
    }
    let cursor = range.start + replacement.len();
    if !open.is_empty() && let Some(right) = text.get(range.end..) {
        let spaces = right.len() - right.trim_start_matches([' ', '\t']).len();
        if !split {
            replacement.push_str(right.get(..spaces).unwrap_or_default());
        }
        range.end += spaces;
    }
    // A deletion can bring together two identical styles, including one
    // whose outer marker is just outside the selection. Merge the runs.
    if insert.is_empty() {
        let left = styles.iter().find(|s| s.outer.end == range.start);
        let right = styles.iter().find(|s| s.outer.start == range.end);
        let closing = if replacement.is_empty() { left.map(|s| s.close) } else { Some(replacement.as_str()) };
        let opening = if open.is_empty() { right.map(|s| s.marker) } else { Some(open.as_str()) };
        if closing.is_some() && closing == opening {
            if replacement.is_empty() && let Some(s) = left {
                range.start = s.inner.end;
            }
            if open.is_empty() && let Some(s) = right {
                range.end = s.inner.start;
            }
            return Edit { selection: range.start..range.start, range, text: String::new() };
        }
    }
    replacement.push_str(&open);
    Edit { range, text: replacement, selection: cursor..cursor }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_only_inside_emphasis() {
        for (at, expected) in [
            (2, "A \n\n*quiet day*."),
            (3, "A \n\n*quiet day*."),
            (8, "A *quiet*\n\n*day*."),
            (9, "A *quiet*\n\n*day*."),
            (12, "A *quiet day*\n\n."),
        ] {
            let text = "A *quiet day*.";
            assert_eq!(replace(text, at..at, "\n\n", None).apply(text), expected);
        }
        let t = "***hôtel***";
        assert_eq!(replace(t, 6..6, "\n\n", None).apply(t), "***hô***\n\n***tel***");
    }

    #[test]
    fn replace_visible_word_or_type_a_space_at_its_edge() {
        let text = "*word*";
        assert_eq!(replace(text, 1..5, "*word*", None).apply(text), text);
        assert_eq!(replace(text, 1..5, "**new**", None).apply(text), "**new**");
        assert_eq!(replace(text, 1..5, "new", None).apply(text), "*new*");
        assert_eq!(replace(text, 5..5, " ", None).apply(text), "*word* ");
        assert_eq!(replace(text, 1..1, " ", None).apply(text), " *word*");
        let edit = change(text, 1..5);
        assert_eq!(edit.apply(text), "**");
        assert_eq!(edit.selection, 1..1);
    }

    #[test]
    fn cut_across_two_styles() {
        let text = "A *quiet day* and **bright night**.";
        let range = text.find("day").unwrap()..text.find(" night").unwrap();
        assert_eq!(fragment(text, range.clone()), "*day* and **bright**");
        assert_eq!(replace(text, range.clone(), "", None).apply(text), "A *quiet*  **night**.");
        assert_eq!(replace(text, range, "sea", None).apply(text), "A *quiet* sea **night**.");
        assert_eq!(replace("A *day*.", 3..6, "", None).apply("A *day*."), "A .");
    }

    #[test]
    fn deleting_a_visible_selection_removes_only_the_selected_letters() {
        fn visible(text: &str) -> String {
            let mut result = text.to_owned();
            for token in markdown::concealed(text).into_iter().rev() {
                result.replace_range(token.range, "");
            }
            result
        }
        for text in ["A *quiet day* in **June**.", "A ***quiet day***.", "A *quiet* and *bright* day."] {
            let letters: Vec<_> = text.match_indices(|c| c != '*').map(|(i, _)| i).collect();
            let plain = visible(text);
            for (i, &start) in letters.iter().enumerate() {
                for (j, &end) in letters.iter().enumerate().skip(i) {
                    let mut expected = plain.clone();
                    expected.replace_range(i..=j, "");
                    let changed = replace(text, start..end + 1, "", None).apply(text);
                    assert_eq!(visible(&changed), expected, "{text} [{start}..={end}] gives {changed}");
                    let copied = fragment(text, start..end + 1);
                    assert_eq!(visible(&copied), plain[i..=j], "{text} [{start}..={end}] copies {copied}");
                }
            }
        }
    }

    #[test]
    fn joins_runs_at_either_edge() {
        let text = "A *quiet*\n\n*day*.";
        for range in [8..12, 9..11, 8..11, 9..12] {
            assert_eq!(replace(text, range, "", None).apply(text), "A *quietday*.");
        }
        assert_eq!(replace(text, 5..12, "", None).apply(text), "A *quday*.");
    }

    #[test]
    fn deleting_at_a_hidden_marker_removes_one_grapheme() {
        let text = "A **e\u{301}x**.";
        assert_eq!(replace(text, 2..4, "", Some(false)).apply(text), "A **x**.");
        assert_eq!(replace(text, 8..10, "", Some(true)).apply(text), "A **e\u{301}**.");
    }
}
