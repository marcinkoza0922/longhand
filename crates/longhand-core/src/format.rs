//! Formatting commands for the editor toolbar and shortcuts: italic, bold,
//! scene break and block quote.
//!
//! Each command looks at the Markdown source and the selection (UTF-8 byte
//! offsets) and returns one [`Edit`]: a single replacement, so the editor can
//! apply it as one undo step in every view.

use std::ops::Range;

use crate::markdown::{self, SpanKind};

/// Replace `range` with `text`, then select `selection` (in the new text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
    pub selection: Range<usize>,
}

impl Edit {
    /// Apply to a string; used by tests and by callers without an editor.
    pub fn apply(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + self.text.len());
        out.push_str(&text[..self.range.start]);
        out.push_str(&self.text);
        out.push_str(&text[self.range.end..]);
        out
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
        return Edit {
            range: span.range.clone(),
            text: text[inner.clone()].to_owned(),
            selection: clamp(selection.start)..clamp(selection.end),
        };
    }

    if selection.is_empty() {
        let at = selection.start;
        return Edit { range: at..at, text: format!("{marker}{marker}"), selection: at + n..at + n };
    }

    let selected = &text[selection.clone()];
    let lead = selected.len() - selected.trim_start().len();
    let trail = selected.len() - selected.trim_end().len();
    let inner = &selected[lead..selected.len() - trail];
    if inner.is_empty() {
        return Edit { range: selection.clone(), text: selected.to_owned(), selection };
    }
    let start = selection.start + lead + n;
    Edit {
        range: selection.clone(),
        text: format!("{}{marker}{inner}{marker}{}", &selected[..lead], &selected[selected.len() - trail..]),
        selection: start..start + inner.len(),
    }
}

/// Insert a scene break (`***`) at the cursor, as its own paragraph. Any
/// whitespace around the cursor is replaced by blank lines, so the break
/// never runs into the surrounding text.
pub fn insert_scene_break(text: &str, cursor: usize) -> Edit {
    let before = text[..cursor].trim_end_matches([' ', '\t', '\n', '\r']).len();
    let after = cursor + (text[cursor..].len() - text[cursor..].trim_start_matches([' ', '\t', '\n', '\r']).len());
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
    let start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[selection.end..].find('\n').map_or(text.len(), |i| selection.end + i);
    let block = &text[start..end];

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
            let indent = line.len() - line.trim_start().len();
            let rest = &line[indent + 1..];
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            out.push_str(&line[..indent]);
            out.push_str(rest);
            rest.len() as isize - line.len() as isize + indent as isize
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
    let fix = |x: usize, shift: isize| (x as isize + shift).clamp(start as isize, new_end as isize) as usize;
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
