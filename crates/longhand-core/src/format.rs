//! Formatting commands for the editor toolbar and shortcuts: italic, bold,
//! scene break and block quote.
//!
//! Each command looks at the Markdown source and the selection (UTF-8 byte
//! offsets) and returns one [`Edit`]: a single replacement, so the editor can
//! apply it as one undo step in every view.

use std::ops::Range;

use crate::markdown::{self, SpanKind};
use crate::num::LossyFrom;

pub mod prose;

/// Replace `range` with `text`, then select `selection` (in the new text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
    pub selection: Range<usize>,
}

impl Edit {
    /// Apply to a string; used by tests and by callers without an editor.
    /// A range that doesn't fit `text` leaves it unchanged.
    pub fn apply(&self, text: &str) -> String {
        let (Some(head), Some(tail)) = (text.get(..self.range.start), text.get(self.range.end..)) else {
            return text.to_owned();
        };
        let mut out = String::with_capacity(text.len() + self.text.len());
        out.push_str(head);
        out.push_str(&self.text);
        out.push_str(tail);
        out
    }

    /// Change nothing and keep `selection`: for a selection that doesn't fit
    /// the text (out of range, or not on character boundaries).
    fn unchanged(selection: Range<usize>) -> Self {
        Edit { range: selection.start..selection.start, text: String::new(), selection }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inline {
    Emphasis,
    Strong,
}

impl Inline {
    fn marker(self) -> &'static str {
        match self {
            Self::Emphasis => "*",
            Self::Strong => "**",
        }
    }

    fn kind(self) -> SpanKind {
        match self {
            Self::Emphasis => SpanKind::Emphasis,
            Self::Strong => SpanKind::Strong,
        }
    }
}

/// Toggle italic or bold.
///
/// - Inside (or exactly around) an existing span of that kind, the span's
///   markers are removed.
/// - With a selection, it is wrapped. Spaces at either end of the selection
///   stay outside the markers, because `* word*` isn't emphasis in Markdown.
/// - With just a cursor, an empty pair is inserted and the cursor placed
///   between the markers.
pub fn toggle_inline(text: &str, selection: Range<usize>, style: Inline) -> Edit {
    let marker = style.marker();
    let n = marker.len();

    // The innermost span of this kind that contains the selection.
    let enclosing = markdown::spans(text)
        .into_iter()
        .filter(|s| s.kind == style.kind() && s.range.start <= selection.start && selection.end <= s.range.end)
        .min_by_key(|s| s.range.len());
    if let Some(span) = enclosing {
        let inner = span.range.start + n..span.range.end - n;
        let clamp = |x: usize| x.clamp(inner.start, inner.end) - n;
        let Some(unwrapped) = text.get(inner.clone()) else { return Edit::unchanged(selection) };
        return Edit {
            range: span.range.clone(),
            text: unwrapped.to_owned(),
            selection: clamp(selection.start)..clamp(selection.end),
        };
    }

    if selection.is_empty() {
        let at = selection.start;
        return Edit { range: at..at, text: format!("{marker}{marker}"), selection: at + n..at + n };
    }

    let Some(selected) = text.get(selection.clone()) else { return Edit::unchanged(selection) };
    let inner = selected.trim();
    if inner.is_empty() {
        return Edit { range: selection.clone(), text: selected.to_owned(), selection };
    }
    let lead = selected.len() - selected.trim_start().len();
    let trail = selected.len() - selected.trim_end().len();
    let (Some(leading), Some(trailing)) = (selected.get(..lead), selected.get(selected.len() - trail..)) else {
        return Edit::unchanged(selection);
    };
    let start = selection.start + lead + n;
    Edit {
        range: selection.clone(),
        text: format!("{leading}{marker}{inner}{marker}{trailing}"),
        selection: start..start + inner.len(),
    }
}

/// Insert a scene break (`***`) at the cursor, as its own paragraph. Any
/// whitespace around the cursor is replaced by blank lines, so the break
/// never runs into the surrounding text.
pub fn insert_scene_break(text: &str, cursor: usize) -> Edit {
    let Some((head, tail)) = text.split_at_checked(cursor) else { return Edit::unchanged(cursor..cursor) };
    let before = head.trim_end_matches([' ', '\t', '\n', '\r']).len();
    let after = cursor + (tail.len() - tail.trim_start_matches([' ', '\t', '\n', '\r']).len());
    let lead = if before == 0 { "" } else { "\n\n" };
    let trail = "\n\n";
    let replacement = format!("{lead}***{trail}");
    let end = before + replacement.len();
    Edit { range: before..after, text: replacement, selection: end..end }
}

/// Toggle a block quote on the lines the selection touches. If every
/// non-blank line is already quoted, the `> ` markers are removed; otherwise
/// they're added to the lines that lack them.
pub fn toggle_quote(text: &str, selection: Range<usize>) -> Edit {
    let (Some(head), Some(tail)) = (text.get(..selection.start), text.get(selection.end..)) else {
        return Edit::unchanged(selection);
    };
    let start = head.rfind('\n').map_or(0, |i| i + 1);
    let end = tail.find('\n').map_or(text.len(), |i| selection.end + i);
    let Some(block) = text.get(start..end) else { return Edit::unchanged(selection) };

    let is_quoted = |line: &str| line.trim_start().starts_with('>');
    let all_quoted = block.lines().filter(|l| !l.trim().is_empty()).all(is_quoted)
        && block.lines().any(|l| !l.trim().is_empty());

    let mut out = String::with_capacity(block.len() + 16);
    // Track how the selection's ends move: (original offset, shift so far).
    let mut shift_start: isize = 0;
    let mut shift_end: isize = 0;
    let mut offset = start;
    for (i, line) in block.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
            offset += 1;
        }
        let delta: isize = if line.trim().is_empty() {
            out.push_str(line);
            0
        } else if all_quoted {
            let (indent, quoted) = line.split_at_checked(line.len() - line.trim_start().len()).unwrap_or(("", line));
            let rest = quoted.strip_prefix('>').unwrap_or(quoted);
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            out.push_str(indent);
            out.push_str(rest);
            -isize::lossy_from(quoted.len() - rest.len())
        } else if is_quoted(line) {
            out.push_str(line);
            0
        } else {
            out.push_str("> ");
            out.push_str(line);
            2
        };
        if offset <= selection.start {
            shift_start += delta;
        }
        if offset <= selection.end {
            shift_end += delta;
        }
        offset += line.len();
    }
    let new_end = start + out.len();
    let fix = |x: usize, shift: isize| x.saturating_add_signed(shift).clamp(start, new_end);
    Edit { range: start..end, selection: fix(selection.start, shift_start)..fix(selection.end, shift_end), text: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `f` on text where `[` and `]` mark the selection, and render the
    /// result the same way.
    fn run(marked: &str, f: impl Fn(&str, Range<usize>) -> Edit) -> String {
        let start = marked.find('[').unwrap();
        let end = marked.find(']').unwrap() - 1;
        let text = marked.replace(['[', ']'], "");
        let edit = f(&text, start..end);
        let mut out = edit.apply(&text);
        out.insert(edit.selection.end, ']');
        out.insert(edit.selection.start, '[');
        out
    }

    fn italic(t: &str, s: Range<usize>) -> Edit {
        toggle_inline(t, s, Inline::Emphasis)
    }

    fn bold(t: &str, s: Range<usize>) -> Edit {
        toggle_inline(t, s, Inline::Strong)
    }

    #[test]
    fn wraps_and_unwraps() {
        assert_eq!(run("A [quiet] day.", italic), "A *[quiet]* day.");
        assert_eq!(run("A *[quiet]* day.", italic), "A [quiet] day.");
        assert_eq!(run("A *qu[]iet* day.", italic), "A qu[]iet day.");
        assert_eq!(run("A[ loud ]day.", bold), "A **[loud]** day.");
        assert_eq!(run("A **lo[]ud** day.", bold), "A lo[]ud day.");
        assert_eq!(run("A [**loud**] day.", bold), "A [loud] day.");
    }

    #[test]
    fn cursor_inserts_empty_pair() {
        assert_eq!(run("Say []", italic), "Say *[]*");
        assert_eq!(run("Say []", bold), "Say **[]**");
    }

    #[test]
    fn italic_inside_bold_wraps_rather_than_unwrapping_the_bold() {
        assert_eq!(run("**very [loud]**", italic), "**very *[loud]***");
    }

    #[test]
    fn selection_of_only_spaces_is_left_alone() {
        assert_eq!(run("a[  ]b", italic), "a[  ]b");
        assert_eq!(italic("é", 0..1), Edit::unchanged(0..1));
    }

    #[test]
    fn scene_break() {
        assert_eq!(run("End of part.[]", |t, s| insert_scene_break(t, s.start)), "End of part.\n\n***\n\n[]");
        assert_eq!(
            run("One.\n[]\nTwo.", |t, s| insert_scene_break(t, s.start)),
            "One.\n\n***\n\n[]Two."
        );
        assert_eq!(run("[]Start.", |t, s| insert_scene_break(t, s.start)), "***\n\n[]Start.");
    }

    #[test]
    fn quote_toggles_lines() {
        assert_eq!(run("Intro.\n\nDear [Mara],\ncome home.", toggle_quote), "Intro.\n\n> Dear [Mara],\ncome home.");
        assert_eq!(run("Dear [Mara,\ncome] home.", toggle_quote), "> Dear [Mara,\n> come] home.");
        assert_eq!(run("> Dear [Mara,\n> come] home.", toggle_quote), "Dear [Mara,\ncome] home.");
        assert_eq!(run("> Dear Mara,\n[]\nplain", toggle_quote), "> Dear Mara,\n[]\nplain");
    }
}
